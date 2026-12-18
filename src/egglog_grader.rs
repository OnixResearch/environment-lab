#![forbid(unsafe_code)]

//! Reusable Pure-Rust Egglog Formal AST Equivalence Grader (`egglog_grader`).
//!
//! Promotes the Wave E1/E4 pure-Rust Egglog equality-saturation formal AST equivalence
//! prover (`egraph.find(lhs_root) == egraph.find(rhs_root)`) and minimal e-class diff
//! localizer into a first-class, reusable, zero-dependency, `#![forbid(unsafe_code)]`
//! grading module inside `environment-lab`.
//!
//! Capabilities:
//! - Deterministic `BTreeMap`/`BTreeSet` E-Graph with union-find + hash-consed
//!   congruence-closure `rebuild`, bounded e-matching, Datalog-guarded rewrite saturation,
//!   exact checked integer constant folding, and bottom-up minimal-cost extraction.
//! - Sound algebraic, boolean, comparison, negation-pushing, and control-flow rewrite laws:
//!   commutativity, associativity, identity/cancellation, negation pushing, comparison flips,
//!   all 8 `If <-> Min/Max` laws, `Clamp <-> Min(hi, Max(lo, x))`, Datalog-guarded clamp
//!   reordering, and guarded `If` fusion (`pure_int_ssa`).
//! - SSA lowering with symbolic inductive loop abstraction (`Loop(start, end, Init, Step)` +
//!   `LoopOut(loop, slot)`), fixed-point live loop-variable analysis, and live-state
//!   permutation alignment across independently authored programs.
//! - Exact separation of syntactic identity (`pre_sat_root_equal`) vs formal equivalence
//!   established by equality saturation (`!pre_sat_root_equal && post_sat_root_equal`).
//! - Minimal e-class diff localization descending minimal-cost canonical trees while
//!   skipping already-unified e-classes to pinpoint the exact diverging variable update,
//!   branch condition, or sub-expression (catching subtle off-by-one and scope bugs even
//!   when 12 random fuzz probes produce false agreement).

use crate::json::JsonValue;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const EGGLOG_AST_EQUIV_GRADE_SCHEMA: &str = "environment-lab.egglog-ast-equiv-grade.v1";
pub const MAX_EVAL_STEPS: usize = 10_000;
const MAX_RECONSTRUCT_DEPTH: usize = 64;
const MAX_DIFF_DEPTH: usize = 16;
const MAX_PRETTY_LEN: usize = 140;

// ===========================================================================
// PART 1: Pure-Rust Egglog E-Graph Core
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub usize);

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "e{}", self.0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct UnionFind {
    parents: Vec<usize>,
}

impl UnionFind {
    pub fn make_set(&mut self) -> Id {
        let id = self.parents.len();
        self.parents.push(id);
        Id(id)
    }

    pub fn find(&self, mut id: Id) -> Id {
        while self.parents[id.0] != id.0 {
            id = Id(self.parents[id.0]);
        }
        id
    }

    pub fn find_mut(&mut self, id: Id) -> Id {
        let root = self.find(id);
        let mut cur = id;
        while self.parents[cur.0] != root.0 {
            let next = Id(self.parents[cur.0]);
            self.parents[cur.0] = root.0;
            cur = next;
        }
        root
    }

    /// Deterministically union two e-classes (smaller root ID wins for canonical stability).
    pub fn union(&mut self, a: Id, b: Id) -> Id {
        let ra = self.find_mut(a);
        let rb = self.find_mut(b);
        if ra == rb {
            return ra;
        }
        let (winner, loser) = if ra.0 < rb.0 { (ra, rb) } else { (rb, ra) };
        self.parents[loser.0] = winner.0;
        winner
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ENode {
    pub op: String,
    pub args: Vec<Id>,
}

impl ENode {
    pub fn leaf(op: impl Into<String>) -> Self {
        Self {
            op: op.into(),
            args: Vec::new(),
        }
    }

    pub fn app(op: impl Into<String>, args: Vec<Id>) -> Self {
        Self {
            op: op.into(),
            args,
        }
    }

    fn canonicalize(&self, uf: &UnionFind) -> Self {
        Self {
            op: self.op.clone(),
            args: self.args.iter().map(|&c| uf.find(c)).collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EClass {
    pub id: Id,
    pub nodes: BTreeSet<ENode>,
    pub parents: Vec<(ENode, Id)>,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecExpr {
    Atom(String),
    App(String, Vec<RecExpr>),
}

impl RecExpr {
    pub fn to_sexpr(&self) -> String {
        match self {
            RecExpr::Atom(s) => s.clone(),
            RecExpr::App(op, args) if args.is_empty() => op.clone(),
            RecExpr::App(op, args) => {
                let parts: Vec<String> = args.iter().map(RecExpr::to_sexpr).collect();
                format!("({op} {})", parts.join(" "))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pat {
    Var(String),
    App(String, Vec<Pat>),
}

impl Pat {
    pub fn var(name: &str) -> Self {
        Pat::Var(name.to_string())
    }

    pub fn leaf(op: &str) -> Self {
        Pat::App(op.to_string(), Vec::new())
    }

    pub fn app(op: &str, args: Vec<Pat>) -> Self {
        Pat::App(op.to_string(), args)
    }
}

#[derive(Debug, Clone)]
pub struct RewriteRule {
    pub name: String,
    pub lhs: Pat,
    pub rhs: Pat,
    pub required_facts: Vec<String>,
}

impl RewriteRule {
    pub fn new(name: &str, lhs: Pat, rhs: Pat) -> Self {
        Self {
            name: name.to_string(),
            lhs,
            rhs,
            required_facts: Vec::new(),
        }
    }

    pub fn guarded(name: &str, lhs: Pat, rhs: Pat, facts: &[&str]) -> Self {
        Self {
            name: name.to_string(),
            lhs,
            rhs,
            required_facts: facts.iter().map(|s| (*s).to_string()).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaturationLimits {
    pub max_iters: usize,
    pub max_nodes: usize,
    pub max_substs_per_class: usize,
    pub max_matches_per_rule_per_iter: usize,
}

impl Default for SaturationLimits {
    fn default() -> Self {
        Self {
            max_iters: 8,
            max_nodes: 4_000,
            max_substs_per_class: 32,
            max_matches_per_rule_per_iter: 320,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaturationStats {
    pub iterations: usize,
    pub saturated_cleanly: bool,
    pub early_stopped_proved: bool,
    pub rules_fired: usize,
    pub fired_rule_names: Vec<String>,
    pub constant_folds: usize,
    pub unions_performed: usize,
    pub eclasses: usize,
    pub enodes: usize,
}

impl SaturationStats {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("iterations".into(), JsonValue::Uint(self.iterations as u64));
        map.insert(
            "saturated_cleanly".into(),
            JsonValue::Bool(self.saturated_cleanly),
        );
        map.insert(
            "early_stopped_proved".into(),
            JsonValue::Bool(self.early_stopped_proved),
        );
        map.insert(
            "rules_fired".into(),
            JsonValue::Uint(self.rules_fired as u64),
        );
        map.insert(
            "fired_rule_names".into(),
            JsonValue::Array(
                self.fired_rule_names
                    .iter()
                    .cloned()
                    .map(JsonValue::String)
                    .collect(),
            ),
        );
        map.insert(
            "constant_folds".into(),
            JsonValue::Uint(self.constant_folds as u64),
        );
        map.insert(
            "unions_performed".into(),
            JsonValue::Uint(self.unions_performed as u64),
        );
        map.insert("eclasses".into(), JsonValue::Uint(self.eclasses as u64));
        map.insert("enodes".into(), JsonValue::Uint(self.enodes as u64));
        JsonValue::Object(map)
    }
}

#[derive(Debug, Clone)]
pub struct CostModel {
    op_costs: BTreeMap<String, u64>,
    default_cost: u64,
}

impl Default for CostModel {
    fn default() -> Self {
        let mut m = BTreeMap::new();
        for (op, c) in [
            ("Min", 3),
            ("Max", 3),
            ("Add", 4),
            ("Sub", 4),
            ("Mul", 4),
            ("Div", 5),
            ("Mod", 5),
            ("Neg", 5),
            ("Eq", 4),
            ("Neq", 5),
            ("Lt", 4),
            ("Le", 4),
            ("Gt", 5),
            ("Ge", 5),
            ("And", 4),
            ("Or", 4),
            ("Not", 6),
            ("Clamp", 7),
            ("If", 9),
            ("Loop", 10),
            ("LoopOut", 2),
        ] {
            m.insert(op.to_string(), c);
        }
        Self {
            op_costs: m,
            default_cost: 1,
        }
    }
}

impl CostModel {
    pub fn op_cost(&self, op: &str) -> u64 {
        if op.starts_with("const:")
            || op.starts_with("param:")
            || op.starts_with("state:")
            || op.starts_with("loop_idx:")
        {
            return 1;
        }
        *self.op_costs.get(op).unwrap_or(&self.default_cost)
    }
}

fn const_op(v: i64) -> String {
    format!("const:{v}")
}

fn parse_const_op(op: &str) -> Option<i64> {
    op.strip_prefix("const:")?.parse::<i64>().ok()
}

#[derive(Debug, Clone, Default)]
pub struct EGraph {
    uf: UnionFind,
    hashcons: BTreeMap<ENode, Id>,
    classes: BTreeMap<Id, EClass>,
    worklist: Vec<Id>,
}

impl EGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn find(&self, id: Id) -> Id {
        self.uf.find(id)
    }

    pub fn class_count(&self) -> usize {
        self.classes.len()
    }

    pub fn node_count(&self) -> usize {
        self.classes.values().map(|c| c.nodes.len()).sum()
    }

    pub fn add_const(&mut self, v: i64) -> Id {
        let id = self.add(ENode::leaf(const_op(v)));
        if v >= 0 {
            self.tag_class(id, "nonneg");
        }
        id
    }

    pub fn add(&mut self, node: ENode) -> Id {
        let canon = node.canonicalize(&self.uf);
        if let Some(&existing) = self.hashcons.get(&canon) {
            return self.uf.find(existing);
        }
        let id = self.uf.make_set();
        for &child in &canon.args {
            if let Some(child_class) = self.classes.get_mut(&child) {
                child_class.parents.push((canon.clone(), id));
            }
        }
        let mut nodes = BTreeSet::new();
        nodes.insert(canon.clone());
        self.classes.insert(
            id,
            EClass {
                id,
                nodes,
                parents: Vec::new(),
                tags: BTreeSet::new(),
            },
        );
        self.hashcons.insert(canon, id);
        id
    }

    pub fn tag_class(&mut self, id: Id, tag: &str) {
        let root = self.uf.find_mut(id);
        if let Some(cls) = self.classes.get_mut(&root) {
            cls.tags.insert(tag.to_string());
        }
    }

    pub fn class_has_tag(&self, id: Id, tag: &str) -> bool {
        let root = self.uf.find(id);
        self.classes
            .get(&root)
            .is_some_and(|c| c.tags.contains(tag))
    }

    pub fn class_const(&self, id: Id) -> Option<i64> {
        let root = self.uf.find(id);
        let cls = self.classes.get(&root)?;
        for n in &cls.nodes {
            if n.args.is_empty() {
                if let Some(v) = parse_const_op(&n.op) {
                    return Some(v);
                }
            }
        }
        None
    }

    pub fn provably_le(&self, lo: Id, hi: Id) -> bool {
        if self.uf.find(lo) == self.uf.find(hi) {
            return true;
        }
        match (self.class_const(lo), self.class_const(hi)) {
            (Some(clo), Some(chi)) => clo <= chi,
            (Some(0), None) => self.class_has_tag(hi, "nonneg"),
            _ => false,
        }
    }

    pub fn union(&mut self, a: Id, b: Id) -> bool {
        let ra = self.uf.find_mut(a);
        let rb = self.uf.find_mut(b);
        if ra == rb {
            return false;
        }
        let winner = self.uf.union(ra, rb);
        let loser = if winner == ra { rb } else { ra };
        if let Some(loser_class) = self.classes.remove(&loser) {
            if let Some(win_class) = self.classes.get_mut(&winner) {
                win_class.nodes.extend(loser_class.nodes);
                win_class.parents.extend(loser_class.parents);
                win_class.tags.extend(loser_class.tags);
            }
        }
        self.worklist.push(winner);
        true
    }

    pub fn rebuild(&mut self) {
        while !self.worklist.is_empty() {
            let mut todo: BTreeSet<Id> = BTreeSet::new();
            while let Some(id) = self.worklist.pop() {
                todo.insert(self.uf.find_mut(id));
            }
            for id in todo {
                self.repair(id);
            }
        }
    }

    fn repair(&mut self, id: Id) {
        let root = self.uf.find_mut(id);
        let parents = match self.classes.get_mut(&root) {
            Some(cls) => std::mem::take(&mut cls.parents),
            None => return,
        };

        let mut new_parents: BTreeMap<ENode, Id> = BTreeMap::new();
        for (p_node, p_class) in parents {
            self.hashcons.remove(&p_node);
            let canon_p = p_node.canonicalize(&self.uf);
            let canon_cls = self.uf.find_mut(p_class);

            if let Some(&other_cls) = self.hashcons.get(&canon_p) {
                let other_root = self.uf.find_mut(other_cls);
                if other_root != canon_cls {
                    self.union(other_root, canon_cls);
                }
            }
            let merged_cls = self.uf.find_mut(canon_cls);
            self.hashcons.insert(canon_p.clone(), merged_cls);

            if let Some(&prev_cls) = new_parents.get(&canon_p) {
                if self.uf.find(prev_cls) != merged_cls {
                    self.union(prev_cls, merged_cls);
                }
            }
            let final_cls = self.uf.find_mut(merged_cls);
            new_parents.insert(canon_p, final_cls);
        }

        let final_root = self.uf.find_mut(root);
        if let Some(cls) = self.classes.get_mut(&final_root) {
            let old_nodes = std::mem::take(&mut cls.nodes);
            for n in old_nodes {
                let cn = n.canonicalize(&self.uf);
                self.hashcons.insert(cn.clone(), final_root);
                cls.nodes.insert(cn);
            }
            cls.parents = new_parents.into_iter().collect();
        }
    }

    fn ematch(
        &self,
        pat: &Pat,
        max_matches: usize,
        max_substs: usize,
    ) -> Vec<(Id, BTreeMap<String, Id>)> {
        let mut results = Vec::new();
        for &cid in self.classes.keys() {
            if results.len() >= max_matches {
                break;
            }
            let mut substs = vec![BTreeMap::new()];
            self.match_in_class(pat, cid, max_substs, &mut substs);
            for s in substs {
                results.push((cid, s));
                if results.len() >= max_matches {
                    break;
                }
            }
        }
        results
    }

    fn match_in_class(
        &self,
        pat: &Pat,
        cid: Id,
        max_substs: usize,
        substs: &mut Vec<BTreeMap<String, Id>>,
    ) {
        let root = self.uf.find(cid);
        match pat {
            Pat::Var(v) => {
                let mut next = Vec::new();
                for mut s in substs.drain(..) {
                    if let Some(&existing) = s.get(v) {
                        if self.uf.find(existing) == root {
                            next.push(s);
                        }
                    } else {
                        s.insert(v.clone(), root);
                        next.push(s);
                    }
                    if next.len() >= max_substs {
                        break;
                    }
                }
                *substs = next;
            }
            Pat::App(op, arg_pats) => {
                let Some(cls) = self.classes.get(&root) else {
                    substs.clear();
                    return;
                };
                let mut out = Vec::new();
                for node in &cls.nodes {
                    if node.op != *op || node.args.len() != arg_pats.len() {
                        continue;
                    }
                    let mut branch = substs.clone();
                    for (sub_pat, &arg_id) in arg_pats.iter().zip(node.args.iter()) {
                        self.match_in_class(sub_pat, arg_id, max_substs, &mut branch);
                        if branch.is_empty() {
                            break;
                        }
                    }
                    for s in branch {
                        out.push(s);
                        if out.len() >= max_substs {
                            break;
                        }
                    }
                    if out.len() >= max_substs {
                        break;
                    }
                }
                *substs = out;
            }
        }
    }

    fn instantiate(&mut self, pat: &Pat, subst: &BTreeMap<String, Id>) -> Option<Id> {
        match pat {
            Pat::Var(v) => subst.get(v).map(|&id| self.uf.find(id)),
            Pat::App(op, args) => {
                let mut child_ids = Vec::with_capacity(args.len());
                for a in args {
                    child_ids.push(self.instantiate(a, subst)?);
                }
                let id = self.add(ENode::app(op.clone(), child_ids));
                if let Some(v) = parse_const_op(op) {
                    if v >= 0 {
                        self.tag_class(id, "nonneg");
                    }
                }
                Some(id)
            }
        }
    }

    /// Built-in exact integer constant folding + Datalog-guarded clamp ordering & if-clamp laws.
    fn apply_constant_folding_and_guards(
        &mut self,
        max_nodes: usize,
        fired_names: &mut BTreeSet<String>,
    ) -> (usize, usize) {
        let mut const_merges: Vec<(Id, i64)> = Vec::new();
        let mut id_merges: Vec<(Id, Id)> = Vec::new();
        let mut clamp_swaps: Vec<(Id, Id, Id, Id)> = Vec::new();
        let mut if_clamp_min_max: Vec<(Id, Id, Id, Id)> = Vec::new();

        for (&cid, cls) in &self.classes {
            for node in &cls.nodes {
                match (node.op.as_str(), node.args.as_slice()) {
                    ("Neg", [a]) => {
                        if let Some(va) = self.class_const(*a) {
                            if let Some(r) = va.checked_neg() {
                                const_merges.push((cid, r));
                            }
                        }
                    }
                    ("Not", [a]) => {
                        if let Some(va) = self.class_const(*a) {
                            const_merges.push((cid, i64::from(va == 0)));
                        }
                    }
                    ("Add", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            if let Some(r) = va.checked_add(vb) {
                                const_merges.push((cid, r));
                            }
                        }
                    }
                    ("Sub", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            if let Some(r) = va.checked_sub(vb) {
                                const_merges.push((cid, r));
                            }
                        }
                    }
                    ("Mul", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            if let Some(r) = va.checked_mul(vb) {
                                const_merges.push((cid, r));
                            }
                        }
                    }
                    ("Div", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            if va >= 0 && vb > 0 {
                                const_merges.push((cid, va / vb));
                            }
                        }
                    }
                    ("Mod", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            if va >= 0 && vb > 0 {
                                const_merges.push((cid, va % vb));
                            }
                        }
                    }
                    ("Min", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            const_merges.push((cid, va.min(vb)));
                        }
                        // Guarded clamp swap: Min(hi, Max(lo, x)) == Max(lo, Min(hi, x)) when lo <= hi
                        let hi = self.uf.find(*a);
                        let inner = self.uf.find(*b);
                        if let Some(icls) = self.classes.get(&inner) {
                            for inode in &icls.nodes {
                                if inode.op == "Max" && inode.args.len() == 2 {
                                    let lo = self.uf.find(inode.args[0]);
                                    let x = self.uf.find(inode.args[1]);
                                    if self.provably_le(lo, hi) {
                                        clamp_swaps.push((cid, lo, hi, x));
                                    }
                                }
                            }
                        }
                    }
                    ("Max", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            const_merges.push((cid, va.max(vb)));
                        }
                    }
                    ("Clamp", [x, lo, hi]) => {
                        if let (Some(vx), Some(vlo), Some(vhi)) = (
                            self.class_const(*x),
                            self.class_const(*lo),
                            self.class_const(*hi),
                        ) {
                            if vlo <= vhi {
                                const_merges.push((cid, vx.clamp(vlo, vhi)));
                            }
                        }
                    }
                    ("Eq", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            const_merges.push((cid, i64::from(va == vb)));
                        }
                    }
                    ("Neq", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            const_merges.push((cid, i64::from(va != vb)));
                        }
                    }
                    ("Lt", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            const_merges.push((cid, i64::from(va < vb)));
                        }
                    }
                    ("Le", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            const_merges.push((cid, i64::from(va <= vb)));
                        }
                    }
                    ("Gt", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            const_merges.push((cid, i64::from(va > vb)));
                        }
                    }
                    ("Ge", [a, b]) => {
                        if let (Some(va), Some(vb)) = (self.class_const(*a), self.class_const(*b)) {
                            const_merges.push((cid, i64::from(va >= vb)));
                        }
                    }
                    ("And", [a, b]) => {
                        if let Some(va) = self.class_const(*a) {
                            if va == 0 {
                                const_merges.push((cid, 0));
                            } else {
                                id_merges.push((cid, *b));
                            }
                        }
                    }
                    ("Or", [a, b]) => {
                        if let Some(va) = self.class_const(*a) {
                            if va != 0 {
                                const_merges.push((cid, 1));
                            } else {
                                id_merges.push((cid, *b));
                            }
                        }
                    }
                    ("If", [c, t, e]) => {
                        if let Some(vc) = self.class_const(*c) {
                            id_merges.push((cid, if vc != 0 { *t } else { *e }));
                        }
                        let c_root = self.uf.find(*c);
                        let t_root = self.uf.find(*t);
                        let e_root = self.uf.find(*e);
                        if let (Some(ccls), Some(ecls)) =
                            (self.classes.get(&c_root), self.classes.get(&e_root))
                        {
                            for cnode in &ccls.nodes {
                                if (cnode.op == "Lt" || cnode.op == "Le")
                                    && cnode.args.len() == 2
                                    && self.uf.find(cnode.args[1]) == t_root
                                {
                                    let x = self.uf.find(cnode.args[0]);
                                    let lo = t_root;
                                    for enode in &ecls.nodes {
                                        if enode.op == "Min" && enode.args.len() == 2 {
                                            let a0 = self.uf.find(enode.args[0]);
                                            let a1 = self.uf.find(enode.args[1]);
                                            let hi_opt = if a0 == x {
                                                Some(a1)
                                            } else if a1 == x {
                                                Some(a0)
                                            } else {
                                                None
                                            };
                                            if let Some(hi) = hi_opt {
                                                if self.provably_le(lo, hi) {
                                                    clamp_swaps.push((cid, lo, hi, x));
                                                }
                                            }
                                        }
                                    }
                                }
                                if (cnode.op == "Gt" || cnode.op == "Ge")
                                    && cnode.args.len() == 2
                                    && self.uf.find(cnode.args[1]) == t_root
                                {
                                    let x = self.uf.find(cnode.args[0]);
                                    let hi = t_root;
                                    for enode in &ecls.nodes {
                                        if enode.op == "Max" && enode.args.len() == 2 {
                                            let a0 = self.uf.find(enode.args[0]);
                                            let a1 = self.uf.find(enode.args[1]);
                                            let lo_opt = if a0 == x {
                                                Some(a1)
                                            } else if a1 == x {
                                                Some(a0)
                                            } else {
                                                None
                                            };
                                            if let Some(lo) = lo_opt {
                                                if self.provably_le(lo, hi) {
                                                    if_clamp_min_max.push((cid, lo, hi, x));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        let mut folds = 0usize;
        let mut unions = 0usize;
        for (cid, val) in const_merges {
            if self.node_count() >= max_nodes {
                break;
            }
            let c_id = self.add_const(val);
            if self.union(cid, c_id) {
                folds += 1;
                unions += 1;
                fired_names.insert("const_fold".into());
            }
        }
        for (a, b) in id_merges {
            if self.union(a, b) {
                folds += 1;
                unions += 1;
                fired_names.insert("const_branch_fold".into());
            }
        }
        for (cid, lo, hi, x) in clamp_swaps {
            if self.node_count() >= max_nodes {
                break;
            }
            let m_hi_x = self.add(ENode::app("Min", vec![hi, x]));
            let swapped = self.add(ENode::app("Max", vec![lo, m_hi_x]));
            if self.union(cid, swapped) {
                unions += 1;
                fired_names.insert("guarded_clamp_max_min".into());
            }
        }
        for (cid, lo, hi, x) in if_clamp_min_max {
            if self.node_count() >= max_nodes {
                break;
            }
            let m_lo_x = self.add(ENode::app("Max", vec![lo, x]));
            let swapped = self.add(ENode::app("Min", vec![hi, m_lo_x]));
            if self.union(cid, swapped) {
                unions += 1;
                fired_names.insert("guarded_clamp_min_max".into());
            }
        }
        (folds, unions)
    }

    pub fn saturate(
        &mut self,
        rules: &[RewriteRule],
        active_facts: &BTreeSet<String>,
        limits: SaturationLimits,
        early_stop_pair: Option<(Id, Id)>,
    ) -> SaturationStats {
        let mut iterations = 0usize;
        let mut rules_fired = 0usize;
        let mut all_fired_names: BTreeSet<String> = BTreeSet::new();
        let mut constant_folds = 0usize;
        let mut unions_performed = 0usize;
        let mut saturated_cleanly = false;
        let mut early_stopped_proved = false;

        if let Some((a, b)) = early_stop_pair {
            if self.find(a) == self.find(b) {
                return SaturationStats {
                    iterations: 0,
                    saturated_cleanly: true,
                    early_stopped_proved: true,
                    rules_fired: 0,
                    fired_rule_names: Vec::new(),
                    constant_folds: 0,
                    unions_performed: 0,
                    eclasses: self.class_count(),
                    enodes: self.node_count(),
                };
            }
        }

        for _ in 0..limits.max_iters {
            iterations += 1;
            let mut changed_this_iter = false;

            let (folds, fold_unions) =
                self.apply_constant_folding_and_guards(limits.max_nodes, &mut all_fired_names);
            if fold_unions > 0 {
                constant_folds += folds;
                unions_performed += fold_unions;
                changed_this_iter = true;
                self.rebuild();
                if let Some((a, b)) = early_stop_pair {
                    if self.find(a) == self.find(b) {
                        early_stopped_proved = true;
                        break;
                    }
                }
            }

            let mut planned: Vec<(Id, Pat, BTreeMap<String, Id>, String)> = Vec::new();
            for rule in rules {
                if !rule
                    .required_facts
                    .iter()
                    .all(|req| active_facts.contains(req))
                {
                    continue;
                }
                for (matched_id, subst) in self.ematch(
                    &rule.lhs,
                    limits.max_matches_per_rule_per_iter,
                    limits.max_substs_per_class,
                ) {
                    planned.push((matched_id, rule.rhs.clone(), subst, rule.name.clone()));
                }
            }

            let mut applied_rules_this_iter = BTreeSet::new();
            for (lhs_id, rhs_pat, subst, rule_name) in planned {
                if self.node_count() >= limits.max_nodes {
                    break;
                }
                let before_nodes = self.node_count();
                if let Some(rhs_id) = self.instantiate(&rhs_pat, &subst) {
                    if self.node_count() > before_nodes {
                        changed_this_iter = true;
                    }
                    if self.union(lhs_id, rhs_id) {
                        unions_performed += 1;
                        changed_this_iter = true;
                        applied_rules_this_iter.insert(rule_name.clone());
                        all_fired_names.insert(rule_name);
                    }
                }
            }

            rules_fired += applied_rules_this_iter.len();
            self.rebuild();

            if let Some((a, b)) = early_stop_pair {
                if self.find(a) == self.find(b) {
                    early_stopped_proved = true;
                    break;
                }
            }
            if !changed_this_iter {
                saturated_cleanly = true;
                break;
            }
            if self.node_count() >= limits.max_nodes {
                break;
            }
        }

        SaturationStats {
            iterations,
            saturated_cleanly,
            early_stopped_proved,
            rules_fired,
            fired_rule_names: all_fired_names.into_iter().collect(),
            constant_folds,
            unions_performed,
            eclasses: self.class_count(),
            enodes: self.node_count(),
        }
    }

    pub fn compute_best_nodes(&self, cost_model: &CostModel) -> BTreeMap<Id, (u64, ENode)> {
        let mut best: BTreeMap<Id, (u64, ENode)> = BTreeMap::new();
        loop {
            let mut changed = false;
            for (&cid, cls) in &self.classes {
                for node in &cls.nodes {
                    let mut total = cost_model.op_cost(&node.op);
                    let mut all_ready = true;
                    for &child in &node.args {
                        let croot = self.uf.find(child);
                        if let Some(&(child_cost, _)) = best.get(&croot) {
                            total = total.saturating_add(child_cost);
                        } else {
                            all_ready = false;
                            break;
                        }
                    }
                    if !all_ready {
                        continue;
                    }
                    let replace = match best.get(&cid) {
                        None => true,
                        Some((cur_cost, cur_node)) => {
                            total < *cur_cost || (total == *cur_cost && node < cur_node)
                        }
                    };
                    if replace {
                        best.insert(cid, (total, node.clone()));
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        best
    }

    pub fn reconstruct(
        &self,
        cid: Id,
        best: &BTreeMap<Id, (u64, ENode)>,
        depth: usize,
    ) -> Option<RecExpr> {
        if depth > MAX_RECONSTRUCT_DEPTH {
            return None;
        }
        let root = self.uf.find(cid);
        let (_, node) = best.get(&root)?;
        if node.args.is_empty() {
            Some(RecExpr::Atom(node.op.clone()))
        } else {
            let mut args = Vec::with_capacity(node.args.len());
            for &child in &node.args {
                args.push(self.reconstruct(child, best, depth + 1)?);
            }
            Some(RecExpr::App(node.op.clone(), args))
        }
    }
}

/// Sound algebraic, boolean, comparison, negation-pushing, and control-flow rewrite rules
/// promoted from Wave E1/E4.
pub fn standard_ast_equivalence_rules() -> Vec<RewriteRule> {
    let a = || Pat::var("a");
    let b = || Pat::var("b");
    let c = || Pat::var("c");
    let x = || Pat::var("x");
    let y = || Pat::var("y");
    let lo = || Pat::var("lo");
    let hi = || Pat::var("hi");
    let c0 = || Pat::leaf("const:0");
    let c1 = || Pat::leaf("const:1");
    let c2 = || Pat::leaf("const:2");
    let c3 = || Pat::leaf("const:3");
    let app = |op: &str, args: Vec<Pat>| Pat::app(op, args);

    vec![
        // Commutativity
        RewriteRule::new(
            "add_comm",
            app("Add", vec![a(), b()]),
            app("Add", vec![b(), a()]),
        ),
        RewriteRule::new(
            "mul_comm",
            app("Mul", vec![a(), b()]),
            app("Mul", vec![b(), a()]),
        ),
        RewriteRule::new(
            "min_comm",
            app("Min", vec![a(), b()]),
            app("Min", vec![b(), a()]),
        ),
        RewriteRule::new(
            "max_comm",
            app("Max", vec![a(), b()]),
            app("Max", vec![b(), a()]),
        ),
        RewriteRule::new(
            "eq_comm",
            app("Eq", vec![a(), b()]),
            app("Eq", vec![b(), a()]),
        ),
        RewriteRule::new(
            "neq_comm",
            app("Neq", vec![a(), b()]),
            app("Neq", vec![b(), a()]),
        ),
        RewriteRule::new(
            "and_comm",
            app("And", vec![a(), b()]),
            app("And", vec![b(), a()]),
        ),
        RewriteRule::new(
            "or_comm",
            app("Or", vec![a(), b()]),
            app("Or", vec![b(), a()]),
        ),
        // Associativity
        RewriteRule::new(
            "add_assoc_r",
            app("Add", vec![app("Add", vec![a(), b()]), c()]),
            app("Add", vec![a(), app("Add", vec![b(), c()])]),
        ),
        RewriteRule::new(
            "mul_assoc_r",
            app("Mul", vec![app("Mul", vec![a(), b()]), c()]),
            app("Mul", vec![a(), app("Mul", vec![b(), c()])]),
        ),
        RewriteRule::new(
            "min_assoc_r",
            app("Min", vec![app("Min", vec![a(), b()]), c()]),
            app("Min", vec![a(), app("Min", vec![b(), c()])]),
        ),
        RewriteRule::new(
            "max_assoc_r",
            app("Max", vec![app("Max", vec![a(), b()]), c()]),
            app("Max", vec![a(), app("Max", vec![b(), c()])]),
        ),
        RewriteRule::new(
            "and_assoc_r",
            app("And", vec![app("And", vec![a(), b()]), c()]),
            app("And", vec![a(), app("And", vec![b(), c()])]),
        ),
        RewriteRule::new(
            "or_assoc_r",
            app("Or", vec![app("Or", vec![a(), b()]), c()]),
            app("Or", vec![a(), app("Or", vec![b(), c()])]),
        ),
        // Identity, zero, negation pushing, doubling/tripling, distributivity
        RewriteRule::new("add_zero", app("Add", vec![x(), c0()]), x()),
        RewriteRule::new("sub_zero", app("Sub", vec![x(), c0()]), x()),
        RewriteRule::new("sub_self", app("Sub", vec![x(), x()]), c0()),
        RewriteRule::new(
            "zero_sub",
            app("Sub", vec![c0(), x()]),
            app("Neg", vec![x()]),
        ),
        RewriteRule::new("mul_one", app("Mul", vec![x(), c1()]), x()),
        RewriteRule::new("mul_zero", app("Mul", vec![x(), c0()]), c0()),
        RewriteRule::new("div_one", app("Div", vec![x(), c1()]), x()),
        RewriteRule::new("neg_neg", app("Neg", vec![app("Neg", vec![x()])]), x()),
        RewriteRule::new(
            "neg_sub",
            app("Neg", vec![app("Sub", vec![a(), b()])]),
            app("Sub", vec![b(), a()]),
        ),
        RewriteRule::new(
            "neg_add",
            app("Neg", vec![app("Add", vec![a(), b()])]),
            app("Sub", vec![app("Neg", vec![a()]), b()]),
        ),
        RewriteRule::new(
            "add_neg",
            app("Add", vec![x(), app("Neg", vec![y()])]),
            app("Sub", vec![x(), y()]),
        ),
        RewriteRule::new(
            "sub_neg",
            app("Sub", vec![x(), app("Neg", vec![y()])]),
            app("Add", vec![x(), y()]),
        ),
        RewriteRule::new(
            "add_self_mul2",
            app("Add", vec![x(), x()]),
            app("Mul", vec![c2(), x()]),
        ),
        RewriteRule::new(
            "add_mul2_mul3",
            app("Add", vec![x(), app("Mul", vec![c2(), x()])]),
            app("Mul", vec![c3(), x()]),
        ),
        RewriteRule::new(
            "mul_add_dist_l",
            app("Mul", vec![a(), app("Add", vec![b(), c()])]),
            app(
                "Add",
                vec![app("Mul", vec![a(), b()]), app("Mul", vec![a(), c()])],
            ),
        ),
        RewriteRule::new(
            "mul_sub_dist_l",
            app("Mul", vec![a(), app("Sub", vec![b(), c()])]),
            app(
                "Sub",
                vec![app("Mul", vec![a(), b()]), app("Mul", vec![a(), c()])],
            ),
        ),
        // Subtraction/addition commutation, association & cancellation
        RewriteRule::new(
            "sub_add_assoc_1",
            app("Sub", vec![app("Add", vec![a(), b()]), c()]),
            app("Add", vec![a(), app("Sub", vec![b(), c()])]),
        ),
        RewriteRule::new(
            "add_sub_comm",
            app("Add", vec![app("Sub", vec![a(), b()]), c()]),
            app("Sub", vec![app("Add", vec![a(), c()]), b()]),
        ),
        RewriteRule::new(
            "sub_add_comm",
            app("Sub", vec![app("Add", vec![a(), b()]), c()]),
            app("Add", vec![app("Sub", vec![a(), c()]), b()]),
        ),
        RewriteRule::new(
            "add_sub_assoc_r",
            app("Add", vec![a(), app("Sub", vec![b(), c()])]),
            app("Sub", vec![app("Add", vec![a(), b()]), c()]),
        ),
        RewriteRule::new(
            "sub_sub_assoc_1",
            app("Sub", vec![app("Sub", vec![a(), b()]), c()]),
            app("Sub", vec![a(), app("Add", vec![b(), c()])]),
        ),
        RewriteRule::new(
            "sub_add_to_sub_sub",
            app("Sub", vec![a(), app("Add", vec![b(), c()])]),
            app("Sub", vec![app("Sub", vec![a(), b()]), c()]),
        ),
        RewriteRule::new(
            "sub_sub_comm",
            app("Sub", vec![app("Sub", vec![a(), b()]), c()]),
            app("Sub", vec![app("Sub", vec![a(), c()]), b()]),
        ),
        RewriteRule::new(
            "sub_add_cancel_l",
            app("Sub", vec![app("Add", vec![a(), b()]), a()]),
            b(),
        ),
        RewriteRule::new(
            "sub_add_cancel_r",
            app("Sub", vec![app("Add", vec![a(), b()]), b()]),
            a(),
        ),
        RewriteRule::new(
            "add_sub_cancel",
            app("Add", vec![app("Sub", vec![a(), b()]), b()]),
            a(),
        ),
        RewriteRule::new(
            "sub_min_to_max0",
            app("Sub", vec![a(), app("Min", vec![a(), c()])]),
            app("Max", vec![c0(), app("Sub", vec![a(), c()])]),
        ),
        // Idempotence
        RewriteRule::new("min_idem", app("Min", vec![x(), x()]), x()),
        RewriteRule::new("max_idem", app("Max", vec![x(), x()]), x()),
        RewriteRule::new("and_idem", app("And", vec![x(), x()]), x()),
        RewriteRule::new("or_idem", app("Or", vec![x(), x()]), x()),
        // Canonical comparison orientation & negation pushing
        RewriteRule::new(
            "gt_to_lt",
            app("Gt", vec![a(), b()]),
            app("Lt", vec![b(), a()]),
        ),
        RewriteRule::new(
            "ge_to_le",
            app("Ge", vec![a(), b()]),
            app("Le", vec![b(), a()]),
        ),
        RewriteRule::new(
            "not_lt",
            app("Not", vec![app("Lt", vec![a(), b()])]),
            app("Le", vec![b(), a()]),
        ),
        RewriteRule::new(
            "not_le",
            app("Not", vec![app("Le", vec![a(), b()])]),
            app("Lt", vec![b(), a()]),
        ),
        RewriteRule::new(
            "not_gt",
            app("Not", vec![app("Gt", vec![a(), b()])]),
            app("Le", vec![a(), b()]),
        ),
        RewriteRule::new(
            "not_ge",
            app("Not", vec![app("Ge", vec![a(), b()])]),
            app("Lt", vec![a(), b()]),
        ),
        RewriteRule::new(
            "not_eq",
            app("Not", vec![app("Eq", vec![a(), b()])]),
            app("Neq", vec![a(), b()]),
        ),
        RewriteRule::new(
            "not_neq",
            app("Not", vec![app("Neq", vec![a(), b()])]),
            app("Eq", vec![a(), b()]),
        ),
        RewriteRule::new("not_not", app("Not", vec![app("Not", vec![x()])]), x()),
        RewriteRule::new(
            "demorgan_and",
            app("Not", vec![app("And", vec![a(), b()])]),
            app("Or", vec![app("Not", vec![a()]), app("Not", vec![b()])]),
        ),
        RewriteRule::new(
            "demorgan_or",
            app("Not", vec![app("Or", vec![a(), b()])]),
            app("And", vec![app("Not", vec![a()]), app("Not", vec![b()])]),
        ),
        // Control-flow (`If`) branch flips & all 8 `If <-> Min/Max` laws + Clamp laws
        RewriteRule::new(
            "if_not",
            app("If", vec![app("Not", vec![c()]), a(), b()]),
            app("If", vec![c(), b(), a()]),
        ),
        RewriteRule::new(
            "if_neq_flip",
            app("If", vec![app("Neq", vec![a(), b()]), x(), y()]),
            app("If", vec![app("Eq", vec![a(), b()]), y(), x()]),
        ),
        RewriteRule::new(
            "if_eq_flip",
            app("If", vec![app("Eq", vec![a(), b()]), x(), y()]),
            app("If", vec![app("Neq", vec![a(), b()]), y(), x()]),
        ),
        RewriteRule::new(
            "if_le_flip",
            app("If", vec![app("Le", vec![a(), b()]), x(), y()]),
            app("If", vec![app("Lt", vec![b(), a()]), y(), x()]),
        ),
        RewriteRule::new(
            "if_lt_flip",
            app("If", vec![app("Lt", vec![a(), b()]), x(), y()]),
            app("If", vec![app("Le", vec![b(), a()]), y(), x()]),
        ),
        RewriteRule::new(
            "if_ge_flip",
            app("If", vec![app("Ge", vec![a(), b()]), x(), y()]),
            app("If", vec![app("Lt", vec![a(), b()]), y(), x()]),
        ),
        RewriteRule::new(
            "if_gt_flip",
            app("If", vec![app("Gt", vec![a(), b()]), x(), y()]),
            app("If", vec![app("Le", vec![a(), b()]), y(), x()]),
        ),
        RewriteRule::new("if_same", app("If", vec![c(), x(), x()]), x()),
        RewriteRule::new(
            "if_lt_max",
            app("If", vec![app("Lt", vec![a(), b()]), b(), a()]),
            app("Max", vec![a(), b()]),
        ),
        RewriteRule::new(
            "if_le_max",
            app("If", vec![app("Le", vec![a(), b()]), b(), a()]),
            app("Max", vec![a(), b()]),
        ),
        RewriteRule::new(
            "if_gt_max",
            app("If", vec![app("Gt", vec![a(), b()]), a(), b()]),
            app("Max", vec![a(), b()]),
        ),
        RewriteRule::new(
            "if_ge_max",
            app("If", vec![app("Ge", vec![a(), b()]), a(), b()]),
            app("Max", vec![a(), b()]),
        ),
        RewriteRule::new(
            "if_lt_min",
            app("If", vec![app("Lt", vec![a(), b()]), a(), b()]),
            app("Min", vec![a(), b()]),
        ),
        RewriteRule::new(
            "if_le_min",
            app("If", vec![app("Le", vec![a(), b()]), a(), b()]),
            app("Min", vec![a(), b()]),
        ),
        RewriteRule::new(
            "if_gt_min",
            app("If", vec![app("Gt", vec![a(), b()]), b(), a()]),
            app("Min", vec![a(), b()]),
        ),
        RewriteRule::new(
            "if_ge_min",
            app("If", vec![app("Ge", vec![a(), b()]), b(), a()]),
            app("Min", vec![a(), b()]),
        ),
        RewriteRule::new(
            "clamp_to_min_max",
            app("Clamp", vec![x(), lo(), hi()]),
            app("Min", vec![hi(), app("Max", vec![lo(), x()])]),
        ),
        RewriteRule::new(
            "min_max_to_clamp",
            app("Min", vec![hi(), app("Max", vec![lo(), x()])]),
            app("Clamp", vec![x(), lo(), hi()]),
        ),
        RewriteRule::guarded(
            "if_and_fuse",
            app("If", vec![a(), app("If", vec![b(), x(), y()]), y()]),
            app("If", vec![app("And", vec![a(), b()]), x(), y()]),
            &["pure_int_ssa"],
        ),
        RewriteRule::guarded(
            "if_or_fuse",
            app("If", vec![a(), x(), app("If", vec![b(), x(), y()])]),
            app("If", vec![app("Or", vec![a(), b()]), x(), y()]),
            &["pure_int_ssa"],
        ),
    ]
}

// ===========================================================================
// PART 2: Reusable Typed Program / Expression AST & Bounded Evaluator
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AstBinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Min,
    Max,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl AstBinOp {
    pub fn egraph_op(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Sub => "Sub",
            Self::Mul => "Mul",
            Self::Div => "Div",
            Self::Mod => "Mod",
            Self::Min => "Min",
            Self::Max => "Max",
            Self::Eq => "Eq",
            Self::Neq => "Neq",
            Self::Lt => "Lt",
            Self::Le => "Le",
            Self::Gt => "Gt",
            Self::Ge => "Ge",
            Self::And => "And",
            Self::Or => "Or",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AstExpr {
    Int(i64),
    Var(String),
    Neg(Box<AstExpr>),
    Not(Box<AstExpr>),
    Bin(AstBinOp, Box<AstExpr>, Box<AstExpr>),
    Clamp(Box<AstExpr>, Box<AstExpr>, Box<AstExpr>),
    If {
        cond: Box<AstExpr>,
        then_br: Box<AstExpr>,
        else_br: Box<AstExpr>,
    },
}

#[allow(clippy::should_implement_trait)]
impl AstExpr {
    pub fn int(v: i64) -> Self {
        Self::Int(v)
    }

    pub fn var(name: impl Into<String>) -> Self {
        Self::Var(name.into())
    }

    pub fn neg(inner: Self) -> Self {
        Self::Neg(Box::new(inner))
    }

    pub fn not(inner: Self) -> Self {
        Self::Not(Box::new(inner))
    }

    pub fn bin(op: AstBinOp, lhs: Self, rhs: Self) -> Self {
        Self::Bin(op, Box::new(lhs), Box::new(rhs))
    }

    pub fn add(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Add, lhs, rhs)
    }

    pub fn sub(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Sub, lhs, rhs)
    }

    pub fn mul(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Mul, lhs, rhs)
    }

    pub fn div(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Div, lhs, rhs)
    }

    pub fn rem(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Mod, lhs, rhs)
    }

    pub fn min(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Min, lhs, rhs)
    }

    pub fn max(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Max, lhs, rhs)
    }

    pub fn eq(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Eq, lhs, rhs)
    }

    pub fn neq(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Neq, lhs, rhs)
    }

    pub fn lt(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Lt, lhs, rhs)
    }

    pub fn le(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Le, lhs, rhs)
    }

    pub fn gt(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Gt, lhs, rhs)
    }

    pub fn ge(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Ge, lhs, rhs)
    }

    pub fn and(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::And, lhs, rhs)
    }

    pub fn or(lhs: Self, rhs: Self) -> Self {
        Self::bin(AstBinOp::Or, lhs, rhs)
    }

    pub fn clamp(x: Self, lo: Self, hi: Self) -> Self {
        Self::Clamp(Box::new(x), Box::new(lo), Box::new(hi))
    }

    pub fn if_expr(cond: Self, then_br: Self, else_br: Self) -> Self {
        Self::If {
            cond: Box::new(cond),
            then_br: Box::new(then_br),
            else_br: Box::new(else_br),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AstStmt {
    Assign(String, AstExpr),
    MultiAssign(Vec<String>, Vec<AstExpr>),
    If {
        cond: AstExpr,
        then_body: Vec<AstStmt>,
        else_body: Vec<AstStmt>,
    },
    ForRange {
        var: String,
        start: AstExpr,
        end: AstExpr,
        body: Vec<AstStmt>,
    },
    Return(AstExpr),
}

impl AstStmt {
    pub fn assign(name: impl Into<String>, expr: AstExpr) -> Self {
        Self::Assign(name.into(), expr)
    }

    pub fn multi_assign(names: Vec<String>, vals: Vec<AstExpr>) -> Self {
        Self::MultiAssign(names, vals)
    }

    pub fn if_stmt(cond: AstExpr, then_body: Vec<AstStmt>, else_body: Vec<AstStmt>) -> Self {
        Self::If {
            cond,
            then_body,
            else_body,
        }
    }

    pub fn for_range(
        var: impl Into<String>,
        start: AstExpr,
        end: AstExpr,
        body: Vec<AstStmt>,
    ) -> Self {
        Self::ForRange {
            var: var.into(),
            start,
            end,
            body,
        }
    }

    pub fn ret(expr: AstExpr) -> Self {
        Self::Return(expr)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AstProgram {
    pub label: String,
    pub params: Vec<String>,
    pub body: Vec<AstStmt>,
}

impl AstProgram {
    pub fn new(label: impl Into<String>, params: &[&str], body: Vec<AstStmt>) -> Self {
        Self {
            label: label.into(),
            params: params.iter().map(|s| (*s).to_string()).collect(),
            body,
        }
    }
}

fn eval_expr(env: &BTreeMap<String, i64>, expr: &AstExpr) -> Result<i64, String> {
    match expr {
        AstExpr::Int(v) => Ok(*v),
        AstExpr::Var(name) => env
            .get(name)
            .copied()
            .ok_or_else(|| format!("undefined variable `{name}` during evaluation")),
        AstExpr::Neg(a) => eval_expr(env, a)?
            .checked_neg()
            .ok_or_else(|| "integer overflow in negation".to_string()),
        AstExpr::Not(a) => Ok(i64::from(eval_expr(env, a)? == 0)),
        AstExpr::Bin(op, a, b) => {
            let va = eval_expr(env, a)?;
            let vb = eval_expr(env, b)?;
            match op {
                AstBinOp::Add => va
                    .checked_add(vb)
                    .ok_or_else(|| "integer overflow in add".to_string()),
                AstBinOp::Sub => va
                    .checked_sub(vb)
                    .ok_or_else(|| "integer overflow in sub".to_string()),
                AstBinOp::Mul => va
                    .checked_mul(vb)
                    .ok_or_else(|| "integer overflow in mul".to_string()),
                AstBinOp::Div => {
                    if vb == 0 {
                        return Err("division by zero".into());
                    }
                    va.checked_div(vb)
                        .ok_or_else(|| "integer overflow in div".to_string())
                }
                AstBinOp::Mod => {
                    if vb == 0 {
                        return Err("modulo by zero".into());
                    }
                    va.checked_rem(vb)
                        .ok_or_else(|| "integer overflow in mod".to_string())
                }
                AstBinOp::Min => Ok(va.min(vb)),
                AstBinOp::Max => Ok(va.max(vb)),
                AstBinOp::Eq => Ok(i64::from(va == vb)),
                AstBinOp::Neq => Ok(i64::from(va != vb)),
                AstBinOp::Lt => Ok(i64::from(va < vb)),
                AstBinOp::Le => Ok(i64::from(va <= vb)),
                AstBinOp::Gt => Ok(i64::from(va > vb)),
                AstBinOp::Ge => Ok(i64::from(va >= vb)),
                AstBinOp::And => Ok(i64::from(va != 0 && vb != 0)),
                AstBinOp::Or => Ok(i64::from(va != 0 || vb != 0)),
            }
        }
        AstExpr::Clamp(x, lo, hi) => {
            let vx = eval_expr(env, x)?;
            let vlo = eval_expr(env, lo)?;
            let vhi = eval_expr(env, hi)?;
            Ok(vx.max(vlo).min(vhi))
        }
        AstExpr::If {
            cond,
            then_br,
            else_br,
        } => {
            if eval_expr(env, cond)? != 0 {
                eval_expr(env, then_br)
            } else {
                eval_expr(env, else_br)
            }
        }
    }
}

fn eval_stmts(
    env: &mut BTreeMap<String, i64>,
    stmts: &[AstStmt],
    steps: &mut usize,
) -> Result<Option<i64>, String> {
    for stmt in stmts {
        *steps += 1;
        if *steps > MAX_EVAL_STEPS {
            return Err(format!("evaluation exceeded {MAX_EVAL_STEPS} step bound"));
        }
        match stmt {
            AstStmt::Assign(name, expr) => {
                let v = eval_expr(env, expr)?;
                env.insert(name.clone(), v);
            }
            AstStmt::MultiAssign(names, exprs) => {
                if names.len() != exprs.len() {
                    return Err("multi-assign arity mismatch".into());
                }
                let mut vals = Vec::with_capacity(exprs.len());
                for e in exprs {
                    vals.push(eval_expr(env, e)?);
                }
                for (n, v) in names.iter().zip(vals) {
                    env.insert(n.clone(), v);
                }
            }
            AstStmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let branch = if eval_expr(env, cond)? != 0 {
                    then_body
                } else {
                    else_body
                };
                if let Some(ret) = eval_stmts(env, branch, steps)? {
                    return Ok(Some(ret));
                }
            }
            AstStmt::ForRange {
                var,
                start,
                end,
                body,
            } => {
                let s = eval_expr(env, start)?;
                let e = eval_expr(env, end)?;
                if e > s && (e - s) as usize > MAX_EVAL_STEPS {
                    return Err(format!(
                        "loop trip count {} exceeds {MAX_EVAL_STEPS} bound",
                        e - s
                    ));
                }
                for i in s..e {
                    env.insert(var.clone(), i);
                    if let Some(ret) = eval_stmts(env, body, steps)? {
                        return Ok(Some(ret));
                    }
                }
            }
            AstStmt::Return(expr) => {
                return Ok(Some(eval_expr(env, expr)?));
            }
        }
    }
    Ok(None)
}

/// Deterministically execute a pure-integer `AstProgram` under finite step bounds.
pub fn eval_program(program: &AstProgram, inputs: &[i64]) -> Result<i64, String> {
    if inputs.len() != program.params.len() {
        return Err(format!(
            "program `{}` expected {} inputs, got {}",
            program.label,
            program.params.len(),
            inputs.len()
        ));
    }
    let mut env = BTreeMap::new();
    for (p, &v) in program.params.iter().zip(inputs.iter()) {
        env.insert(p.clone(), v);
    }
    let mut steps = 0usize;
    eval_stmts(&mut env, &program.body, &mut steps)?
        .ok_or_else(|| format!("program `{}` finished without returning", program.label))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzProbeResult {
    pub total_probes: usize,
    pub passed_probes: usize,
    pub first_mismatch: Option<(usize, i64, i64)>,
    pub all_passed: bool,
}

/// Deterministically generate `count` fuzz input vectors using SplitMix64 (zero deps).
pub fn generate_deterministic_fuzz_probes(
    seed: u64,
    count: usize,
    ranges: &[(i64, i64)],
) -> Vec<Vec<i64>> {
    let mut state = seed;
    let mut next_u64 = || -> u64 {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let mut row = Vec::with_capacity(ranges.len());
        for &(lo, hi) in ranges {
            if hi <= lo {
                row.push(lo);
            } else {
                let span = (hi - lo) as u64 + 1;
                let offset = (next_u64() % span) as i64;
                row.push(lo + offset);
            }
        }
        out.push(row);
    }
    out
}

/// Compare two programs across an explicit suite of fuzz probes.
pub fn fuzz_compare_programs(
    lhs: &AstProgram,
    rhs: &AstProgram,
    probes: &[Vec<i64>],
) -> Result<FuzzProbeResult, String> {
    let mut passed = 0usize;
    let mut first_mismatch = None;
    for (idx, probe) in probes.iter().enumerate() {
        let vl = eval_program(lhs, probe)?;
        let vr = eval_program(rhs, probe)?;
        if vl == vr {
            passed += 1;
        } else if first_mismatch.is_none() {
            first_mismatch = Some((idx, vl, vr));
        }
    }
    Ok(FuzzProbeResult {
        total_probes: probes.len(),
        passed_probes: passed,
        first_mismatch,
        all_passed: passed == probes.len(),
    })
}

// ===========================================================================
// PART 3: SSA Lowering, Symbolic Loop Abstraction & Diff Localization
// ===========================================================================

fn collect_assigned_vars(stmts: &[AstStmt], out: &mut BTreeSet<String>) {
    for s in stmts {
        match s {
            AstStmt::Assign(name, _) => {
                out.insert(name.clone());
            }
            AstStmt::MultiAssign(names, _) => {
                for n in names {
                    out.insert(n.clone());
                }
            }
            AstStmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_assigned_vars(then_body, out);
                collect_assigned_vars(else_body, out);
            }
            AstStmt::ForRange { body, .. } => {
                collect_assigned_vars(body, out);
            }
            AstStmt::Return(_) => {}
        }
    }
}

fn collect_read_vars_expr(e: &AstExpr, out: &mut BTreeSet<String>) {
    match e {
        AstExpr::Int(_) => {}
        AstExpr::Var(s) => {
            out.insert(s.clone());
        }
        AstExpr::Neg(a) | AstExpr::Not(a) => collect_read_vars_expr(a, out),
        AstExpr::Bin(_, a, b) => {
            collect_read_vars_expr(a, out);
            collect_read_vars_expr(b, out);
        }
        AstExpr::Clamp(a, b, c) => {
            collect_read_vars_expr(a, out);
            collect_read_vars_expr(b, out);
            collect_read_vars_expr(c, out);
        }
        AstExpr::If {
            cond,
            then_br,
            else_br,
        } => {
            collect_read_vars_expr(cond, out);
            collect_read_vars_expr(then_br, out);
            collect_read_vars_expr(else_br, out);
        }
    }
}

fn collect_read_vars_stmts(stmts: &[AstStmt], out: &mut BTreeSet<String>) {
    for s in stmts {
        match s {
            AstStmt::Assign(_, e) | AstStmt::Return(e) => collect_read_vars_expr(e, out),
            AstStmt::MultiAssign(_, vals) => {
                for v in vals {
                    collect_read_vars_expr(v, out);
                }
            }
            AstStmt::If {
                cond,
                then_body,
                else_body,
            } => {
                collect_read_vars_expr(cond, out);
                collect_read_vars_stmts(then_body, out);
                collect_read_vars_stmts(else_body, out);
            }
            AstStmt::ForRange {
                start, end, body, ..
            } => {
                collect_read_vars_expr(start, out);
                collect_read_vars_expr(end, out);
                collect_read_vars_stmts(body, out);
            }
        }
    }
}

fn lower_ast_expr(
    eg: &mut EGraph,
    env: &BTreeMap<String, Id>,
    expr: &AstExpr,
) -> Result<Id, String> {
    Ok(match expr {
        AstExpr::Int(v) => eg.add_const(*v),
        AstExpr::Var(name) => *env
            .get(name)
            .ok_or_else(|| format!("undefined variable `{name}` during SSA lowering"))?,
        AstExpr::Neg(a) => {
            let ia = lower_ast_expr(eg, env, a)?;
            eg.add(ENode::app("Neg", vec![ia]))
        }
        AstExpr::Not(a) => {
            let ia = lower_ast_expr(eg, env, a)?;
            eg.add(ENode::app("Not", vec![ia]))
        }
        AstExpr::Bin(op, a, b) => {
            let ia = lower_ast_expr(eg, env, a)?;
            let ib = lower_ast_expr(eg, env, b)?;
            eg.add(ENode::app(op.egraph_op(), vec![ia, ib]))
        }
        AstExpr::Clamp(x, lo, hi) => {
            let ix = lower_ast_expr(eg, env, x)?;
            let ilo = lower_ast_expr(eg, env, lo)?;
            let ihi = lower_ast_expr(eg, env, hi)?;
            eg.add(ENode::app("Clamp", vec![ix, ilo, ihi]))
        }
        AstExpr::If {
            cond,
            then_br,
            else_br,
        } => {
            let ic = lower_ast_expr(eg, env, cond)?;
            let it = lower_ast_expr(eg, env, then_br)?;
            let ie = lower_ast_expr(eg, env, else_br)?;
            eg.add(ENode::app("If", vec![ic, it, ie]))
        }
    })
}

fn lower_straight_or_branch_stmts(
    eg: &mut EGraph,
    env: &mut BTreeMap<String, Id>,
    stmts: &[AstStmt],
    last_assigned: &mut Option<Id>,
) -> Result<Option<Id>, String> {
    for (idx, stmt) in stmts.iter().enumerate() {
        match stmt {
            AstStmt::Assign(name, expr) => {
                let val = lower_ast_expr(eg, env, expr)?;
                env.insert(name.clone(), val);
                *last_assigned = Some(val);
            }
            AstStmt::MultiAssign(names, vals) => {
                if names.len() != vals.len() {
                    return Err("multi-assign arity mismatch during SSA lowering".into());
                }
                let mut evaled = Vec::with_capacity(vals.len());
                for v in vals {
                    evaled.push(lower_ast_expr(eg, env, v)?);
                }
                for (n, v) in names.iter().zip(evaled) {
                    env.insert(n.clone(), v);
                    *last_assigned = Some(v);
                }
            }
            AstStmt::Return(expr) => {
                let val = lower_ast_expr(eg, env, expr)?;
                return Ok(Some(val));
            }
            AstStmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let cond_id = lower_ast_expr(eg, env, cond)?;
                let mut then_env = env.clone();
                let mut else_env = env.clone();
                let mut then_last = *last_assigned;
                let mut else_last = *last_assigned;
                let then_ret =
                    lower_straight_or_branch_stmts(eg, &mut then_env, then_body, &mut then_last)?;
                let else_ret =
                    lower_straight_or_branch_stmts(eg, &mut else_env, else_body, &mut else_last)?;

                match (then_ret, else_ret) {
                    (Some(rt), Some(re)) => {
                        let merged = if eg.find(rt) == eg.find(re) {
                            rt
                        } else {
                            eg.add(ENode::app("If", vec![cond_id, rt, re]))
                        };
                        return Ok(Some(merged));
                    }
                    (Some(rt), None) => {
                        let rest = &stmts[idx + 1..];
                        let mut rest_env = else_env;
                        let mut rest_last = else_last;
                        let re = lower_straight_or_branch_stmts(
                            eg,
                            &mut rest_env,
                            rest,
                            &mut rest_last,
                        )?
                        .or(rest_last)
                        .ok_or_else(|| "else fallthrough has no return value".to_string())?;
                        let merged = if eg.find(rt) == eg.find(re) {
                            rt
                        } else {
                            eg.add(ENode::app("If", vec![cond_id, rt, re]))
                        };
                        return Ok(Some(merged));
                    }
                    (None, Some(re)) => {
                        let rest = &stmts[idx + 1..];
                        let mut rest_env = then_env;
                        let mut rest_last = then_last;
                        let rt = lower_straight_or_branch_stmts(
                            eg,
                            &mut rest_env,
                            rest,
                            &mut rest_last,
                        )?
                        .or(rest_last)
                        .ok_or_else(|| "then fallthrough has no return value".to_string())?;
                        let merged = if eg.find(rt) == eg.find(re) {
                            rt
                        } else {
                            eg.add(ENode::app("If", vec![cond_id, rt, re]))
                        };
                        return Ok(Some(merged));
                    }
                    (None, None) => {
                        let mut merged_env = BTreeMap::new();
                        for (k, &vt) in &then_env {
                            if let Some(&ve) = else_env.get(k) {
                                let v = if eg.find(vt) == eg.find(ve) {
                                    vt
                                } else {
                                    eg.add(ENode::app("If", vec![cond_id, vt, ve]))
                                };
                                merged_env.insert(k.clone(), v);
                            }
                        }
                        *env = merged_env;
                        if let (Some(lt), Some(le)) = (then_last, else_last) {
                            *last_assigned = Some(if eg.find(lt) == eg.find(le) {
                                lt
                            } else {
                                eg.add(ENode::app("If", vec![cond_id, lt, le]))
                            });
                        }
                    }
                }
            }
            AstStmt::ForRange { .. } => {
                return Err("nested/unexpected loop inside straight-line segment".into());
            }
        }
    }
    Ok(None)
}

fn collect_cand_leaves(
    eg: &EGraph,
    id: Id,
    visited: &mut BTreeSet<Id>,
    out: &mut BTreeSet<String>,
) {
    let root = eg.find(id);
    if !visited.insert(root) {
        return;
    }
    if let Some(cls) = eg.classes.get(&root) {
        for n in &cls.nodes {
            if let Some(name) = n.op.strip_prefix("cand:") {
                out.insert(name.to_string());
            }
            for &ch in &n.args {
                collect_cand_leaves(eg, ch, visited, out);
            }
        }
    }
}

fn compute_live_loop_vars(
    pre_env: &BTreeMap<String, Id>,
    loop_var: &str,
    body: &[AstStmt],
    post_stmts: &[AstStmt],
) -> Result<Vec<String>, String> {
    let mut assigned_in_loop = BTreeSet::new();
    collect_assigned_vars(body, &mut assigned_in_loop);
    assigned_in_loop.remove(loop_var);

    let candidates: Vec<String> = pre_env
        .keys()
        .filter(|k| assigned_in_loop.contains(*k))
        .cloned()
        .collect();
    if candidates.is_empty() {
        return Ok(Vec::new());
    }

    let mut scratch_eg = EGraph::new();
    let mut scratch_env = BTreeMap::new();
    for k in pre_env.keys() {
        let sym = if assigned_in_loop.contains(k) {
            scratch_eg.add(ENode::leaf(format!("cand:{k}")))
        } else {
            scratch_eg.add(ENode::leaf(format!("ro:{k}")))
        };
        scratch_env.insert(k.clone(), sym);
    }
    let idx_sym = scratch_eg.add(ENode::leaf("loop_idx:0"));
    scratch_env.insert(loop_var.to_string(), idx_sym);

    let mut last_a = None;
    let body_ret =
        lower_straight_or_branch_stmts(&mut scratch_eg, &mut scratch_env, body, &mut last_a)?;
    if body_ret.is_some() {
        return Err("early return inside loop not supported by inductive abstraction".into());
    }

    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for c in &candidates {
        let mut used = BTreeSet::new();
        if let Some(&id) = scratch_env.get(c) {
            let mut visited = BTreeSet::new();
            collect_cand_leaves(&scratch_eg, id, &mut visited, &mut used);
        }
        deps.insert(c.clone(), used);
    }

    let mut post_reads = BTreeSet::new();
    collect_read_vars_stmts(post_stmts, &mut post_reads);

    let mut live: BTreeSet<String> = candidates
        .iter()
        .filter(|c| post_reads.contains(*c))
        .cloned()
        .collect();

    loop {
        let before = live.len();
        let snapshot: Vec<String> = live.iter().cloned().collect();
        for u in snapshot {
            if let Some(u_deps) = deps.get(&u) {
                for v in u_deps {
                    live.insert(v.clone());
                }
            }
        }
        if live.len() == before {
            break;
        }
    }

    Ok(candidates
        .into_iter()
        .filter(|c| live.contains(c))
        .collect())
}

#[derive(Debug, Clone)]
struct LoweredLoopInfo {
    start_id: Id,
    end_id: Id,
    state_vars: Vec<(String, Id, Id)>,
}

#[derive(Debug, Clone)]
struct LoweredProgram {
    loop_info: Option<LoweredLoopInfo>,
    return_id: Id,
}

type SplitLoop<'a> = (
    &'a [AstStmt],
    &'a str,
    &'a AstExpr,
    &'a AstExpr,
    &'a [AstStmt],
    &'a [AstStmt],
);

fn split_single_top_loop(stmts: &[AstStmt]) -> Option<SplitLoop<'_>> {
    let loop_positions: Vec<usize> = stmts
        .iter()
        .enumerate()
        .filter_map(|(i, s)| matches!(s, AstStmt::ForRange { .. }).then_some(i))
        .collect();
    if loop_positions.len() != 1 {
        return None;
    }
    let idx = loop_positions[0];
    if let AstStmt::ForRange {
        var,
        start,
        end,
        body,
    } = &stmts[idx]
    {
        Some((
            &stmts[..idx],
            var.as_str(),
            start,
            end,
            body.as_slice(),
            &stmts[idx + 1..],
        ))
    } else {
        None
    }
}

fn build_init_env(eg: &mut EGraph, param_names: &[String]) -> BTreeMap<String, Id> {
    let mut env = BTreeMap::new();
    for (idx, name) in param_names.iter().enumerate() {
        let id = eg.add(ENode::leaf(format!("param:{idx}")));
        eg.tag_class(id, "nonneg");
        env.insert(name.clone(), id);
    }
    env
}

fn lower_loop_program(
    eg: &mut EGraph,
    param_names: &[String],
    split: SplitLoop<'_>,
    ordered_live_vars: &[String],
) -> Result<LoweredProgram, String> {
    let (pre, loop_var, start, end, body, post) = split;
    let mut env = build_init_env(eg, param_names);
    let mut last_a = None;
    if let Some(early) = lower_straight_or_branch_stmts(eg, &mut env, pre, &mut last_a)? {
        return Ok(LoweredProgram {
            loop_info: None,
            return_id: early,
        });
    }
    let start_id = lower_ast_expr(eg, &env, start)?;
    let end_id = lower_ast_expr(eg, &env, end)?;

    let mut init_ids = Vec::with_capacity(ordered_live_vars.len());
    let mut body_env = env.clone();
    for (slot, vname) in ordered_live_vars.iter().enumerate() {
        let init_id = *env
            .get(vname)
            .ok_or_else(|| format!("missing init for loop var `{vname}`"))?;
        init_ids.push(init_id);
        let sym = eg.add(ENode::leaf(format!("state:{slot}")));
        body_env.insert(vname.clone(), sym);
    }
    let idx_sym = eg.add(ENode::leaf("loop_idx:0"));
    body_env.insert(loop_var.to_string(), idx_sym);

    let mut body_last = None;
    let body_ret = lower_straight_or_branch_stmts(eg, &mut body_env, body, &mut body_last)?;
    if body_ret.is_some() {
        return Err("early return inside loop not supported".into());
    }

    let mut next_ids = Vec::with_capacity(ordered_live_vars.len());
    let mut state_vars = Vec::with_capacity(ordered_live_vars.len());
    for (slot, vname) in ordered_live_vars.iter().enumerate() {
        let nxt = *body_env
            .get(vname)
            .ok_or_else(|| format!("loop var `{vname}` lost after body"))?;
        next_ids.push(nxt);
        state_vars.push((vname.clone(), init_ids[slot], nxt));
    }

    let init_tuple = eg.add(ENode::app("Init", init_ids));
    let step_tuple = eg.add(ENode::app("Step", next_ids));
    let loop_id = eg.add(ENode::app(
        "Loop",
        vec![start_id, end_id, init_tuple, step_tuple],
    ));

    let mut post_env = env;
    for (slot, vname) in ordered_live_vars.iter().enumerate() {
        let slot_c = eg.add_const(slot as i64);
        let out_id = eg.add(ENode::app("LoopOut", vec![loop_id, slot_c]));
        post_env.insert(vname.clone(), out_id);
    }
    let mut post_last = None;
    let ret_id = lower_straight_or_branch_stmts(eg, &mut post_env, post, &mut post_last)?
        .or(post_last)
        .ok_or_else(|| "program has no return value after loop".to_string())?;

    Ok(LoweredProgram {
        loop_info: Some(LoweredLoopInfo {
            start_id,
            end_id,
            state_vars,
        }),
        return_id: ret_id,
    })
}

fn lower_straight_program(
    eg: &mut EGraph,
    param_names: &[String],
    stmts: &[AstStmt],
) -> Result<LoweredProgram, String> {
    let mut env = build_init_env(eg, param_names);
    let mut last_a = None;
    let ret_id = lower_straight_or_branch_stmts(eg, &mut env, stmts, &mut last_a)?
        .or(last_a)
        .ok_or_else(|| "program has no return value".to_string())?;
    Ok(LoweredProgram {
        loop_info: None,
        return_id: ret_id,
    })
}

fn generate_permutations(n: usize) -> Vec<Vec<usize>> {
    fn rec(cur: &mut Vec<usize>, used: &mut [bool], out: &mut Vec<Vec<usize>>) {
        if cur.len() == used.len() {
            out.push(cur.clone());
            return;
        }
        for i in 0..used.len() {
            if !used[i] {
                used[i] = true;
                cur.push(i);
                rec(cur, used, out);
                cur.pop();
                used[i] = false;
            }
        }
    }
    let mut out = Vec::new();
    let mut cur = Vec::with_capacity(n);
    let mut used = vec![false; n];
    rec(&mut cur, &mut used, &mut out);
    out
}

fn candidate_rhs_orders(
    eg: &EGraph,
    l_live: &[String],
    l_pre_env: &BTreeMap<String, Id>,
    r_live: &[String],
    r_pre_env: &BTreeMap<String, Id>,
) -> Vec<Vec<String>> {
    let m = l_live.len();
    if m != r_live.len() || m == 0 {
        return vec![r_live.to_vec()];
    }
    let mut orders: Vec<Vec<String>> = Vec::new();
    let r_set: BTreeSet<&str> = r_live.iter().map(String::as_str).collect();
    if l_live.iter().all(|v| r_set.contains(v.as_str())) {
        orders.push(l_live.to_vec());
    }
    if m <= 4 {
        let l_inits: Vec<Id> = l_live.iter().map(|v| eg.find(l_pre_env[v])).collect();
        let r_inits: Vec<Id> = r_live.iter().map(|v| eg.find(r_pre_env[v])).collect();
        for perm in generate_permutations(m) {
            if (0..m).all(|j| l_inits[j] == r_inits[perm[j]]) {
                let ord: Vec<String> = perm.iter().map(|&idx| r_live[idx].clone()).collect();
                if !orders.contains(&ord) {
                    orders.push(ord);
                }
            }
        }
    }
    if orders.is_empty() {
        orders.push(r_live.to_vec());
    }
    orders
}

fn pretty_recexpr(expr: &RecExpr, param_names: &[String], state_names: &[String]) -> String {
    match expr {
        RecExpr::Atom(s) => {
            if let Some(v) = s.strip_prefix("const:") {
                v.to_string()
            } else if let Some(idx_s) = s.strip_prefix("param:") {
                if let Ok(idx) = idx_s.parse::<usize>() {
                    if let Some(name) = param_names.get(idx) {
                        return name.clone();
                    }
                }
                s.clone()
            } else if let Some(idx_s) = s.strip_prefix("state:") {
                if let Ok(idx) = idx_s.parse::<usize>() {
                    if let Some(name) = state_names.get(idx) {
                        return name.clone();
                    }
                }
                s.clone()
            } else if s == "loop_idx:0" {
                "i".to_string()
            } else {
                s.clone()
            }
        }
        RecExpr::App(op, args) => {
            let p = |i: usize| pretty_recexpr(&args[i], param_names, state_names);
            match (op.as_str(), args.len()) {
                ("Add", 2) => format!("({} + {})", p(0), p(1)),
                ("Sub", 2) => format!("({} - {})", p(0), p(1)),
                ("Mul", 2) => format!("({} * {})", p(0), p(1)),
                ("Div", 2) => format!("({} / {})", p(0), p(1)),
                ("Mod", 2) => format!("({} % {})", p(0), p(1)),
                ("Neg", 1) => format!("(-{})", p(0)),
                ("Not", 1) => format!("not({})", p(0)),
                ("Eq", 2) => format!("({} == {})", p(0), p(1)),
                ("Neq", 2) => format!("({} != {})", p(0), p(1)),
                ("Lt", 2) => format!("({} < {})", p(0), p(1)),
                ("Le", 2) => format!("({} <= {})", p(0), p(1)),
                ("Gt", 2) => format!("({} > {})", p(0), p(1)),
                ("Ge", 2) => format!("({} >= {})", p(0), p(1)),
                ("And", 2) => format!("({} and {})", p(0), p(1)),
                ("Or", 2) => format!("({} or {})", p(0), p(1)),
                ("Min", 2) => format!("min({}, {})", p(0), p(1)),
                ("Max", 2) => format!("max({}, {})", p(0), p(1)),
                ("Clamp", 3) => format!("clamp({}, {}, {})", p(0), p(1), p(2)),
                ("If", 3) => format!("if {} {{ {} }} else {{ {} }}", p(0), p(1), p(2)),
                ("LoopOut", 2) => {
                    if let RecExpr::Atom(a) = &args[1] {
                        if let Some(idx_s) = a.strip_prefix("const:") {
                            if let Ok(idx) = idx_s.parse::<usize>() {
                                if let Some(name) = state_names.get(idx) {
                                    return name.clone();
                                }
                            }
                        }
                    }
                    format!("loop_out({})", p(1))
                }
                _ => {
                    let parts: Vec<String> = args
                        .iter()
                        .map(|a| pretty_recexpr(a, param_names, state_names))
                        .collect();
                    format!("{op}({})", parts.join(", "))
                }
            }
        }
    }
}

fn pretty_eclass(
    eg: &EGraph,
    best: &BTreeMap<Id, (u64, ENode)>,
    id: Id,
    param_names: &[String],
    state_names: &[String],
) -> String {
    let root = eg.find(id);
    if let Some(expr) = eg.reconstruct(root, best, 0) {
        let s = pretty_recexpr(&expr, param_names, state_names);
        if s.chars().count() > MAX_PRETTY_LEN {
            let mut out: String = s.chars().take(MAX_PRETTY_LEN - 3).collect();
            out.push_str("...");
            out
        } else {
            s
        }
    } else {
        format!("{root}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EClassDiff {
    pub location: String,
    pub path: Vec<String>,
    pub lhs_expr: String,
    pub rhs_expr: String,
    pub summary: String,
}

impl EClassDiff {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("location".into(), JsonValue::String(self.location.clone()));
        map.insert(
            "path".into(),
            JsonValue::Array(self.path.iter().cloned().map(JsonValue::String).collect()),
        );
        map.insert("lhs_expr".into(), JsonValue::String(self.lhs_expr.clone()));
        map.insert("rhs_expr".into(), JsonValue::String(self.rhs_expr.clone()));
        map.insert("summary".into(), JsonValue::String(self.summary.clone()));
        JsonValue::Object(map)
    }
}

#[allow(clippy::too_many_arguments)]
fn descend_minimal_diff(
    eg: &EGraph,
    best: &BTreeMap<Id, (u64, ENode)>,
    l_id: Id,
    r_id: Id,
    param_names: &[String],
    state_names: &[String],
    path: &mut Vec<String>,
    depth: usize,
) -> (String, String, Vec<String>) {
    let lr = eg.find(l_id);
    let rr = eg.find(r_id);
    if depth >= MAX_DIFF_DEPTH {
        return (
            pretty_eclass(eg, best, lr, param_names, state_names),
            pretty_eclass(eg, best, rr, param_names, state_names),
            path.clone(),
        );
    }
    let (Some((_, l_node)), Some((_, r_node))) = (best.get(&lr), best.get(&rr)) else {
        return (
            pretty_eclass(eg, best, lr, param_names, state_names),
            pretty_eclass(eg, best, rr, param_names, state_names),
            path.clone(),
        );
    };

    if l_node.op == "If" && r_node.op == "If" && l_node.args.len() == 3 && r_node.args.len() == 3 {
        let c_eq = eg.find(l_node.args[0]) == eg.find(r_node.args[0]);
        let t_eq = eg.find(l_node.args[1]) == eg.find(r_node.args[1]);
        let e_eq = eg.find(l_node.args[2]) == eg.find(r_node.args[2]);
        if !c_eq && t_eq && e_eq {
            path.push("branch condition".into());
            return descend_minimal_diff(
                eg,
                best,
                l_node.args[0],
                r_node.args[0],
                param_names,
                state_names,
                path,
                depth + 1,
            );
        }
        if c_eq && !t_eq && e_eq {
            let cond_s = pretty_eclass(eg, best, l_node.args[0], param_names, state_names);
            path.push(format!("then-branch of {cond_s}"));
            return descend_minimal_diff(
                eg,
                best,
                l_node.args[1],
                r_node.args[1],
                param_names,
                state_names,
                path,
                depth + 1,
            );
        }
        if c_eq && t_eq && !e_eq {
            let cond_s = pretty_eclass(eg, best, l_node.args[0], param_names, state_names);
            path.push(format!("else-branch of {cond_s}"));
            return descend_minimal_diff(
                eg,
                best,
                l_node.args[2],
                r_node.args[2],
                param_names,
                state_names,
                path,
                depth + 1,
            );
        }
        if !c_eq {
            path.push("branch condition".into());
            return (
                pretty_eclass(eg, best, l_node.args[0], param_names, state_names),
                pretty_eclass(eg, best, r_node.args[0], param_names, state_names),
                path.clone(),
            );
        }
    }

    if l_node.op == r_node.op && l_node.args.len() == r_node.args.len() && !l_node.args.is_empty() {
        let diff_indices: Vec<usize> = l_node
            .args
            .iter()
            .zip(r_node.args.iter())
            .enumerate()
            .filter_map(|(i, (&la, &ra))| (eg.find(la) != eg.find(ra)).then_some(i))
            .collect();
        if diff_indices.len() == 1 {
            let di = diff_indices[0];
            path.push(format!("inside {}", l_node.op));
            return descend_minimal_diff(
                eg,
                best,
                l_node.args[di],
                r_node.args[di],
                param_names,
                state_names,
                path,
                depth + 1,
            );
        }
    }

    (
        pretty_eclass(eg, best, lr, param_names, state_names),
        pretty_eclass(eg, best, rr, param_names, state_names),
        path.clone(),
    )
}

fn extract_minimal_eclass_diffs(
    eg: &EGraph,
    lhs_prog: &LoweredProgram,
    rhs_prog: &LoweredProgram,
    lhs_label: &str,
    rhs_label: &str,
    param_names: &[String],
) -> Vec<EClassDiff> {
    let cost_model = CostModel::default();
    let best = eg.compute_best_nodes(&cost_model);
    let mut diffs = Vec::new();
    let state_names: Vec<String> = lhs_prog
        .loop_info
        .as_ref()
        .map(|l| l.state_vars.iter().map(|(n, _, _)| n.clone()).collect())
        .unwrap_or_default();

    match (&lhs_prog.loop_info, &rhs_prog.loop_info) {
        (Some(ll), Some(rl)) => {
            if eg.find(ll.start_id) != eg.find(rl.start_id) {
                let le = pretty_eclass(eg, &best, ll.start_id, param_names, &state_names);
                let re = pretty_eclass(eg, &best, rl.start_id, param_names, &state_names);
                let summary =
                    format!("loop start bound differs: {lhs_label}='{le}' vs {rhs_label}='{re}'");
                diffs.push(EClassDiff {
                    location: "loop_start".into(),
                    path: Vec::new(),
                    lhs_expr: le,
                    rhs_expr: re,
                    summary,
                });
            }
            if eg.find(ll.end_id) != eg.find(rl.end_id) {
                let le = pretty_eclass(eg, &best, ll.end_id, param_names, &state_names);
                let re = pretty_eclass(eg, &best, rl.end_id, param_names, &state_names);
                let summary =
                    format!("loop end bound differs: {lhs_label}='{le}' vs {rhs_label}='{re}'");
                diffs.push(EClassDiff {
                    location: "loop_end".into(),
                    path: Vec::new(),
                    lhs_expr: le,
                    rhs_expr: re,
                    summary,
                });
            }
            if ll.state_vars.len() != rl.state_vars.len() {
                let l_names: Vec<&str> = ll.state_vars.iter().map(|(n, _, _)| n.as_str()).collect();
                let r_names: Vec<&str> = rl.state_vars.iter().map(|(n, _, _)| n.as_str()).collect();
                let le = format!("{l_names:?}");
                let re = format!("{r_names:?}");
                let summary = format!(
                    "loop state variable count differs: {lhs_label}={le} vs {rhs_label}={re}"
                );
                diffs.push(EClassDiff {
                    location: "loop_state_vars".into(),
                    path: Vec::new(),
                    lhs_expr: le,
                    rhs_expr: re,
                    summary,
                });
            } else {
                for ((lname, l_init, l_next), (rname, r_init, r_next)) in
                    ll.state_vars.iter().zip(rl.state_vars.iter())
                {
                    let var_label = if lname == rname {
                        lname.clone()
                    } else {
                        format!("{lname}/{rname}")
                    };
                    if eg.find(*l_init) != eg.find(*r_init) {
                        let le = pretty_eclass(eg, &best, *l_init, param_names, &state_names);
                        let re = pretty_eclass(eg, &best, *r_init, param_names, &state_names);
                        let summary = format!(
                            "initial value of state var '{var_label}' differs: {lhs_label}='{le}' vs {rhs_label}='{re}'"
                        );
                        diffs.push(EClassDiff {
                            location: format!("loop_init:{var_label}"),
                            path: Vec::new(),
                            lhs_expr: le,
                            rhs_expr: re,
                            summary,
                        });
                    }
                    if eg.find(*l_next) != eg.find(*r_next) {
                        let mut path = Vec::new();
                        let (l_sub, r_sub, pth) = descend_minimal_diff(
                            eg,
                            &best,
                            *l_next,
                            *r_next,
                            param_names,
                            &state_names,
                            &mut path,
                            0,
                        );
                        let loc = if pth.is_empty() {
                            String::new()
                        } else {
                            format!(" [at {}]", pth.join(" -> "))
                        };
                        let summary = format!(
                            "loop update of state var '{var_label}' differs{loc}: {lhs_label}='{l_sub}' vs {rhs_label}='{r_sub}'"
                        );
                        diffs.push(EClassDiff {
                            location: format!("loop_update:{var_label}"),
                            path: pth,
                            lhs_expr: l_sub,
                            rhs_expr: r_sub,
                            summary,
                        });
                    }
                }
            }
        }
        (Some(_), None) => {
            diffs.push(EClassDiff {
                location: "loop_structure".into(),
                path: Vec::new(),
                lhs_expr: "for-loop".into(),
                rhs_expr: "no-loop".into(),
                summary: format!(
                    "loop structure differs: {lhs_label} has a for-loop, {rhs_label} has none"
                ),
            });
        }
        (None, Some(_)) => {
            diffs.push(EClassDiff {
                location: "loop_structure".into(),
                path: Vec::new(),
                lhs_expr: "no-loop".into(),
                rhs_expr: "for-loop".into(),
                summary: format!(
                    "loop structure differs: {rhs_label} has a for-loop, {lhs_label} has none"
                ),
            });
        }
        (None, None) => {}
    }

    if diffs.is_empty() && eg.find(lhs_prog.return_id) != eg.find(rhs_prog.return_id) {
        let mut path = Vec::new();
        let (l_sub, r_sub, pth) = descend_minimal_diff(
            eg,
            &best,
            lhs_prog.return_id,
            rhs_prog.return_id,
            param_names,
            &state_names,
            &mut path,
            0,
        );
        let loc = if pth.is_empty() {
            String::new()
        } else {
            format!(" [at {}]", pth.join(" -> "))
        };
        let summary = format!(
            "final return expression differs{loc}: {lhs_label}='{l_sub}' vs {rhs_label}='{r_sub}'"
        );
        diffs.push(EClassDiff {
            location: "return_expr".into(),
            path: pth,
            lhs_expr: l_sub,
            rhs_expr: r_sub,
            summary,
        });
    }

    if diffs.is_empty() {
        diffs.push(EClassDiff {
            location: "root".into(),
            path: Vec::new(),
            lhs_expr: format!("{}", eg.find(lhs_prog.return_id)),
            rhs_expr: format!("{}", eg.find(rhs_prog.return_id)),
            summary: "root e-classes did not unify within saturation budget".into(),
        });
    }

    diffs
}

// ===========================================================================
// PART 4: First-Class Formal Grader API
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquivalenceVerdict {
    ProvedEquivalent,
    NotEquivalent,
    LoweringError,
}

impl EquivalenceVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProvedEquivalent => "proved_equivalent",
            Self::NotEquivalent => "not_equivalent",
            Self::LoweringError => "lowering_error",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AstEquivalenceGrade {
    pub schema_version: String,
    pub verdict: EquivalenceVerdict,
    pub proved_equivalent: bool,
    pub pre_sat_root_equal: bool,
    pub post_sat_root_equal: bool,
    pub proved_with_syntactic_diff: bool,
    pub lhs_label: String,
    pub rhs_label: String,
    pub stats: SaturationStats,
    pub diffs: Vec<EClassDiff>,
    pub error: Option<String>,
}

impl AstEquivalenceGrade {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        map.insert(
            "verdict".into(),
            JsonValue::String(self.verdict.as_str().into()),
        );
        map.insert(
            "proved_equivalent".into(),
            JsonValue::Bool(self.proved_equivalent),
        );
        map.insert(
            "pre_sat_root_equal".into(),
            JsonValue::Bool(self.pre_sat_root_equal),
        );
        map.insert(
            "post_sat_root_equal".into(),
            JsonValue::Bool(self.post_sat_root_equal),
        );
        map.insert(
            "proved_with_syntactic_diff".into(),
            JsonValue::Bool(self.proved_with_syntactic_diff),
        );
        map.insert(
            "lhs_label".into(),
            JsonValue::String(self.lhs_label.clone()),
        );
        map.insert(
            "rhs_label".into(),
            JsonValue::String(self.rhs_label.clone()),
        );
        map.insert("saturation".into(), self.stats.to_json());
        map.insert(
            "diffs".into(),
            JsonValue::Array(self.diffs.iter().map(EClassDiff::to_json).collect()),
        );
        map.insert(
            "error".into(),
            match &self.error {
                Some(e) => JsonValue::String(e.clone()),
                None => JsonValue::Null,
            },
        );
        JsonValue::Object(map)
    }

    fn lowering_error(lhs_label: &str, rhs_label: &str, err: String) -> Self {
        Self {
            schema_version: EGGLOG_AST_EQUIV_GRADE_SCHEMA.into(),
            verdict: EquivalenceVerdict::LoweringError,
            proved_equivalent: false,
            pre_sat_root_equal: false,
            post_sat_root_equal: false,
            proved_with_syntactic_diff: false,
            lhs_label: lhs_label.into(),
            rhs_label: rhs_label.into(),
            stats: SaturationStats::default(),
            diffs: Vec::new(),
            error: Some(err),
        }
    }
}

/// Formally grade equivalence between two pure expressions over `param_names` using Egglog
/// equality saturation.
pub fn grade_expr_equivalence(
    param_names: &[String],
    lhs: &AstExpr,
    rhs: &AstExpr,
    limits: SaturationLimits,
) -> AstEquivalenceGrade {
    let lhs_prog = AstProgram {
        label: "lhs".into(),
        params: param_names.to_vec(),
        body: vec![AstStmt::Return(lhs.clone())],
    };
    let rhs_prog = AstProgram {
        label: "rhs".into(),
        params: param_names.to_vec(),
        body: vec![AstStmt::Return(rhs.clone())],
    };
    grade_program_equivalence(&lhs_prog, &rhs_prog, limits)
}

/// Formally grade equivalence between two imperative/functional pure-integer AST programs
/// using the default Egglog rewrite ruleset and saturation limits.
pub fn grade_program_equivalence_default(
    lhs: &AstProgram,
    rhs: &AstProgram,
) -> AstEquivalenceGrade {
    grade_program_equivalence(lhs, rhs, SaturationLimits::default())
}

/// Formally grade equivalence between two AST programs under explicit `SaturationLimits`.
///
/// Checks `egraph.find(lhs_root) == egraph.find(rhs_root)` both BEFORE saturation
/// (`pre_sat_root_equal`) and AFTER saturation (`post_sat_root_equal`). When the roots do not
/// unify, extracts minimal e-class diffs pinpointing the exact diverging sub-expressions.
pub fn grade_program_equivalence(
    lhs: &AstProgram,
    rhs: &AstProgram,
    limits: SaturationLimits,
) -> AstEquivalenceGrade {
    if lhs.params.len() != rhs.params.len() {
        return AstEquivalenceGrade::lowering_error(
            &lhs.label,
            &rhs.label,
            format!(
                "parameter count mismatch: {} has {}, {} has {}",
                lhs.label,
                lhs.params.len(),
                rhs.label,
                rhs.params.len()
            ),
        );
    }

    let rules = standard_ast_equivalence_rules();
    let mut facts = BTreeSet::new();
    facts.insert("pure_int_ssa".to_string());

    let lhs_loop = split_single_top_loop(&lhs.body);
    let rhs_loop = split_single_top_loop(&rhs.body);

    match (lhs_loop, rhs_loop) {
        (Some(ls), Some(rs)) => {
            let mut probe_eg = EGraph::new();
            let mut l_pre_env = build_init_env(&mut probe_eg, &lhs.params);
            let mut l_last = None;
            if let Err(e) =
                lower_straight_or_branch_stmts(&mut probe_eg, &mut l_pre_env, ls.0, &mut l_last)
            {
                return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e);
            }
            let mut r_pre_env = build_init_env(&mut probe_eg, &rhs.params);
            let mut r_last = None;
            if let Err(e) =
                lower_straight_or_branch_stmts(&mut probe_eg, &mut r_pre_env, rs.0, &mut r_last)
            {
                return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e);
            }
            // Saturate pre-loop initializers so syntactically distinct but equivalent
            // initializers (e.g. `5 - 5` vs `0`) still align live loop-state permutations.
            let _ = probe_eg.saturate(&rules, &facts, limits, None);

            let l_live = match compute_live_loop_vars(&l_pre_env, ls.1, ls.4, ls.5) {
                Ok(v) => v,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };
            let r_live = match compute_live_loop_vars(&r_pre_env, rs.1, rs.4, rs.5) {
                Ok(v) => v,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };

            let candidate_orders =
                candidate_rhs_orders(&probe_eg, &l_live, &l_pre_env, &r_live, &r_pre_env);

            let mut best_failure: Option<AstEquivalenceGrade> = None;

            for r_order in candidate_orders {
                let mut eg = EGraph::new();
                let l_low = match lower_loop_program(&mut eg, &lhs.params, ls, &l_live) {
                    Ok(p) => p,
                    Err(e) => {
                        return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e);
                    }
                };
                let r_low = match lower_loop_program(&mut eg, &rhs.params, rs, &r_order) {
                    Ok(p) => p,
                    Err(e) => {
                        return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e);
                    }
                };

                let pre_sat = eg.find(l_low.return_id) == eg.find(r_low.return_id);
                let stats = eg.saturate(
                    &rules,
                    &facts,
                    limits,
                    Some((l_low.return_id, r_low.return_id)),
                );
                let post_sat = eg.find(l_low.return_id) == eg.find(r_low.return_id);

                if post_sat {
                    return AstEquivalenceGrade {
                        schema_version: EGGLOG_AST_EQUIV_GRADE_SCHEMA.into(),
                        verdict: EquivalenceVerdict::ProvedEquivalent,
                        proved_equivalent: true,
                        pre_sat_root_equal: pre_sat,
                        post_sat_root_equal: true,
                        proved_with_syntactic_diff: !pre_sat,
                        lhs_label: lhs.label.clone(),
                        rhs_label: rhs.label.clone(),
                        stats,
                        diffs: Vec::new(),
                        error: None,
                    };
                }

                let diffs = extract_minimal_eclass_diffs(
                    &eg,
                    &l_low,
                    &r_low,
                    &lhs.label,
                    &rhs.label,
                    &lhs.params,
                );
                let candidate = AstEquivalenceGrade {
                    schema_version: EGGLOG_AST_EQUIV_GRADE_SCHEMA.into(),
                    verdict: EquivalenceVerdict::NotEquivalent,
                    proved_equivalent: false,
                    pre_sat_root_equal: pre_sat,
                    post_sat_root_equal: false,
                    proved_with_syntactic_diff: false,
                    lhs_label: lhs.label.clone(),
                    rhs_label: rhs.label.clone(),
                    stats,
                    diffs,
                    error: None,
                };
                let replace = match &best_failure {
                    None => true,
                    Some(prev) => candidate.diffs.len() < prev.diffs.len(),
                };
                if replace {
                    best_failure = Some(candidate);
                }
            }

            best_failure.unwrap_or_else(|| {
                AstEquivalenceGrade::lowering_error(
                    &lhs.label,
                    &rhs.label,
                    "no candidate loop-state order evaluated".into(),
                )
            })
        }
        (None, None) => {
            let mut eg = EGraph::new();
            let l_low = match lower_straight_program(&mut eg, &lhs.params, &lhs.body) {
                Ok(p) => p,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };
            let r_low = match lower_straight_program(&mut eg, &rhs.params, &rhs.body) {
                Ok(p) => p,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };
            let pre_sat = eg.find(l_low.return_id) == eg.find(r_low.return_id);
            let stats = eg.saturate(
                &rules,
                &facts,
                limits,
                Some((l_low.return_id, r_low.return_id)),
            );
            let post_sat = eg.find(l_low.return_id) == eg.find(r_low.return_id);
            let diffs = if post_sat {
                Vec::new()
            } else {
                extract_minimal_eclass_diffs(
                    &eg,
                    &l_low,
                    &r_low,
                    &lhs.label,
                    &rhs.label,
                    &lhs.params,
                )
            };
            AstEquivalenceGrade {
                schema_version: EGGLOG_AST_EQUIV_GRADE_SCHEMA.into(),
                verdict: if post_sat {
                    EquivalenceVerdict::ProvedEquivalent
                } else {
                    EquivalenceVerdict::NotEquivalent
                },
                proved_equivalent: post_sat,
                pre_sat_root_equal: pre_sat,
                post_sat_root_equal: post_sat,
                proved_with_syntactic_diff: !pre_sat && post_sat,
                lhs_label: lhs.label.clone(),
                rhs_label: rhs.label.clone(),
                stats,
                diffs,
                error: None,
            }
        }
        (Some(ls), None) => {
            let mut eg = EGraph::new();
            let mut l_pre_env = build_init_env(&mut eg, &lhs.params);
            let mut l_last = None;
            if let Err(e) =
                lower_straight_or_branch_stmts(&mut eg, &mut l_pre_env, ls.0, &mut l_last)
            {
                return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e);
            }
            let l_live = match compute_live_loop_vars(&l_pre_env, ls.1, ls.4, ls.5) {
                Ok(v) => v,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };
            let l_low = match lower_loop_program(&mut eg, &lhs.params, ls, &l_live) {
                Ok(p) => p,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };
            let r_low = match lower_straight_program(&mut eg, &rhs.params, &rhs.body) {
                Ok(p) => p,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };
            let diffs = extract_minimal_eclass_diffs(
                &eg,
                &l_low,
                &r_low,
                &lhs.label,
                &rhs.label,
                &lhs.params,
            );
            AstEquivalenceGrade {
                schema_version: EGGLOG_AST_EQUIV_GRADE_SCHEMA.into(),
                verdict: EquivalenceVerdict::NotEquivalent,
                proved_equivalent: false,
                pre_sat_root_equal: false,
                post_sat_root_equal: false,
                proved_with_syntactic_diff: false,
                lhs_label: lhs.label.clone(),
                rhs_label: rhs.label.clone(),
                stats: SaturationStats {
                    eclasses: eg.class_count(),
                    enodes: eg.node_count(),
                    ..SaturationStats::default()
                },
                diffs,
                error: None,
            }
        }
        (None, Some(rs)) => {
            let mut eg = EGraph::new();
            let l_low = match lower_straight_program(&mut eg, &lhs.params, &lhs.body) {
                Ok(p) => p,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };
            let mut r_pre_env = build_init_env(&mut eg, &rhs.params);
            let mut r_last = None;
            if let Err(e) =
                lower_straight_or_branch_stmts(&mut eg, &mut r_pre_env, rs.0, &mut r_last)
            {
                return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e);
            }
            let r_live = match compute_live_loop_vars(&r_pre_env, rs.1, rs.4, rs.5) {
                Ok(v) => v,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };
            let r_low = match lower_loop_program(&mut eg, &rhs.params, rs, &r_live) {
                Ok(p) => p,
                Err(e) => return AstEquivalenceGrade::lowering_error(&lhs.label, &rhs.label, e),
            };
            let diffs = extract_minimal_eclass_diffs(
                &eg,
                &l_low,
                &r_low,
                &lhs.label,
                &rhs.label,
                &lhs.params,
            );
            AstEquivalenceGrade {
                schema_version: EGGLOG_AST_EQUIV_GRADE_SCHEMA.into(),
                verdict: EquivalenceVerdict::NotEquivalent,
                proved_equivalent: false,
                pre_sat_root_equal: false,
                post_sat_root_equal: false,
                proved_with_syntactic_diff: false,
                lhs_label: lhs.label.clone(),
                rhs_label: rhs.label.clone(),
                stats: SaturationStats {
                    eclasses: eg.class_count(),
                    enodes: eg.node_count(),
                    ..SaturationStats::default()
                },
                diffs,
                error: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expr_commutativity_and_associativity_unify_post_saturation() {
        let params = vec!["a".into(), "b".into(), "c".into()];
        let lhs = AstExpr::add(
            AstExpr::add(AstExpr::var("a"), AstExpr::var("b")),
            AstExpr::var("c"),
        );
        let rhs = AstExpr::add(
            AstExpr::var("c"),
            AstExpr::add(AstExpr::var("b"), AstExpr::var("a")),
        );
        let grade = grade_expr_equivalence(&params, &lhs, &rhs, SaturationLimits::default());
        assert!(grade.proved_equivalent);
        assert!(!grade.pre_sat_root_equal);
        assert!(grade.post_sat_root_equal);
        assert!(grade.proved_with_syntactic_diff);
        assert!(grade.diffs.is_empty());
    }

    #[test]
    fn expr_if_to_min_max_clamp_and_const_fold_unify() {
        let params = vec!["x".into(), "hi".into()];
        // if x < 0 { 0 } else { if x > hi { hi } else { x } }
        let lhs = AstExpr::if_expr(
            AstExpr::lt(AstExpr::var("x"), AstExpr::int(0)),
            AstExpr::int(0),
            AstExpr::if_expr(
                AstExpr::gt(AstExpr::var("x"), AstExpr::var("hi")),
                AstExpr::var("hi"),
                AstExpr::var("x"),
            ),
        );
        // clamp(x, 3 - 3, hi)
        let rhs = AstExpr::clamp(
            AstExpr::var("x"),
            AstExpr::sub(AstExpr::int(3), AstExpr::int(3)),
            AstExpr::var("hi"),
        );
        let grade = grade_expr_equivalence(&params, &lhs, &rhs, SaturationLimits::default());
        assert!(grade.proved_equivalent, "expected proof, got {:?}", grade);
        assert!(!grade.pre_sat_root_equal);
        assert!(grade.post_sat_root_equal);
        assert!(grade.proved_with_syntactic_diff);
    }

    #[test]
    fn expr_comparison_flip_and_negation_pushing_unify() {
        let params = vec!["x".into(), "y".into(), "a".into(), "b".into()];
        // if !(x < y && a != b) { x - y } else { -(y - x) + 1 }
        let lhs = AstExpr::if_expr(
            AstExpr::not(AstExpr::and(
                AstExpr::lt(AstExpr::var("x"), AstExpr::var("y")),
                AstExpr::neq(AstExpr::var("a"), AstExpr::var("b")),
            )),
            AstExpr::sub(AstExpr::var("x"), AstExpr::var("y")),
            AstExpr::add(
                AstExpr::neg(AstExpr::sub(AstExpr::var("y"), AstExpr::var("x"))),
                AstExpr::int(1),
            ),
        );
        // if y <= x || a == b { x - y } else { 1 + (x - y) }
        let rhs = AstExpr::if_expr(
            AstExpr::or(
                AstExpr::le(AstExpr::var("y"), AstExpr::var("x")),
                AstExpr::eq(AstExpr::var("a"), AstExpr::var("b")),
            ),
            AstExpr::sub(AstExpr::var("x"), AstExpr::var("y")),
            AstExpr::add(
                AstExpr::int(1),
                AstExpr::sub(AstExpr::var("x"), AstExpr::var("y")),
            ),
        );
        let grade = grade_expr_equivalence(&params, &lhs, &rhs, SaturationLimits::default());
        assert!(grade.proved_equivalent, "expected proof, got {:?}", grade);
        assert!(!grade.pre_sat_root_equal);
        assert!(grade.post_sat_root_equal);
    }

    #[test]
    fn distinct_expressions_rejected_with_minimal_diff() {
        let params = vec!["a".into(), "b".into()];
        let lhs = AstExpr::add(AstExpr::var("a"), AstExpr::int(1));
        let rhs = AstExpr::add(AstExpr::var("a"), AstExpr::int(2));
        let grade = grade_expr_equivalence(&params, &lhs, &rhs, SaturationLimits::default());
        assert!(!grade.proved_equivalent);
        assert_eq!(grade.verdict, EquivalenceVerdict::NotEquivalent);
        assert_eq!(grade.diffs.len(), 1);
        assert_eq!(grade.diffs[0].lhs_expr, "1");
        assert_eq!(grade.diffs[0].rhs_expr, "2");
        assert!(grade.diffs[0].path.iter().any(|p| p == "inside Add"));
    }
}

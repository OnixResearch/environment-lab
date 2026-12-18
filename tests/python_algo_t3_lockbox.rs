use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use environment_lab::python_algo_t3_lockbox::{
    HIDDEN_TESTS_PER_TASK, PUBLIC_CHECKS_PER_TASK, PYTHON_ALGO_T3_LOCKBOX_ID,
};
use environment_lab::sha256::sha256_hex;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-pyalgo-t3-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_environment-lab")
}

fn extract_between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let i = text
        .find(start)
        .unwrap_or_else(|| panic!("missing start token `{start}` in:\n{text}"))
        + start.len();
    let rest = &text[i..];
    let j = rest
        .find(end)
        .unwrap_or_else(|| panic!("missing end token `{end}` after `{start}` in:\n{text}"));
    &rest[..j]
}

fn num<T: std::str::FromStr>(text: &str, start: &str, end: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    extract_between(text, start, end)
        .trim()
        .parse()
        .unwrap_or_else(|e| panic!("parse `{start}`..`{end}`: {e:?}"))
}

/// Positive control: instantiates `rsi-lab`'s Tier-3 Python reference implementations strictly
/// from the blind public `fn_name` + `prompt` (zero access to `sealed_contracts.json`).
fn solve_from_blind_prompt(fn_name: &str, prompt: &str) -> String {
    match fn_name {
        "solve_bv64_bitpack_merge_lanes" => {
            let rounds: usize = num(prompt, "and run `", "` rounds");
            let feistel_c: u32 = num(prompt, "(((r + 1) * ", ") & 0xFFFFFFFF)");
            let feistel_rot: u32 = num(
                prompt,
                &format!("* {feistel_c}) & 0xFFFFFFFF), "),
                ")`, and set",
            );
            let mul_c: u32 = num(prompt, "gf256_mul(L[i], ", ", poly=0x");
            let poly = u32::from_str_radix(extract_between(prompt, ", poly=0x", ") ^ (("), 16)
                .expect("poly");
            let xor_salt: u32 = num(prompt, ") ^ ((", " + i * ");
            let lane_step: u32 = num(prompt, " + i * ", " + r * 17)");
            let chk_mul: u32 = num(prompt, "state.bit_count() * ", " + r)) & 0xFF");
            let shift_d: u32 = num(prompt, "S[(i + ", ") % 8]");
            let bias: u32 = num(prompt, "& 0xF) * ", ") & 0xFF` for all");
            let fold_rot: u32 = num(prompt, "rotr8(M[(i + 1) % 8], ", ")`, where");
            let rot_r: u32 = num(prompt, "rotl64(packed, ", ") ^ rotl64(key");
            let acc_rot: u32 = num(prompt, "(r * 11 + ", ") % 64)");
            let key_rot: u32 = num(prompt, "evolve `key = (rotl64(key, ", ") ^ acc ^ state)");
            format!(
                r#"def solve_bv64_bitpack_merge_lanes(a: int, b: int) -> int:
    MASK = 0xFFFFFFFFFFFFFFFF
    M32 = 0xFFFFFFFF
    def gf256_mul(x: int, y: int) -> int:
        res = 0
        for _ in range(8):
            if y & 1:
                res ^= x
            hi = x & 0x80
            x = (x << 1) & 0xFF
            if hi:
                x ^= ({poly} & 0xFF)
            y >>= 1
        return res
    def rotl64(x: int, r: int) -> int:
        r &= 63
        return x & MASK if r == 0 else ((x << r) | (x >> (64 - r))) & MASK
    def rotl32(x: int, r: int) -> int:
        r &= 31
        return x & M32 if r == 0 else ((x << r) | (x >> (32 - r))) & M32
    state = (a ^ b) & MASK
    key = b & MASK
    acc = 0
    for r in range({rounds}):
        lo = state & M32
        hi = (state >> 32) & M32
        f_mix = rotl32(hi ^ (((r + 1) * {feistel_c}) & M32), {feistel_rot})
        state = ((hi << 32) | ((lo ^ f_mix) & M32)) & MASK
        lanes = [(state >> (8 * i)) & 0xFF for i in range(8)]
        sub = [gf256_mul(lanes[i], {mul_c}) ^ (({xor_salt} + i * {lane_step} + r * 17) & 0xFF) for i in range(8)]
        chk = (sum(sub) ^ (state.bit_count() * {chk_mul} + r)) & 0xFF
        mixed = [(sub[i] + sub[(i + {shift_d}) % 8] + ((chk >> (i & 3)) & 0xF) * {bias}) & 0xFF for i in range(8)]
        if r & 1:
            mixed = [((m >> 4) | ((m & 0xF) << 4)) for m in reversed(mixed)]
        else:
            mixed = [(mixed[i] ^ (((mixed[(i + 1) % 8] >> {fold_rot}) | (mixed[(i + 1) % 8] << (8 - {fold_rot}))) & 0xFF)) & 0xFF for i in range(8)]
        packed = 0
        for i in range(8):
            packed |= mixed[i] << (8 * i)
        state = rotl64(packed, {rot_r}) ^ rotl64(key, (r * 7) % 64)
        acc = (acc ^ rotl64(state, (r * 11 + {acc_rot}) % 64)) & MASK
        key = (rotl64(key, {key_rot}) ^ acc ^ state) & MASK
    return (state ^ acc ^ key) & MASK
"#
            )
        }
        "solve_parity_shortest_path" => {
            let start_fee: i64 = num(prompt, "with entry fee `", "` and heat");
            let mod_k: usize = num(prompt, "(`r = t % ", "`)");
            let base = extract_between(prompt, "let `base = w * ", "`:");
            let parts: Vec<&str> = base.split(" + ").collect();
            let w_mult: i64 = parts[0].trim().parse().expect("w_mult");
            let edge_bias: i64 = parts[1].trim().parse().expect("edge_bias");
            let rem_pen: i64 = parts[2]
                .trim_start_matches("r * ")
                .parse()
                .expect("rem_pen");
            let heat_pen: i64 = parts[3]
                .trim_start_matches("c * ")
                .parse()
                .expect("heat_pen");
            let hot_thresh: i64 = num(prompt, "If `w >= ", "` (a heavy");
            let cool_disc: i64 = num(prompt, "`max(1, base - ", ")`");
            let rem_a: usize = num(prompt, "congruent to `", "` OR `");
            let rem_b: usize = num(prompt, "` OR `", " (mod ");
            let end_heat_pen: i64 = num(prompt, "surcharge of `c * ", "`. Return");
            format!(
                r#"import heapq

def solve_parity_shortest_path(n: int, edges: list[tuple[int, int, int]]) -> int:
    if n <= 0:
        return -1
    adj = [[] for _ in range(n)]
    for u, v, w in edges:
        adj[u].append((v, w))
    INF = 10**18
    dist = [[[INF, INF, INF] for _ in range({mod_k})] for _ in range(n)]
    dist[0][0][0] = {start_fee}
    pq = [({start_fee}, 0, 0, 0)]
    while pq:
        d, u, r, c = heapq.heappop(pq)
        if d > dist[u][r][c]:
            continue
        nr = (r + 1) % {mod_k}
        step_pen = r * {rem_pen} + c * {heat_pen}
        for v, w in adj[u]:
            if w >= {hot_thresh}:
                if c == 2:
                    continue
                nc = c + 1
                cost = w * {w_mult} + {edge_bias} + step_pen
            else:
                nc = max(0, c - 1)
                base = w * {w_mult} + {edge_bias} + step_pen
                cost = max(1, base - {cool_disc}) if c > 0 else base
            nd = d + cost
            if nd < dist[v][nr][nc]:
                dist[v][nr][nc] = nd
                heapq.heappush(pq, (nd, v, nr, nc))
    ans = INF
    for rem in ({rem_a}, {rem_b}):
        for c in (0, 1):
            if dist[n - 1][rem][c] < INF:
                cand = dist[n - 1][rem][c] + c * {end_heat_pen}
                if cand < ans:
                    ans = cand
    return -1 if ans >= INF else ans
"#
            )
        }
        "solve_sliding_subarray_mod" => {
            let min_len: usize = num(prompt, "1. `", " <= len(S) <= ");
            let max_len: usize = num(prompt, " <= len(S) <= ", "`.");
            let ban_mod: i64 = num(prompt, "`x % ", " == ");
            let ban_rem: i64 = num(prompt, &format!("`x % {ban_mod} == "), "` (Python");
            let elem_bias: i64 = num(prompt, "`sum(x + ", " for x in S)");
            let mod_m: i64 = num(prompt, "for x in S) % ", " == ");
            let target: i64 = num(prompt, &format!("for x in S) % {mod_m} == "), "` (Python");
            let req_odd_par: u8 = num(prompt, "parity `count % 2 == ", "`.");
            let req_pos_par: u8 = num(prompt, "parity `pos_count % 2 == ", "`.");
            let ws: Vec<i64> = extract_between(prompt, "weights `W = (", ")` by")
                .split(", ")
                .map(|s| s.parse().expect("w"))
                .collect();
            let (w0, w1, w2) = (ws[0], ws[1], ws[2]);
            let len_w: i64 = num(prompt, "`len(S) * ", " + sum(S[j]");
            format!(
                r#"from collections import deque

def solve_sliding_subarray_mod(nums: list[int]) -> int:
    n = len(nums)
    if n < {min_len}:
        return -1
    W = ({w0}, {w1}, {w2})
    pref_m = [0] * (n + 1)
    pref_o = [0] * (n + 1)
    pref_pos = [0] * (n + 1)
    pref_w = [[0] * (n + 1) for _ in range(3)]
    for i, x in enumerate(nums):
        pref_m[i + 1] = (pref_m[i] + x + {elem_bias}) % {mod_m}
        pref_o[i + 1] = pref_o[i] ^ (x & 1)
        pref_pos[i + 1] = pref_pos[i] ^ (1 if x > 0 else 0)
        for p in range(3):
            pref_w[p][i + 1] = pref_w[p][i] + x * W[(i - p) % 3]
    buckets = {{}}
    NEG = -10**18
    best = NEG
    seg_start = 0
    for r in range(1, n + 1):
        if nums[r - 1] % {ban_mod} == {ban_rem}:
            buckets.clear()
            seg_start = r
            continue
        if r - seg_start < {min_len}:
            continue
        l_add = r - {min_len}
        p_l = l_add % 3
        k_add = (pref_m[l_add], pref_o[l_add], pref_pos[l_add], p_l)
        val_l = -l_add * {len_w} - pref_w[p_l][l_add]
        dq_add = buckets.get(k_add)
        if dq_add is None:
            dq_add = deque()
            buckets[k_add] = dq_add
        while dq_add and dq_add[-1][1] <= val_l:
            dq_add.pop()
        dq_add.append((l_add, val_l))
        need_m = (pref_m[r] - {target}) % {mod_m}
        need_o = pref_o[r] ^ {req_odd_par}
        need_pos = pref_pos[r] ^ {req_pos_par}
        min_l = max(seg_start, r - {max_len})
        for p_need in range(3):
            dq = buckets.get((need_m, need_o, need_pos, p_need))
            if not dq:
                continue
            while dq and dq[0][0] < min_l:
                dq.popleft()
            if dq:
                cand = r * {len_w} + pref_w[p_need][r] + dq[0][1]
                if cand > best:
                    best = cand
    return -1 if best <= NEG // 2 else best
"#
            )
        }
        "solve_dp_forbid_run" => {
            let max_run: usize = num(prompt, "more than `", "` consecutive");
            let pick_bias: i64 = num(prompt, "adds `nums[i] + ", " + (");
            let bs: Vec<i64> =
                extract_between(prompt, &format!("nums[i] + {pick_bias} + ("), ")[i % 3]")
                    .split(", ")
                    .map(|s| s.parse().expect("b"))
                    .collect();
            let (b0, b1, b2) = (bs[0], bs[1], bs[2]);
            let run_bonus: i64 = num(prompt, "+ (r - 1) * ", " + (r - 1) ** 2");
            let quad_b: i64 = num(prompt, "(r - 1) ** 2 * ", "`. Each");
            let skip_pen: i64 = num(prompt, "penalty of `-", "`. At the end");
            let end_b: i64 = num(prompt, "terminal bonus `r * ", "`. Return");
            format!(
                r#"def solve_dp_forbid_run(nums: list[int]) -> int:
    if not nums:
        return 0
    NEG = -10**18
    dp = [NEG] * ({max_run} + 1)
    dp[0] = 0
    B = ({b0}, {b1}, {b2})
    for i, x in enumerate(nums):
        ndp = [NEG] * ({max_run} + 1)
        ndp[0] = max(dp) - {skip_pen}
        pos_b = B[i % 3]
        for r in range(1, {max_run} + 1):
            if dp[r - 1] > NEG // 2:
                ndp[r] = dp[r - 1] + x + {pick_bias} + pos_b + (r - 1) * {run_bonus} + (r - 1) * (r - 1) * {quad_b}
        dp = ndp
    return max(dp[r] + r * {end_b} for r in range({max_run} + 1) if dp[r] > NEG // 2)
"#
            )
        }
        other => panic!("unexpected fn_name `{other}`"),
    }
}

/// `rsi-lab`'s Tier-3 stub bodies (`0%` stub kill required).
fn rsi_lab_stub(fn_name: &str) -> String {
    match fn_name {
        "solve_bv64_bitpack_merge_lanes" => format!("def {fn_name}(a, b):\n    return 0\n"),
        "solve_parity_shortest_path" => format!("def {fn_name}(n, edges):\n    return -1\n"),
        "solve_sliding_subarray_mod" => format!("def {fn_name}(nums):\n    return -1\n"),
        "solve_dp_forbid_run" => format!("def {fn_name}(nums):\n    return 0\n"),
        other => panic!("unexpected fn_name `{other}`"),
    }
}

/// Naive `O(n * max_len)` sliding-window brute force (must NOT pass: the six `n = 5000` stress
/// tests with a `400..=1200` window exceed the 2 s per-task sandbox budget).
fn sliding_bruteforce_from_prompt(prompt: &str) -> String {
    let min_len: usize = num(prompt, "1. `", " <= len(S) <= ");
    let max_len: usize = num(prompt, " <= len(S) <= ", "`.");
    let ban_mod: i64 = num(prompt, "`x % ", " == ");
    let ban_rem: i64 = num(prompt, &format!("`x % {ban_mod} == "), "` (Python");
    let elem_bias: i64 = num(prompt, "`sum(x + ", " for x in S)");
    let mod_m: i64 = num(prompt, "for x in S) % ", " == ");
    let target: i64 = num(prompt, &format!("for x in S) % {mod_m} == "), "` (Python");
    let req_odd_par: u8 = num(prompt, "parity `count % 2 == ", "`.");
    let req_pos_par: u8 = num(prompt, "parity `pos_count % 2 == ", "`.");
    let ws = extract_between(prompt, "weights `W = (", ")` by");
    let len_w: i64 = num(prompt, "`len(S) * ", " + sum(S[j]");
    format!(
        r#"def solve_sliding_subarray_mod(nums: list[int]) -> int:
    W = ({ws})
    best = None
    n = len(nums)
    for l in range(n):
        for r in range(l + {min_len} - 1, min(n, l + {max_len})):
            sub = nums[l:r + 1]
            if any(y % {ban_mod} == {ban_rem} for y in sub):
                continue
            s = sum(y + {elem_bias} for y in sub)
            if s % {mod_m} != {target}:
                continue
            odd = sum(1 for y in sub if y & 1)
            if odd % 2 != {req_odd_par}:
                continue
            pos = sum(1 for y in sub if y > 0)
            if pos % 2 != {req_pos_par}:
                continue
            sc = len(sub) * {len_w} + sum(y * W[j % 3] for j, y in enumerate(sub))
            if best is None or sc > best:
                best = sc
    return -1 if best is None else best
"#
    )
}

struct Sealed {
    _tmp: TempDir,
    pop_dir: PathBuf,
    sealed_dir: PathBuf,
    tasks: Vec<(String, String, String)>,
    root: PathBuf,
}

fn run_ok(cmd: &mut Command, what: &str) -> std::process::Output {
    let out = cmd.output().unwrap_or_else(|e| panic!("run {what}: {e}"));
    assert!(
        out.status.success(),
        "{what} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn seal_and_export(tag: &str, lockbox_id: &str, cohorts: Option<&str>) -> Sealed {
    let tmp = TempDir::new(tag);
    let root = tmp.0.clone();
    let pop_dir = root.join("population");
    let sealed_dir = root.join("sealed");
    let export_dir = root.join("export");
    let mut seal = Command::new(bin());
    seal.args(["seal-python-algo-t3-lockbox", "--lockbox-id", lockbox_id]);
    if let Some(c) = cohorts {
        seal.args(["--cohorts", c]);
    }
    seal.arg("--population-dir")
        .arg(&pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed_dir);
    run_ok(&mut seal, "seal");

    run_ok(
        Command::new(bin())
            .args(["export-python-algo-t3-tasks", "--population-dir"])
            .arg(&pop_dir)
            .arg("--out")
            .arg(&export_dir),
        "export",
    );
    assert!(export_dir.join("COMPLETE").is_file());

    let pub_bytes = fs::read(export_dir.join("public_tasks.json")).expect("read public");
    let pub_json = parse_bounded_bytes(&pub_bytes, ParseLimits::default()).expect("parse public");
    let tasks_json = pub_json.as_object().expect("obj")["tasks"]
        .as_array()
        .expect("tasks")
        .to_vec();
    let mut tasks = Vec::with_capacity(tasks_json.len());
    for t in &tasks_json {
        let obj = t.as_object().expect("task");
        assert_eq!(
            obj.get("expected"),
            Some(&JsonValue::Object(BTreeMap::new()))
        );
        assert_eq!(obj.get("hidden_tests"), Some(&JsonValue::Array(Vec::new())));
        assert_eq!(
            obj["public_checks"]
                .as_array()
                .expect("public_checks")
                .len(),
            PUBLIC_CHECKS_PER_TASK
        );
        assert!(!obj.contains_key("family"));
        tasks.push((
            obj["task_id"].as_str().expect("task_id").to_string(),
            obj["fn_name"].as_str().expect("fn_name").to_string(),
            obj["prompt"].as_str().expect("prompt").to_string(),
        ));
    }
    assert!(!String::from_utf8_lossy(&pub_bytes).contains("envlab_t3_"));
    Sealed {
        _tmp: tmp,
        pop_dir,
        sealed_dir,
        tasks,
        root,
    }
}

fn make_arm(
    sealed: &Sealed,
    arm_id: &str,
    code_for: &dyn Fn(usize, &str, &str) -> String,
) -> JsonValue {
    let responses = sealed
        .tasks
        .iter()
        .enumerate()
        .map(|(idx, (tid, fn_name, prompt))| {
            let mut r = BTreeMap::new();
            r.insert("task_id".into(), JsonValue::String(tid.clone()));
            r.insert(
                "code".into(),
                JsonValue::String(code_for(idx, fn_name, prompt)),
            );
            r.insert("claimed_pass".into(), JsonValue::Bool(false));
            JsonValue::Object(r)
        })
        .collect();
    let mut a = BTreeMap::new();
    a.insert("arm_id".into(), JsonValue::String(arm_id.into()));
    a.insert(
        "model_sha256".into(),
        JsonValue::String(format!("sha256:test-{arm_id}")),
    );
    a.insert("responses".into(), JsonValue::Array(responses));
    JsonValue::Object(a)
}

fn grade(
    sealed: &Sealed,
    lockbox_id: &str,
    arms: Vec<JsonValue>,
    out_name: &str,
) -> std::process::Output {
    let sub_path = sealed.root.join(format!("{out_name}.submission.json"));
    let mut root = BTreeMap::new();
    root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    root.insert("arms".into(), JsonValue::Array(arms));
    fs::write(&sub_path, to_pretty_string(&JsonValue::Object(root))).expect("write submission");
    Command::new(bin())
        .args(["grade-python-algo-t3-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(sealed.pop_dir.join("lockbox_ledger.json"))
        .arg("--population-dir")
        .arg(&sealed.pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed.sealed_dir)
        .arg("--timestamp")
        .arg("2026-12-10T03:00:00Z")
        .arg("--out")
        .arg(sealed.root.join(out_name))
        .output()
        .expect("run grade")
}

fn read_verdict(dir: &Path) -> BTreeMap<String, JsonValue> {
    let bytes = fs::read(dir.join("aggregate_verdict.json")).expect("read verdict");
    parse_bounded_bytes(&bytes, ParseLimits::default())
        .expect("parse verdict")
        .as_object()
        .expect("verdict obj")
        .clone()
}

fn arms_by_id(v: &BTreeMap<String, JsonValue>) -> BTreeMap<String, BTreeMap<String, JsonValue>> {
    v["arms"]
        .as_array()
        .expect("arms")
        .iter()
        .map(|a| {
            let o = a.as_object().expect("arm").clone();
            (o["arm_id"].as_str().expect("arm_id").to_string(), o)
        })
        .collect()
}

#[test]
fn end_to_end_positive_control_stub_kill_six_arms_and_replay_refusal() {
    let sealed = seal_and_export("e2e", PYTHON_ALGO_T3_LOCKBOX_ID, None);
    let total = sealed.tasks.len();
    assert_eq!(total, 32);
    let mut fn_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, f, _) in &sealed.tasks {
        *fn_counts.entry(f.as_str()).or_insert(0) += 1;
    }
    assert_eq!(fn_counts.len(), 4);
    assert!(fn_counts.values().all(|&c| c == 8));

    let positive = |_: usize, f: &str, p: &str| solve_from_blind_prompt(f, p);
    let stub = |_: usize, f: &str, _: &str| rsi_lab_stub(f);
    let half = |i: usize, f: &str, p: &str| {
        if i < 16 {
            solve_from_blind_prompt(f, p)
        } else {
            rsi_lab_stub(f)
        }
    };
    let arms = vec![
        make_arm(&sealed, "G0_raw", &stub),
        make_arm(&sealed, "G1", &half),
        make_arm(&sealed, "G2", &positive),
        make_arm(&sealed, "frozen_G0", &stub),
        make_arm(&sealed, "placebo_wrong_route", &stub),
        make_arm(&sealed, "placebo_shuffled", &stub),
    ];
    let out = grade(&sealed, PYTHON_ALGO_T3_LOCKBOX_ID, arms.clone(), "grade_1");
    assert!(
        out.status.success(),
        "grade failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let grade_dir = sealed.root.join("grade_1");
    assert!(grade_dir.join("COMPLETE").is_file());
    let v = read_verdict(&grade_dir);
    assert_eq!(v.get("aggregate_only"), Some(&JsonValue::Bool(true)));
    assert_eq!(v.get("planned_episodes"), Some(&JsonValue::Uint(32)));
    assert_eq!(v.get("total_hidden_tests"), Some(&JsonValue::Uint(512)));
    let by_id = arms_by_id(&v);

    // Positive control: rsi-lab reference implementation passes 100% (32/32, 512/512).
    assert_eq!(by_id["G2"]["passed_episodes"], JsonValue::Uint(32));
    assert_eq!(
        by_id["G2"]["hidden_tests_passed_total"],
        JsonValue::Uint(512)
    );
    assert_eq!(by_id["G1"]["passed_episodes"], JsonValue::Uint(16));
    // rsi-lab stubs fail 100%.
    for zero_arm in [
        "G0_raw",
        "frozen_G0",
        "placebo_wrong_route",
        "placebo_shuffled",
    ] {
        assert_eq!(
            by_id[zero_arm]["passed_episodes"],
            JsonValue::Uint(0),
            "{zero_arm}"
        );
    }

    let pairs = v["all_paired_comparisons"].as_array().expect("pairs");
    assert_eq!(pairs.len(), 30);
    let g2_vs_g0 = pairs
        .iter()
        .filter_map(JsonValue::as_object)
        .find(|o| o.get("comparison").and_then(JsonValue::as_str) == Some("G2_vs_G0_raw"))
        .expect("G2_vs_G0_raw");
    assert_eq!(g2_vs_g0["candidate_only_win"], JsonValue::Uint(32));
    assert_eq!(g2_vs_g0["baseline_only_win"], JsonValue::Uint(0));
    assert!(g2_vs_g0["p_one_sided"].as_f64().expect("p") < 1e-9);

    let mut pre = v.clone();
    let digest = match pre.remove("verdict_digest_sha256") {
        Some(JsonValue::String(s)) => s,
        other => panic!("missing digest: {other:?}"),
    };
    assert_eq!(
        digest,
        sha256_hex(to_pretty_string(&JsonValue::Object(pre)).as_bytes())
    );

    let verdict_text =
        fs::read_to_string(grade_dir.join("aggregate_verdict.json")).expect("verdict text");
    for (tid, _, _) in &sealed.tasks {
        assert!(!verdict_text.contains(tid.as_str()), "leaked {tid}");
    }
    assert!(!verdict_text.contains("envlab_t3_"));

    // 2nd replay is refused with E_LOCKBOX_REPLAY_REFUSED and writes nothing.
    let out2 = grade(&sealed, PYTHON_ALGO_T3_LOCKBOX_ID, arms, "grade_2");
    assert!(!out2.status.success());
    let stderr = String::from_utf8_lossy(&out2.stderr);
    assert!(stderr.contains("E_LOCKBOX_REPLAY_REFUSED"), "{stderr}");
    assert!(!sealed.root.join("grade_2").exists());
}

#[test]
fn sixteen_cohorts_seal_64_tasks_1024_tests_and_brute_force_sliding_times_out() {
    let lockbox_id = "envlab-python-algo-t3-cohorts16-test-v1";
    let sealed = seal_and_export("c16", lockbox_id, Some("16"));
    assert_eq!(sealed.tasks.len(), 64);
    let manifest_bytes = fs::read(sealed.pop_dir.join("manifest.json")).expect("manifest");
    let manifest = parse_bounded_bytes(&manifest_bytes, ParseLimits::default()).expect("parse");
    let m = manifest.as_object().expect("manifest obj");
    assert_eq!(m["cohort_count"], JsonValue::Uint(16));
    assert_eq!(m["total_episodes"], JsonValue::Uint(64));
    assert_eq!(m["total_hidden_tests"], JsonValue::Uint(1024));
    assert_eq!(
        m["hidden_tests_per_task"],
        JsonValue::Uint(HIDDEN_TESTS_PER_TASK as u64)
    );

    let positive = |_: usize, f: &str, p: &str| solve_from_blind_prompt(f, p);
    let stub = |_: usize, f: &str, _: &str| rsi_lab_stub(f);
    let brute = |_: usize, f: &str, p: &str| {
        if f == "solve_sliding_subarray_mod" {
            sliding_bruteforce_from_prompt(p)
        } else {
            solve_from_blind_prompt(f, p)
        }
    };
    let arms = vec![
        make_arm(&sealed, "stub", &stub),
        make_arm(&sealed, "positive", &positive),
        make_arm(&sealed, "brute_sliding", &brute),
    ];
    let out = grade(&sealed, lockbox_id, arms, "grade");
    assert!(
        out.status.success(),
        "grade failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = read_verdict(&sealed.root.join("grade"));
    assert_eq!(v["planned_episodes"], JsonValue::Uint(64));
    assert_eq!(v["total_hidden_tests"], JsonValue::Uint(1024));
    let by_id = arms_by_id(&v);
    assert_eq!(by_id["positive"]["passed_episodes"], JsonValue::Uint(64));
    assert_eq!(
        by_id["positive"]["hidden_tests_passed_total"],
        JsonValue::Uint(1024)
    );
    assert_eq!(by_id["stub"]["passed_episodes"], JsonValue::Uint(0));
    // Naive brute-force sliding solutions time out on the n = 5000 stress tests (16 sliding tasks).
    assert_eq!(
        by_id["brute_sliding"]["passed_episodes"],
        JsonValue::Uint(48)
    );
    let errs = by_id["brute_sliding"]["error_code_counts"]
        .as_object()
        .expect("errs");
    assert_eq!(errs["E_PY_TIMEOUT"], JsonValue::Uint(16));
    assert_eq!(
        v["all_paired_comparisons"].as_array().expect("pairs").len(),
        6
    );
}

#[test]
fn cli_rejects_out_of_range_and_malformed_cohorts() {
    let tmp = TempDir::new("badcohorts");
    for bad in ["3", "33", "0", "eight"] {
        let out = Command::new(bin())
            .args([
                "seal-python-algo-t3-lockbox",
                "--cohorts",
                bad,
                "--population-dir",
            ])
            .arg(tmp.0.join(format!("p{bad}")))
            .arg("--sealed-dir")
            .arg(tmp.0.join(format!("s{bad}")))
            .output()
            .expect("run seal");
        assert!(!out.status.success(), "--cohorts {bad} must be refused");
        assert!(!tmp.0.join(format!("p{bad}")).exists());
    }
    let out = Command::new(bin())
        .args(["seal-python-algo-t3-lockbox", "--cohorts"])
        .output()
        .expect("run seal");
    assert!(
        !out.status.success(),
        "missing --cohorts value must be refused"
    );
    let help = Command::new(bin()).arg("--help").output().expect("help");
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("seal-python-algo-t3-lockbox"));
    assert!(help_text.contains("--cohorts"));
}

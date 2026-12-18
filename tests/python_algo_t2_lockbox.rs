use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use environment_lab::python_algo_t2_lockbox::{
    HIDDEN_TESTS_PER_TASK, PUBLIC_CHECKS_PER_TASK, PYTHON_ALGO_T2_LOCKBOX_ID, TOTAL_EPISODES,
    TOTAL_HIDDEN_TESTS,
};
use environment_lab::sha256::sha256_hex;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-pyalgo-t2-{tag}-{}-{}",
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

/// Synthesizes the exact Python 3 reference implementation strictly from the blind public
/// `fn_name` + `prompt` text (zero access to `sealed_contracts.json`).
fn solve_from_blind_prompt(fn_name: &str, prompt: &str) -> String {
    match fn_name {
        "solve_bv64_bitpack_merge_lanes" => {
            let rounds: usize = extract_between(prompt, "and run `", "` rounds")
                .parse()
                .expect("rounds");
            let mul_c: u8 = extract_between(prompt, "gf256_mul(L[i], ", ", poly=0x")
                .parse()
                .expect("mul_c");
            let poly_hex = extract_between(prompt, ", poly=0x", ") ^ ((");
            let poly = u16::from_str_radix(poly_hex, 16).expect("poly");
            let xor_salt: u8 = extract_between(prompt, ") ^ ((", " + i * ")
                .parse()
                .expect("xor_salt");
            let lane_step: u8 = extract_between(prompt, " + i * ", " + r * 17)")
                .parse()
                .expect("lane_step");
            let shift_d: usize = extract_between(prompt, "S[(i + ", ") % 8]")
                .parse()
                .expect("shift_d");
            let bias: u8 = extract_between(prompt, "+ carry * ", ") & 0xFF")
                .parse()
                .expect("bias");
            let rot_r: u32 = extract_between(prompt, "rotl64(packed, ", ") ^ rotl64(b")
                .parse()
                .expect("rot_r");
            let acc_rot: u32 = extract_between(prompt, "(r * 11 + ", ") % 64)")
                .parse()
                .expect("acc_rot");
            format!(
                r#"def solve_bv64_bitpack_merge_lanes(a: int, b: int) -> int:
    MASK = 0xFFFFFFFFFFFFFFFF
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
    state = (a ^ b) & MASK
    b_mask = b & MASK
    acc = 0
    for r in range({rounds}):
        lanes = [(state >> (8 * i)) & 0xFF for i in range(8)]
        sub = [gf256_mul(lanes[i], {mul_c}) ^ (({xor_salt} + i * {lane_step} + r * 17) & 0xFF) for i in range(8)]
        carry = (state.bit_count() + r) & 1
        mixed = [(sub[i] + sub[(i + {shift_d}) % 8] + carry * {bias}) & 0xFF for i in range(8)]
        if r & 1:
            mixed = [((m >> 4) | ((m & 0xF) << 4)) for m in reversed(mixed)]
        packed = 0
        for i in range(8):
            packed |= mixed[i] << (8 * i)
        state = rotl64(packed, {rot_r}) ^ rotl64(b_mask, (r * 7) % 64)
        acc = (acc ^ rotl64(state, (r * 11 + {acc_rot}) % 64)) & MASK
    return (state ^ acc) & MASK
"#
            )
        }
        "solve_parity_shortest_path" => {
            let start_fee: i64 = extract_between(prompt, "entry fee of `", "`. When")
                .parse()
                .expect("start_fee");
            let mod_k: usize = extract_between(prompt, "(`r = t % ", "`)")
                .parse()
                .expect("mod_k");
            let w_mult: i64 = extract_between(prompt, "costs `w * ", " + ")
                .parse()
                .expect("w_mult");
            let after_mult = extract_between(prompt, "costs `w * ", " + r * ");
            let edge_bias: i64 = after_mult
                .split(" + ")
                .nth(1)
                .expect("edge_bias")
                .parse()
                .expect("edge_bias int");
            let rem_pen: i64 = extract_between(prompt, " + r * ", "`. Find")
                .parse()
                .expect("rem_pen");
            let rem_a: usize = extract_between(prompt, "congruent to either `", "` OR `")
                .parse()
                .expect("rem_a");
            let rem_b: usize = extract_between(prompt, "` OR `", " (mod ")
                .parse()
                .expect("rem_b");
            format!(
                r#"import heapq
from typing import List, Tuple

def solve_parity_shortest_path(n: int, edges: List[Tuple[int, int, int]]) -> int:
    if n <= 0:
        return -1
    adj = [[] for _ in range(n)]
    for u, v, w in edges:
        adj[u].append((v, w * {w_mult} + {edge_bias}))
    INF = 10**18
    dist = [[INF] * {mod_k} for _ in range(n)]
    dist[0][0] = {start_fee}
    pq = [({start_fee}, 0, 0)]
    while pq:
        d, u, r = heapq.heappop(pq)
        if d > dist[u][r]:
            continue
        nr = (r + 1) % {mod_k}
        step_pen = r * {rem_pen}
        for v, w in adj[u]:
            nd = d + w + step_pen
            if nd < dist[v][nr]:
                dist[v][nr] = nd
                heapq.heappush(pq, (nd, v, nr))
    ans = min(dist[n - 1][{rem_a}], dist[n - 1][{rem_b}])
    return -1 if ans >= INF else ans
"#
            )
        }
        "solve_sliding_subarray_mod" => {
            let min_len: usize = extract_between(prompt, "1. `", " <= len(S) <= ")
                .parse()
                .expect("min_len");
            let max_len: usize = extract_between(prompt, " <= len(S) <= ", "`.")
                .parse()
                .expect("max_len");
            let ban_mod: i64 = extract_between(prompt, "`x % ", " == ")
                .parse()
                .expect("ban_mod");
            let ban_rem: i64 = extract_between(prompt, &format!("`x % {ban_mod} == "), "` (Python")
                .parse()
                .expect("ban_rem");
            let elem_bias: i64 = extract_between(prompt, "`sum(x + ", " for x in S)")
                .parse()
                .expect("elem_bias");
            let mod_m: i64 = extract_between(prompt, "for x in S) % ", " == ")
                .parse()
                .expect("mod_m");
            let target: i64 =
                extract_between(prompt, &format!("for x in S) % {mod_m} == "), "` (Python")
                    .parse()
                    .expect("target");
            let req_odd_par: u8 = extract_between(prompt, "parity `count % 2 == ", "`.")
                .parse()
                .expect("req_odd_par");
            let w_tuple = extract_between(prompt, "weights `W = (", ")`:");
            let ws: Vec<i64> = w_tuple.split(", ").map(|s| s.parse().expect("w")).collect();
            let (w0, w1, w2) = (ws[0], ws[1], ws[2]);
            let len_w: i64 = extract_between(prompt, "value of `len(S) * ", " + cyc_sum(S)`")
                .parse()
                .expect("len_w");
            format!(
                r#"from collections import deque

def solve_sliding_subarray_mod(nums: list[int]) -> int:
    n = len(nums)
    if n < {min_len}:
        return -1
    W = ({w0}, {w1}, {w2})
    pref_m = [0] * (n + 1)
    pref_o = [0] * (n + 1)
    pref_w = [[0] * (n + 1) for _ in range(3)]
    for i, x in enumerate(nums):
        pref_m[i + 1] = (pref_m[i] + x + {elem_bias}) % {mod_m}
        pref_o[i + 1] = pref_o[i] ^ (x & 1)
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
        k_add = (pref_m[l_add], pref_o[l_add], p_l)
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
        min_l = max(seg_start, r - {max_len})
        for p_need in range(3):
            dq = buckets.get((need_m, need_o, p_need))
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
            let max_run: usize = extract_between(prompt, "more than `", "` consecutive")
                .parse()
                .expect("max_run");
            let pick_bias: i64 = extract_between(prompt, "adds `nums[i] + ", " + (")
                .parse()
                .expect("pick_bias");
            let even_b: i64 = extract_between(prompt, " + (", " if i % 2 == 0 else ")
                .parse()
                .expect("even_b");
            let odd_b: i64 = extract_between(prompt, " if i % 2 == 0 else ", ") + (r - 1)")
                .parse()
                .expect("odd_b");
            let run_bonus: i64 = extract_between(prompt, "+ (r - 1) * ", "`. Each")
                .parse()
                .expect("run_bonus");
            let skip_pen: i64 = extract_between(prompt, "penalty of `-", "`. At the end")
                .parse()
                .expect("skip_pen");
            let end_b: i64 = extract_between(prompt, "terminal bonus `r * ", "`. Return")
                .parse()
                .expect("end_b");
            format!(
                r#"def solve_dp_forbid_run(nums: list[int]) -> int:
    if not nums:
        return 0
    NEG = -10**18
    dp = [NEG] * ({max_run} + 1)
    dp[0] = 0
    for i, x in enumerate(nums):
        ndp = [NEG] * ({max_run} + 1)
        ndp[0] = max(dp) - {skip_pen}
        pos_b = {even_b} if (i & 1) == 0 else {odd_b}
        for r in range(1, {max_run} + 1):
            if dp[r - 1] > NEG // 2:
                ndp[r] = dp[r - 1] + x + {pick_bias} + pos_b + (r - 1) * {run_bonus}
        dp = ndp
    return max(dp[r] + r * {end_b} for r in range({max_run} + 1) if dp[r] > NEG // 2)
"#
            )
        }
        other => panic!("unexpected fn_name `{other}`"),
    }
}

fn stub_for_fn(fn_name: &str) -> String {
    match fn_name {
        "solve_bv64_bitpack_merge_lanes" => {
            "def solve_bv64_bitpack_merge_lanes(a: int, b: int) -> int:\n    return 0\n".into()
        }
        "solve_parity_shortest_path" => {
            "def solve_parity_shortest_path(n: int, edges) -> int:\n    return -999999999\n".into()
        }
        "solve_sliding_subarray_mod" => {
            "def solve_sliding_subarray_mod(nums: list[int]) -> int:\n    return -999999999\n"
                .into()
        }
        "solve_dp_forbid_run" => {
            "def solve_dp_forbid_run(nums: list[int]) -> int:\n    return -999999999\n".into()
        }
        other => panic!("unexpected fn_name `{other}`"),
    }
}

#[test]
fn end_to_end_cli_seal_export_grade_six_arms_and_replay_refusal() {
    let tmp = TempDir::new("e2e");
    let pop_dir = tmp.0.join("population");
    let sealed_dir = tmp.0.join("sealed");
    let export_dir = tmp.0.join("export");
    let grade1_dir = tmp.0.join("grade_1");
    let grade2_dir = tmp.0.join("grade_2");
    let sub_path = tmp.0.join("submission.json");

    // 1. Seal
    let seal_out = Command::new(bin())
        .args([
            "seal-python-algo-t2-lockbox",
            "--lockbox-id",
            PYTHON_ALGO_T2_LOCKBOX_ID,
            "--population-dir",
        ])
        .arg(&pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed_dir)
        .output()
        .expect("run seal");
    assert!(
        seal_out.status.success(),
        "seal failed: {}",
        String::from_utf8_lossy(&seal_out.stderr)
    );

    // 2. Export
    let export_out = Command::new(bin())
        .args(["export-python-algo-t2-tasks", "--population-dir"])
        .arg(&pop_dir)
        .arg("--out")
        .arg(&export_dir)
        .output()
        .expect("run export");
    assert!(
        export_out.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&export_out.stderr)
    );
    assert!(export_dir.join("COMPLETE").is_file());

    // 3. Verify exported public_tasks.json invariants
    let pub_bytes = fs::read(export_dir.join("public_tasks.json")).expect("read public_tasks.json");
    let pub_json = parse_bounded_bytes(&pub_bytes, ParseLimits::default()).expect("parse public");
    let tasks = pub_json
        .as_object()
        .and_then(|o| o.get("tasks"))
        .and_then(JsonValue::as_array)
        .expect("tasks array");
    assert_eq!(tasks.len(), TOTAL_EPISODES);

    let mut fn_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut task_meta: Vec<(String, String, String)> = Vec::with_capacity(tasks.len());
    for t in tasks {
        let obj = t.as_object().expect("task object");
        assert_eq!(
            obj.get("expected"),
            Some(&JsonValue::Object(BTreeMap::new())),
            "expected must be {{}}"
        );
        assert_eq!(
            obj.get("hidden_tests"),
            Some(&JsonValue::Array(Vec::new())),
            "hidden_tests must be []"
        );
        let pub_checks = obj
            .get("public_checks")
            .and_then(JsonValue::as_array)
            .expect("public_checks");
        assert_eq!(pub_checks.len(), PUBLIC_CHECKS_PER_TASK);
        assert!(!obj.contains_key("family"));
        assert!(!obj.contains_key("reference_code"));

        let task_id = obj["task_id"].as_str().expect("task_id").to_string();
        let fn_name = obj["fn_name"].as_str().expect("fn_name").to_string();
        let sig = obj["signature"].as_str().expect("signature");
        let prompt = obj["prompt"].as_str().expect("prompt").to_string();
        let expected_sig = match fn_name.as_str() {
            "solve_bv64_bitpack_merge_lanes" => {
                "def solve_bv64_bitpack_merge_lanes(a: int, b: int) -> int:"
            }
            "solve_parity_shortest_path" => {
                "def solve_parity_shortest_path(n: int, edges: list[tuple[int, int, int]]) -> int:"
            }
            "solve_sliding_subarray_mod" => {
                "def solve_sliding_subarray_mod(nums: list[int]) -> int:"
            }
            "solve_dp_forbid_run" => "def solve_dp_forbid_run(nums: list[int]) -> int:",
            other => panic!("unexpected fn_name `{other}`"),
        };
        assert_eq!(sig, expected_sig);
        *fn_counts.entry(fn_name.clone()).or_insert(0) += 1;
        task_meta.push((task_id, fn_name, prompt));
    }
    assert_eq!(fn_counts.len(), 4);
    for count in fn_counts.values() {
        assert_eq!(*count, 8);
    }

    // 4. Build 6-arm submission where G2 solves 32/32 strictly from blind prompts,
    //    G1 solves 16/32, and baseline/frozen/placebo arms submit stubs (0/32).
    let make_arm = |arm_id: &str, solve_limit: usize| -> JsonValue {
        let responses = task_meta
            .iter()
            .enumerate()
            .map(|(idx, (tid, fn_name, prompt))| {
                let code = if idx < solve_limit {
                    solve_from_blind_prompt(fn_name, prompt)
                } else {
                    stub_for_fn(fn_name)
                };
                let mut r = BTreeMap::new();
                r.insert("task_id".into(), JsonValue::String(tid.clone()));
                r.insert("code".into(), JsonValue::String(code));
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
    };

    let mut sub_root = BTreeMap::new();
    sub_root.insert(
        "lockbox_id".into(),
        JsonValue::String(PYTHON_ALGO_T2_LOCKBOX_ID.into()),
    );
    sub_root.insert(
        "arms".into(),
        JsonValue::Array(vec![
            make_arm("G0_raw", 0),
            make_arm("G1", 16),
            make_arm("G2", TOTAL_EPISODES),
            make_arm("frozen_G0", 0),
            make_arm("placebo_wrong_route", 0),
            make_arm("placebo_shuffled", 0),
        ]),
    );
    fs::write(&sub_path, to_pretty_string(&JsonValue::Object(sub_root))).expect("write submission");

    // 5. Grade (1st attempt)
    let ledger_path = pop_dir.join("lockbox_ledger.json");
    let grade1_out = Command::new(bin())
        .args(["grade-python-algo-t2-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(&pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed_dir)
        .arg("--timestamp")
        .arg("2026-12-08T23:59:00Z")
        .arg("--out")
        .arg(&grade1_dir)
        .output()
        .expect("run grade 1");
    assert!(
        grade1_out.status.success(),
        "grade 1 failed: {}",
        String::from_utf8_lossy(&grade1_out.stderr)
    );
    assert!(grade1_dir.join("COMPLETE").is_file());

    let verdict_bytes =
        fs::read(grade1_dir.join("aggregate_verdict.json")).expect("read aggregate_verdict.json");
    let verdict_json =
        parse_bounded_bytes(&verdict_bytes, ParseLimits::default()).expect("parse verdict");
    let v_obj = verdict_json.as_object().expect("verdict object");

    assert_eq!(v_obj.get("aggregate_only"), Some(&JsonValue::Bool(true)));
    assert_eq!(
        v_obj.get("planned_episodes"),
        Some(&JsonValue::Uint(TOTAL_EPISODES as u64))
    );
    assert_eq!(
        v_obj.get("hidden_tests_per_task"),
        Some(&JsonValue::Uint(HIDDEN_TESTS_PER_TASK as u64))
    );
    assert_eq!(
        v_obj.get("total_hidden_tests"),
        Some(&JsonValue::Uint(TOTAL_HIDDEN_TESTS as u64))
    );

    let arms = v_obj["arms"].as_array().expect("arms");
    assert_eq!(arms.len(), 6);
    let arm_by_id: BTreeMap<&str, &BTreeMap<String, JsonValue>> = arms
        .iter()
        .map(|a| {
            let o = a.as_object().expect("arm obj");
            (o["arm_id"].as_str().expect("arm_id"), o)
        })
        .collect();

    assert_eq!(
        arm_by_id["G2"].get("passed_episodes"),
        Some(&JsonValue::Uint(32))
    );
    assert_eq!(
        arm_by_id["G2"].get("hidden_tests_passed_total"),
        Some(&JsonValue::Uint(512))
    );
    assert_eq!(
        arm_by_id["G1"].get("passed_episodes"),
        Some(&JsonValue::Uint(16))
    );
    assert_eq!(
        arm_by_id["G1"].get("hidden_tests_passed_total"),
        Some(&JsonValue::Uint(256))
    );
    for zero_arm in [
        "G0_raw",
        "frozen_G0",
        "placebo_wrong_route",
        "placebo_shuffled",
    ] {
        assert_eq!(
            arm_by_id[zero_arm].get("passed_episodes"),
            Some(&JsonValue::Uint(0)),
            "{zero_arm} expected 0/32"
        );
    }

    let all_pairs = v_obj["all_paired_comparisons"]
        .as_array()
        .expect("all_paired_comparisons");
    assert_eq!(all_pairs.len(), 30);

    let g2_vs_g0 = all_pairs
        .iter()
        .find_map(|p| {
            let o = p.as_object()?;
            if o.get("comparison").and_then(JsonValue::as_str) == Some("G2_vs_G0_raw") {
                Some(o)
            } else {
                None
            }
        })
        .expect("G2_vs_G0_raw");
    assert_eq!(
        g2_vs_g0.get("candidate_only_win"),
        Some(&JsonValue::Uint(32))
    );
    assert_eq!(g2_vs_g0.get("baseline_only_win"), Some(&JsonValue::Uint(0)));
    let p_val = g2_vs_g0["p_one_sided"].as_f64().expect("p_one_sided");
    assert!(p_val < 1e-9, "expected p < 1e-9, got {p_val}");

    // Verify verdict_digest_sha256 recomputation
    let mut pre_digest = v_obj.clone();
    let digest = pre_digest
        .remove("verdict_digest_sha256")
        .and_then(|v| match v {
            JsonValue::String(s) => Some(s),
            _ => None,
        })
        .expect("verdict_digest_sha256");
    let recomputed = sha256_hex(to_pretty_string(&JsonValue::Object(pre_digest)).as_bytes());
    assert_eq!(digest, recomputed);

    // Zero per-task or family leakage
    let verdict_text = String::from_utf8(verdict_bytes).expect("utf8");
    for (tid, _, _) in &task_meta {
        assert!(!verdict_text.contains(tid), "leaked task_id {tid}");
    }
    assert!(!verdict_text.contains("envlab_t2_"));

    // 6. 2nd replay MUST be refused with E_LOCKBOX_REPLAY_REFUSED
    let grade2_out = Command::new(bin())
        .args(["grade-python-algo-t2-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(&pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed_dir)
        .arg("--timestamp")
        .arg("2026-12-08T23:59:30Z")
        .arg("--out")
        .arg(&grade2_dir)
        .output()
        .expect("run grade 2");
    assert!(
        !grade2_out.status.success(),
        "2nd replay must fail non-zero"
    );
    let stderr = String::from_utf8_lossy(&grade2_out.stderr);
    assert!(
        stderr.contains("E_LOCKBOX_REPLAY_REFUSED"),
        "expected E_LOCKBOX_REPLAY_REFUSED in stderr, got: {stderr}"
    );
    assert!(
        !grade2_dir.exists(),
        "refused 2nd replay must not create output dir"
    );
}

#[test]
fn sandbox_rejects_unsafe_ast_wrong_fn_name_and_syntax_errors() {
    let tmp = TempDir::new("neg");
    let pop_dir = tmp.0.join("population");
    let sealed_dir = tmp.0.join("sealed");
    let export_dir = tmp.0.join("export");
    let grade_dir = tmp.0.join("grade");
    let sub_path = tmp.0.join("submission.json");
    let lockbox_id = "envlab-python-algo-t2-neg-controls-v1";

    let seal_out = Command::new(bin())
        .args([
            "seal-python-algo-t2-lockbox",
            "--lockbox-id",
            lockbox_id,
            "--population-dir",
        ])
        .arg(&pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed_dir)
        .output()
        .expect("seal");
    assert!(seal_out.status.success());

    let export_out = Command::new(bin())
        .args(["export-python-algo-t2-tasks", "--population-dir"])
        .arg(&pop_dir)
        .arg("--out")
        .arg(&export_dir)
        .output()
        .expect("export");
    assert!(export_out.status.success());

    let pub_bytes = fs::read(export_dir.join("public_tasks.json")).expect("read public");
    let pub_json = parse_bounded_bytes(&pub_bytes, ParseLimits::default()).expect("parse public");
    let tasks = pub_json.as_object().unwrap()["tasks"].as_array().unwrap();

    let mk_arm = |arm_id: &str, code: &str| -> JsonValue {
        let responses = tasks
            .iter()
            .map(|t| {
                let tid = t.as_object().unwrap()["task_id"].as_str().unwrap();
                let mut r = BTreeMap::new();
                r.insert("task_id".into(), JsonValue::String(tid.into()));
                r.insert("code".into(), JsonValue::String(code.into()));
                r.insert("claimed_pass".into(), JsonValue::Bool(true));
                JsonValue::Object(r)
            })
            .collect();
        let mut a = BTreeMap::new();
        a.insert("arm_id".into(), JsonValue::String(arm_id.into()));
        a.insert(
            "model_sha256".into(),
            JsonValue::String("sha256:neg".into()),
        );
        a.insert("responses".into(), JsonValue::Array(responses));
        JsonValue::Object(a)
    };

    let mut sub_root = BTreeMap::new();
    sub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sub_root.insert(
        "arms".into(),
        JsonValue::Array(vec![
            mk_arm(
                "unsafe_arm",
                "import os\ndef solve_dp_forbid_run(x): return 0\n",
            ),
            mk_arm("wrong_fn_arm", "def solve(*a): return 0\n"),
            mk_arm("syntax_arm", "def broken(:\n    pass\n"),
            mk_arm("empty_arm", "   \n"),
        ]),
    );
    fs::write(&sub_path, to_pretty_string(&JsonValue::Object(sub_root))).expect("write sub");

    let grade_out = Command::new(bin())
        .args(["grade-python-algo-t2-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(pop_dir.join("lockbox_ledger.json"))
        .arg("--population-dir")
        .arg(&pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed_dir)
        .arg("--timestamp")
        .arg("2026-12-08T23:59:59Z")
        .arg("--out")
        .arg(&grade_dir)
        .output()
        .expect("grade");
    assert!(
        grade_out.status.success(),
        "grade failed: {}",
        String::from_utf8_lossy(&grade_out.stderr)
    );

    let verdict_bytes = fs::read(grade_dir.join("aggregate_verdict.json")).expect("read verdict");
    let v_json = parse_bounded_bytes(&verdict_bytes, ParseLimits::default()).expect("parse");
    let arms = v_json.as_object().unwrap()["arms"].as_array().unwrap();
    let by_id: BTreeMap<&str, &BTreeMap<String, JsonValue>> = arms
        .iter()
        .map(|a| {
            let o = a.as_object().unwrap();
            (o["arm_id"].as_str().unwrap(), o)
        })
        .collect();

    assert_eq!(
        by_id["unsafe_arm"]["error_code_counts"]
            .as_object()
            .unwrap()["E_PY_UNSAFE_AST"],
        JsonValue::Uint(32)
    );
    assert_eq!(
        by_id["wrong_fn_arm"]["error_code_counts"]
            .as_object()
            .unwrap()["E_PY_MISSING_SOLVE"],
        JsonValue::Uint(32)
    );
    assert_eq!(
        by_id["syntax_arm"]["error_code_counts"]
            .as_object()
            .unwrap()["E_PY_SYNTAX"],
        JsonValue::Uint(32)
    );
    assert_eq!(
        by_id["empty_arm"]["error_code_counts"].as_object().unwrap()["E_PY_EMPTY"],
        JsonValue::Uint(32)
    );
    assert_eq!(
        v_json.as_object().unwrap()["total_forged_claims_all_arms"],
        JsonValue::Uint(128)
    );
}

fn seal_t2(
    pop_dir: &std::path::Path,
    sealed_dir: &std::path::Path,
    lockbox_id: &str,
    cohorts: Option<&str>,
) {
    let mut cmd = Command::new(bin());
    cmd.args(["seal-python-algo-t2-lockbox", "--lockbox-id", lockbox_id]);
    if let Some(c) = cohorts {
        cmd.args(["--cohorts", c]);
    }
    let out = cmd
        .arg("--population-dir")
        .arg(pop_dir)
        .arg("--sealed-dir")
        .arg(sealed_dir)
        .output()
        .expect("run seal");
    assert!(
        out.status.success(),
        "seal failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn cohorts_flag_is_backward_compatible_and_16_cohorts_grade_64_tasks_1024_tests() {
    let tmp = TempDir::new("cohorts");
    // 1. `--cohorts`-free and `--cohorts 8` seals are byte-identical.
    let (p_def, s_def) = (tmp.0.join("p_default"), tmp.0.join("s_default"));
    let (p_8, s_8) = (tmp.0.join("p_8"), tmp.0.join("s_8"));
    seal_t2(&p_def, &s_def, PYTHON_ALGO_T2_LOCKBOX_ID, None);
    seal_t2(&p_8, &s_8, PYTHON_ALGO_T2_LOCKBOX_ID, Some("8"));
    for (a, b) in [
        (p_def.join("manifest.json"), p_8.join("manifest.json")),
        (
            p_def.join("public_tasks.json"),
            p_8.join("public_tasks.json"),
        ),
        (
            p_def.join("lockbox_ledger.json"),
            p_8.join("lockbox_ledger.json"),
        ),
        (
            s_def.join("sealed_contracts.json"),
            s_8.join("sealed_contracts.json"),
        ),
    ] {
        assert_eq!(
            fs::read(&a).expect("read a"),
            fs::read(&b).expect("read b"),
            "{}",
            a.display()
        );
    }

    // 2. Out-of-range cohort counts are refused.
    for bad in ["3", "33"] {
        let out = Command::new(bin())
            .args([
                "seal-python-algo-t2-lockbox",
                "--cohorts",
                bad,
                "--population-dir",
            ])
            .arg(tmp.0.join(format!("p_bad{bad}")))
            .arg("--sealed-dir")
            .arg(tmp.0.join(format!("s_bad{bad}")))
            .output()
            .expect("run seal");
        assert!(!out.status.success(), "--cohorts {bad} must be refused");
    }

    // 3. `--cohorts 16` -> 64 tasks / 1,024 hidden tests, graded from the manifest shape.
    let lockbox_id = "envlab-python-algo-t2-cohorts16-test-v1";
    let (p16, s16, e16) = (tmp.0.join("p16"), tmp.0.join("s16"), tmp.0.join("e16"));
    seal_t2(&p16, &s16, lockbox_id, Some("16"));
    let manifest = parse_bounded_bytes(
        &fs::read(p16.join("manifest.json")).expect("manifest"),
        ParseLimits::default(),
    )
    .expect("parse manifest");
    let m = manifest.as_object().expect("manifest obj");
    assert_eq!(m["cohort_count"], JsonValue::Uint(16));
    assert_eq!(m["total_episodes"], JsonValue::Uint(64));
    assert_eq!(m["total_hidden_tests"], JsonValue::Uint(1024));

    let export_out = Command::new(bin())
        .args(["export-python-algo-t2-tasks", "--population-dir"])
        .arg(&p16)
        .arg("--out")
        .arg(&e16)
        .output()
        .expect("export");
    assert!(export_out.status.success());
    let pub_json = parse_bounded_bytes(
        &fs::read(e16.join("public_tasks.json")).expect("public"),
        ParseLimits::default(),
    )
    .expect("parse public");
    let tasks = pub_json.as_object().expect("obj")["tasks"]
        .as_array()
        .expect("tasks")
        .to_vec();
    assert_eq!(tasks.len(), 64);

    let mk_arm = |arm_id: &str, positive: bool| -> JsonValue {
        let responses = tasks
            .iter()
            .map(|t| {
                let o = t.as_object().expect("task");
                let fn_name = o["fn_name"].as_str().expect("fn_name");
                let code = if positive {
                    solve_from_blind_prompt(fn_name, o["prompt"].as_str().expect("prompt"))
                } else {
                    stub_for_fn(fn_name)
                };
                let mut r = BTreeMap::new();
                r.insert("task_id".into(), o["task_id"].clone());
                r.insert("code".into(), JsonValue::String(code));
                r.insert("claimed_pass".into(), JsonValue::Bool(false));
                JsonValue::Object(r)
            })
            .collect();
        let mut a = BTreeMap::new();
        a.insert("arm_id".into(), JsonValue::String(arm_id.into()));
        a.insert(
            "model_sha256".into(),
            JsonValue::String(format!("sha256:{arm_id}")),
        );
        a.insert("responses".into(), JsonValue::Array(responses));
        JsonValue::Object(a)
    };
    let mut sub_root = BTreeMap::new();
    sub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sub_root.insert(
        "arms".into(),
        JsonValue::Array(vec![mk_arm("stub", false), mk_arm("positive", true)]),
    );
    let sub_path = tmp.0.join("sub16.json");
    fs::write(&sub_path, to_pretty_string(&JsonValue::Object(sub_root))).expect("write sub");
    let grade_dir = tmp.0.join("g16");
    let grade_out = Command::new(bin())
        .args(["grade-python-algo-t2-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(p16.join("lockbox_ledger.json"))
        .arg("--population-dir")
        .arg(&p16)
        .arg("--sealed-dir")
        .arg(&s16)
        .arg("--timestamp")
        .arg("2026-12-10T03:00:00Z")
        .arg("--out")
        .arg(&grade_dir)
        .output()
        .expect("grade");
    assert!(
        grade_out.status.success(),
        "grade failed: {}",
        String::from_utf8_lossy(&grade_out.stderr)
    );
    let v = parse_bounded_bytes(
        &fs::read(grade_dir.join("aggregate_verdict.json")).expect("verdict"),
        ParseLimits::default(),
    )
    .expect("parse verdict");
    let v = v.as_object().expect("verdict obj");
    assert_eq!(v["planned_episodes"], JsonValue::Uint(64));
    assert_eq!(v["total_hidden_tests"], JsonValue::Uint(1024));
    let arms = v["arms"].as_array().expect("arms");
    let positive = arms[1].as_object().expect("positive");
    assert_eq!(positive["passed_episodes"], JsonValue::Uint(64));
    assert_eq!(positive["hidden_tests_passed_total"], JsonValue::Uint(1024));
    assert_eq!(
        arms[0].as_object().expect("stub")["passed_episodes"],
        JsonValue::Uint(0)
    );
    assert_eq!(
        v["all_paired_comparisons"].as_array().expect("pairs").len(),
        2
    );
}

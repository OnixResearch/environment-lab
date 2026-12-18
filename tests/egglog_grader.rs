use environment_lab::egglog_grader::{
    fuzz_compare_programs, generate_deterministic_fuzz_probes, grade_expr_equivalence,
    grade_program_equivalence_default, AstExpr, AstProgram, AstStmt, EquivalenceVerdict,
    SaturationLimits, EGGLOG_AST_EQUIV_GRADE_SCHEMA,
};
use environment_lab::json::to_pretty_string;

#[test]
fn formal_unification_across_nontrivial_syntactic_differences() {
    // Two independently written loop controllers with genuine syntactic differences:
    // - LHS ("rust_idiomatic"): explicit `if/else` guards for min/max/clamp, `<` / `>=`
    //   orientations, negated compound condition `!(lvl < min_lvl || flow == 0)`, subtraction
    //   reordering, constant expressions `3 - 3` / `1 * step`, and variable names `lvl, acc`.
    // - RHS ("python_idiomatic"): `min`/`max`/`clamp`, De Morgan-pushed `&&` condition, flipped
    //   operands, tuple `MultiAssign`, renamed + reordered state variables `total, level`, and
    //   an extra dead local variable `scratch` that does not affect the return value.
    let params = ["init_lvl", "cap", "steps", "min_lvl", "flow"];

    let lhs = AstProgram::new(
        "rust_idiomatic",
        &params,
        vec![
            AstStmt::assign("lvl", AstExpr::var("init_lvl")),
            AstStmt::assign("acc", AstExpr::sub(AstExpr::int(5), AstExpr::int(5))),
            AstStmt::for_range(
                "i",
                AstExpr::int(0),
                AstExpr::var("steps"),
                vec![
                    AstStmt::assign(
                        "raw",
                        AstExpr::add(AstExpr::var("lvl"), AstExpr::var("flow")),
                    ),
                    // Clamp `raw` into [0, cap] via nested explicit if/else:
                    AstStmt::assign(
                        "clamped",
                        AstExpr::if_expr(
                            AstExpr::lt(AstExpr::var("raw"), AstExpr::int(0)),
                            AstExpr::int(0),
                            AstExpr::if_expr(
                                AstExpr::gt(AstExpr::var("raw"), AstExpr::var("cap")),
                                AstExpr::var("cap"),
                                AstExpr::var("raw"),
                            ),
                        ),
                    ),
                    AstStmt::if_stmt(
                        AstExpr::not(AstExpr::or(
                            AstExpr::lt(AstExpr::var("clamped"), AstExpr::var("min_lvl")),
                            AstExpr::eq(AstExpr::var("flow"), AstExpr::int(0)),
                        )),
                        vec![
                            // take = if clamped < flow { clamped } else { flow }
                            AstStmt::assign(
                                "take",
                                AstExpr::if_expr(
                                    AstExpr::lt(AstExpr::var("clamped"), AstExpr::var("flow")),
                                    AstExpr::var("clamped"),
                                    AstExpr::var("flow"),
                                ),
                            ),
                            AstStmt::assign(
                                "lvl",
                                AstExpr::sub(AstExpr::var("clamped"), AstExpr::var("take")),
                            ),
                            AstStmt::assign(
                                "acc",
                                AstExpr::add(
                                    AstExpr::add(AstExpr::var("acc"), AstExpr::var("take")),
                                    AstExpr::mul(AstExpr::int(1), AstExpr::var("i")),
                                ),
                            ),
                        ],
                        vec![AstStmt::assign("lvl", AstExpr::var("clamped"))],
                    ),
                ],
            ),
            AstStmt::ret(AstExpr::add(
                AstExpr::add(AstExpr::var("acc"), AstExpr::var("acc")),
                AstExpr::var("lvl"),
            )),
        ],
    );

    let rhs = AstProgram::new(
        "python_idiomatic",
        &params,
        vec![
            // Reversed order + renamed state vars: `total`, `level`
            AstStmt::multi_assign(
                vec!["total".into(), "level".into()],
                vec![AstExpr::int(0), AstExpr::var("init_lvl")],
            ),
            AstStmt::for_range(
                "k",
                AstExpr::int(0),
                AstExpr::var("steps"),
                vec![
                    AstStmt::assign("scratch", AstExpr::add(AstExpr::var("k"), AstExpr::int(99))),
                    AstStmt::assign(
                        "c",
                        AstExpr::clamp(
                            AstExpr::add(AstExpr::var("flow"), AstExpr::var("level")),
                            AstExpr::int(0),
                            AstExpr::var("cap"),
                        ),
                    ),
                    AstStmt::if_stmt(
                        AstExpr::and(
                            AstExpr::neq(AstExpr::int(0), AstExpr::var("flow")),
                            AstExpr::ge(AstExpr::var("c"), AstExpr::var("min_lvl")),
                        ),
                        vec![
                            AstStmt::assign(
                                "tx",
                                AstExpr::min(AstExpr::var("flow"), AstExpr::var("c")),
                            ),
                            AstStmt::multi_assign(
                                vec!["level".into(), "total".into()],
                                vec![
                                    AstExpr::sub(AstExpr::var("c"), AstExpr::var("tx")),
                                    AstExpr::add(
                                        AstExpr::var("k"),
                                        AstExpr::add(AstExpr::var("tx"), AstExpr::var("total")),
                                    ),
                                ],
                            ),
                        ],
                        vec![AstStmt::assign("level", AstExpr::var("c"))],
                    ),
                ],
            ),
            AstStmt::ret(AstExpr::add(
                AstExpr::var("level"),
                AstExpr::mul(AstExpr::int(2), AstExpr::var("total")),
            )),
        ],
    );

    let grade = grade_program_equivalence_default(&lhs, &rhs);
    assert_eq!(grade.schema_version, EGGLOG_AST_EQUIV_GRADE_SCHEMA);
    assert_eq!(grade.verdict, EquivalenceVerdict::ProvedEquivalent);
    assert!(
        grade.proved_equivalent,
        "expected formal proof, got {grade:?}"
    );
    assert!(
        !grade.pre_sat_root_equal,
        "programs must be syntactically distinct before saturation"
    );
    assert!(grade.post_sat_root_equal);
    assert!(grade.proved_with_syntactic_diff);
    assert!(!grade.stats.fired_rule_names.is_empty());
    assert!(grade.diffs.is_empty());

    // Sanity check runtime agreement on 24 random probes.
    let probes = generate_deterministic_fuzz_probes(
        0xE4_2026_1128,
        24,
        &[(0, 200), (50, 300), (1, 15), (10, 120), (0, 80)],
    );
    let fuzz = fuzz_compare_programs(&lhs, &rhs, &probes).unwrap();
    assert!(fuzz.all_passed);
    assert_eq!(fuzz.passed_probes, 24);
}

#[test]
fn beyond_12_fuzz_rejects_subtle_off_by_one_bug_and_localizes_minimal_diff() {
    // Reference vs candidate with an off-by-one condition bug (`>= alarm` vs `> alarm`)
    // that triggers ONLY when `q == alarm`. On 12 random fuzz probes where `q` never hits
    // exact equality with `alarm`, fuzzing gives 12/12 false consensus, while Egglog
    // formally rejects and localizes the exact diverging branch condition!
    let params = ["q0", "steps", "inflow", "alarm", "penalty"];

    let make_prog = |label: &str, strict_gt: bool| {
        let cond = if strict_gt {
            AstExpr::gt(AstExpr::var("q"), AstExpr::var("alarm"))
        } else {
            AstExpr::ge(AstExpr::var("q"), AstExpr::var("alarm"))
        };
        AstProgram::new(
            label,
            &params,
            vec![
                AstStmt::assign("q", AstExpr::var("q0")),
                AstStmt::assign("pen", AstExpr::int(0)),
                AstStmt::for_range(
                    "i",
                    AstExpr::int(0),
                    AstExpr::var("steps"),
                    vec![
                        AstStmt::assign(
                            "q",
                            AstExpr::add(AstExpr::var("q"), AstExpr::var("inflow")),
                        ),
                        AstStmt::if_stmt(
                            cond,
                            vec![AstStmt::assign(
                                "pen",
                                AstExpr::add(AstExpr::var("pen"), AstExpr::var("penalty")),
                            )],
                            vec![AstStmt::assign(
                                "pen",
                                AstExpr::max(
                                    AstExpr::int(0),
                                    AstExpr::sub(AstExpr::var("pen"), AstExpr::int(1)),
                                ),
                            )],
                        ),
                    ],
                ),
                AstStmt::ret(AstExpr::add(AstExpr::var("q"), AstExpr::var("pen"))),
            ],
        )
    };

    let reference = make_prog("reference", false);
    let off_by_one = make_prog("off_by_one_candidate", true);

    // 12 random fuzz probes where `alarm` is far above `q` trajectory -> 12/12 FALSE CONSENSUS!
    let probes = generate_deterministic_fuzz_probes(
        0xBEEF_0012,
        12,
        &[(10, 40), (3, 7), (5, 15), (400, 600), (10, 50)],
    );
    let fuzz = fuzz_compare_programs(&reference, &off_by_one, &probes).unwrap();
    assert_eq!(fuzz.total_probes, 12);
    assert_eq!(
        fuzz.passed_probes, 12,
        "12 random fuzz probes should falsely pass on rare off-by-one boundary"
    );
    assert!(fuzz.all_passed);

    // Egglog formal grader catches the off-by-one bug across ALL inputs and localizes it!
    let grade = grade_program_equivalence_default(&reference, &off_by_one);
    assert_eq!(grade.verdict, EquivalenceVerdict::NotEquivalent);
    assert!(!grade.proved_equivalent);
    assert!(!grade.post_sat_root_equal);
    assert_eq!(
        grade.diffs.len(),
        1,
        "only `pen` update diverges (`q` update unifies!), got: {:?}",
        grade.diffs
    );
    assert_eq!(grade.diffs[0].location, "loop_update:pen");
    assert!(
        grade.diffs[0].path.iter().any(|p| p == "branch condition"),
        "expected minimal diff path to point directly to branch condition, got {:?}",
        grade.diffs[0]
    );
    assert!(
        grade.diffs[0].summary.contains("alarm"),
        "expected diff summary to reference `alarm`, got: {}",
        grade.diffs[0].summary
    );
}

#[test]
fn beyond_12_fuzz_rejects_wave_x7_scope_bug_and_localizes_exact_state_var() {
    // Models Wave X7's `thermal_storage_dispatch` scope bug:
    // - Reference updates `d = max(18, d + (h % 13) - 6)` unconditionally after the `if/else`.
    // - Buggy candidate puts `d` update INSIDE the `else` branch due to flat bullet ambiguity.
    // On 12 fuzz probes where the `else` branch happens to be active on every step, fuzzing
    // passes 12/12, whereas Egglog formally rejects and pinpoints `loop_update:d` ONLY!
    let params = ["h0", "d0", "steps", "peak", "intake"];

    let reference = AstProgram::new(
        "indented_ref",
        &params,
        vec![
            AstStmt::assign("h", AstExpr::var("h0")),
            AstStmt::assign("d", AstExpr::var("d0")),
            AstStmt::for_range(
                "i",
                AstExpr::int(0),
                AstExpr::var("steps"),
                vec![
                    AstStmt::if_stmt(
                        AstExpr::ge(AstExpr::var("h"), AstExpr::var("peak")),
                        vec![AstStmt::assign(
                            "h",
                            AstExpr::sub(AstExpr::var("h"), AstExpr::int(10)),
                        )],
                        vec![AstStmt::assign(
                            "h",
                            AstExpr::add(AstExpr::var("h"), AstExpr::var("intake")),
                        )],
                    ),
                    // Unconditional loop-tail update of `d`:
                    AstStmt::assign(
                        "d",
                        AstExpr::max(
                            AstExpr::int(18),
                            AstExpr::sub(
                                AstExpr::add(
                                    AstExpr::var("d"),
                                    AstExpr::rem(AstExpr::var("h"), AstExpr::int(13)),
                                ),
                                AstExpr::int(6),
                            ),
                        ),
                    ),
                ],
            ),
            AstStmt::ret(AstExpr::add(AstExpr::var("h"), AstExpr::var("d"))),
        ],
    );

    let scoped_bug = AstProgram::new(
        "flat_scope_bug",
        &params,
        vec![
            AstStmt::assign("h", AstExpr::var("h0")),
            AstStmt::assign("d", AstExpr::var("d0")),
            AstStmt::for_range(
                "i",
                AstExpr::int(0),
                AstExpr::var("steps"),
                vec![AstStmt::if_stmt(
                    AstExpr::ge(AstExpr::var("h"), AstExpr::var("peak")),
                    vec![AstStmt::assign(
                        "h",
                        AstExpr::sub(AstExpr::var("h"), AstExpr::int(10)),
                    )],
                    vec![
                        AstStmt::assign(
                            "h",
                            AstExpr::add(AstExpr::var("h"), AstExpr::var("intake")),
                        ),
                        // BUG: `d` update accidentally nested inside `else`!
                        AstStmt::assign(
                            "d",
                            AstExpr::max(
                                AstExpr::int(18),
                                AstExpr::sub(
                                    AstExpr::add(
                                        AstExpr::var("d"),
                                        AstExpr::rem(AstExpr::var("h"), AstExpr::int(13)),
                                    ),
                                    AstExpr::int(6),
                                ),
                            ),
                        ),
                    ],
                )],
            ),
            AstStmt::ret(AstExpr::add(AstExpr::var("h"), AstExpr::var("d"))),
        ],
    );

    // 12 random fuzz probes where `peak` is high so `else` branch runs every iteration -> 12/12!
    let probes = generate_deterministic_fuzz_probes(
        0x7777_0012,
        12,
        &[(50, 100), (40, 120), (3, 6), (800, 1000), (5, 15)],
    );
    let fuzz = fuzz_compare_programs(&reference, &scoped_bug, &probes).unwrap();
    assert_eq!(fuzz.passed_probes, 12);
    assert!(fuzz.all_passed);

    // Egglog formally rejects and pinpoints `loop_update:d` (skipping unified `h`!).
    let grade = grade_program_equivalence_default(&reference, &scoped_bug);
    assert_eq!(grade.verdict, EquivalenceVerdict::NotEquivalent);
    assert!(!grade.proved_equivalent);
    assert_eq!(grade.diffs.len(), 1);
    assert_eq!(grade.diffs[0].location, "loop_update:d");
    assert!(
        grade.diffs[0]
            .summary
            .contains("loop update of state var 'd'"),
        "unexpected diff summary: {}",
        grade.diffs[0].summary
    );
}

#[test]
fn sound_rejection_of_non_equivalent_expressions_and_malformed_inputs() {
    let params = vec!["a".into(), "b".into(), "x".into()];

    // Non-commutative subtraction must NEVER unify.
    let sub_grade = grade_expr_equivalence(
        &params,
        &AstExpr::sub(AstExpr::var("a"), AstExpr::var("b")),
        &AstExpr::sub(AstExpr::var("b"), AstExpr::var("a")),
        SaturationLimits::default(),
    );
    assert_eq!(sub_grade.verdict, EquivalenceVerdict::NotEquivalent);
    assert!(!sub_grade.proved_equivalent);

    // Unconstrained clamp order swap `min(b, max(a, x))` vs `max(a, min(b, x))`
    // is UNSOUND when `a > b`, so guarded rewrite must NOT fire!
    let clamp_unsound = grade_expr_equivalence(
        &params,
        &AstExpr::min(
            AstExpr::var("b"),
            AstExpr::max(AstExpr::var("a"), AstExpr::var("x")),
        ),
        &AstExpr::max(
            AstExpr::var("a"),
            AstExpr::min(AstExpr::var("b"), AstExpr::var("x")),
        ),
        SaturationLimits::default(),
    );
    assert_eq!(clamp_unsound.verdict, EquivalenceVerdict::NotEquivalent);
    assert!(!clamp_unsound.proved_equivalent);

    // Undefined variable returns LoweringError cleanly without panicking.
    let bad_grade = grade_expr_equivalence(
        &params,
        &AstExpr::var("missing_var"),
        &AstExpr::var("a"),
        SaturationLimits::default(),
    );
    assert_eq!(bad_grade.verdict, EquivalenceVerdict::LoweringError);
    assert!(!bad_grade.proved_equivalent);
    assert!(bad_grade
        .error
        .as_deref()
        .unwrap_or("")
        .contains("missing_var"));
}

#[test]
fn grade_json_serialization_is_deterministic_and_host_path_free() {
    let params = vec!["x".into(), "y".into()];
    let g1 = grade_expr_equivalence(
        &params,
        &AstExpr::add(AstExpr::var("x"), AstExpr::var("y")),
        &AstExpr::add(AstExpr::var("y"), AstExpr::var("x")),
        SaturationLimits::default(),
    );
    let g2 = grade_expr_equivalence(
        &params,
        &AstExpr::add(AstExpr::var("x"), AstExpr::var("y")),
        &AstExpr::add(AstExpr::var("y"), AstExpr::var("x")),
        SaturationLimits::default(),
    );
    let s1 = to_pretty_string(&g1.to_json());
    let s2 = to_pretty_string(&g2.to_json());
    assert_eq!(s1, s2);
    assert!(s1.contains("\"proved_with_syntactic_diff\": true"));
    for forbidden in ["/home/", "/Users/", "/tmp/", "192.168.", "127.0.0.1"] {
        assert!(!s1.contains(forbidden));
    }
}

//! The budget tests are listed once, in `xtask::check::BUDGETS`: CI and a release's review both run
//! `cargo xtask check --budgets`, never a copy of the list.

use xtask::check::BUDGETS;

#[test]
fn ci_runs_the_budgets_through_xtask_never_a_copy() {
    let ci = include_str!("../../../.github/workflows/ci.yml");
    assert!(ci.contains("cargo xtask check --budgets"), "{ci}");
    assert!(!ci.contains("-- --ignored"), "a budget run copied into CI: {ci}");
}

#[test]
fn each_budget_is_an_ignored_test_run_optimized() {
    assert_eq!(BUDGETS.len(), 4);
    for (label, args) in BUDGETS {
        assert!(args.contains(&"--ignored") && args.contains(&"--locked"), "{label}: {args:?}");
        assert!(args.contains(&"--release") || args.contains(&"budget"), "{label}: optimized, as people run it");
    }
}

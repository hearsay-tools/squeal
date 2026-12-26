use super::{Outcome, retried};

// With --reruns the plugin buffers the ordinary setup, call and teardown.
// The subtests report immediately, before that setup reaches the log.
const RETRY: &str = "call:passed setup:passed call:rerun teardown:passed";

#[test]
fn retry_subtests_keep_a_final_failure_but_never_hide_one() {
    let failed = retried(
        "sub:call:failed setup:passed call:rerun teardown:passed sub:call:failed setup:passed call:failed teardown:passed",
    );
    assert!(!failed.unmatched_failure);
    assert_eq!(failed.completed.len(), 2);
    assert_eq!(failed.completed[1].results[0].outcome, Outcome::Fail);
    assert_eq!(failed.completed[1].results[0].errors.len(), 2);

    let hidden = retried(
        "sub:call:failed setup:passed call:rerun teardown:passed sub:call:failed setup:passed call:passed teardown:passed",
    );
    assert!(!hidden.unmatched_failure);
    assert_eq!(hidden.completed.len(), 2);
    assert_eq!(hidden.completed[1].results[0].outcome, Outcome::Fail);
    assert_eq!(hidden.completed[1].results[0].errors.len(), 1);
}

#[test]
fn a_passing_teardown_subtest_does_not_clear_a_body_skip() {
    let report = retried("setup:passed call:skipped sub:call:passed teardown:passed");
    assert!(!report.unmatched_failure);
    assert_eq!(report.completed.len(), 2);
    assert_eq!(report.completed[1].results[0].outcome, Outcome::Skip);
}

/// pytest-retry sends the body of its last attempt with the mark of a subtest.
#[test]
fn a_retried_call_is_not_the_verdict_beside_a_skip() {
    for stream in [
        "setup:passed call:skipped call:retried sub:call:skipped teardown:passed",
        "setup:passed call:retried sub:call:skipped teardown:passed",
    ] {
        let report = retried(stream);
        assert!(!report.unmatched_failure, "{stream}");
        assert_eq!(report.completed.len(), 2, "{stream}");
        assert_eq!(
            report.completed[1].results[0].outcome,
            Outcome::Skip,
            "{stream}"
        );
    }
}

#[test]
fn subtests_can_precede_the_buffered_setup_of_the_last_attempt() {
    for (calls, expected) in [
        (
            "call:passed call:passed setup:passed call:passed",
            Outcome::Pass,
        ),
        ("call:passed setup:passed call:skipped", Outcome::Skip),
        ("call:failed setup:passed call:passed", Outcome::Fail),
    ] {
        let report = retried(&format!("{RETRY} {calls} teardown:passed"));
        assert!(!report.unmatched_failure);
        assert_eq!(report.completed.len(), 2, "{calls}");
        let result = &report.completed[1].results[0];
        assert_eq!(result.outcome, expected);
        if expected == Outcome::Fail {
            assert_eq!(result.errors[0]["message"], "phase 4");
        }
    }
}

#[test]
fn repeated_calls_keep_each_failure_even_beside_skips_or_an_outer_pass() {
    for (sequence, messages) in [
        (
            "setup:passed call:passed call:failed call:skipped call:passed teardown:passed",
            vec!["phase 2"],
        ),
        (
            "setup:passed call:failed call:skipped call:failed teardown:failed",
            vec!["phase 1", "phase 3", "[teardown] phase 4"],
        ),
        (
            "setup:passed call:skipped call:failed teardown:passed",
            vec!["phase 2"],
        ),
        (
            "call:failed setup:passed call:failed teardown:passed",
            vec!["phase 0", "phase 2"],
        ),
    ] {
        let report = retried(sequence);
        assert!(!report.unmatched_failure, "{sequence}");
        assert_eq!(report.completed.len(), 2);
        assert_eq!(report.completed[0].results[0].outcome, Outcome::Pass);
        let result = &report.completed[1].results[0];
        assert_eq!(result.outcome, Outcome::Fail);
        assert_eq!(result.errors.len(), messages.len());
        for (error, message) in result.errors.iter().zip(messages) {
            assert_eq!(error["message"], message);
        }
    }
}

#[test]
fn subtests_require_exactly_one_setup_an_outer_call_and_final_teardown() {
    for partial in [
        "call:passed call:passed teardown:passed",
        "call:passed setup:passed teardown:passed",
        "call:passed setup:skipped teardown:passed",
        "other:passed setup:passed call:passed teardown:passed",
        "setup:passed call:passed call:passed",
        "setup:passed call:passed setup:passed call:passed teardown:passed",
        "setup:passed call:passed teardown:passed call:passed teardown:passed",
        "setup:passed call:passed call:passed teardown:passed call:passed",
        "call:passed setup:passed call:passed",
        "setup:passed call:passed call:unknown teardown:passed",
    ] {
        for prefix in ["", RETRY] {
            let report = retried(&format!("{prefix} {partial}"));
            assert_eq!(report.completed.len(), 1, "{prefix} {partial}");
            assert_eq!(report.completed[0].path, "a.py");
        }
    }
}

#[test]
fn a_failed_subtest_before_rerun_withholds_only_its_file() {
    let report = retried(
        "call:failed setup:passed call:rerun teardown:passed call:passed setup:passed call:passed teardown:passed",
    );
    assert!(!report.unmatched_failure);
    assert_eq!(report.completed.len(), 1);
    assert_eq!(report.completed[0].path, "a.py");
}

#[test]
fn flaky_can_withhold_the_call_or_both_setup_and_call() {
    for previous in [
        "setup:passed teardown:passed",
        "teardown:passed",
        "teardown:passed teardown:passed",
        "teardown:passed setup:passed teardown:passed",
        "setup:passed call:passed teardown:passed",
    ] {
        for (outcome, expected) in [("passed", Outcome::Pass), ("failed", Outcome::Fail)] {
            let sequence = format!("{previous} setup:passed call:{outcome} teardown:passed");
            let report = retried(&sequence);
            assert_eq!(report.completed.len(), 2, "{sequence}");
            assert!(!report.unmatched_failure);
            let result = &report.completed[1].results[0];
            assert_eq!(result.outcome, expected);
            assert_eq!(
                result.duration_ms,
                sequence.split_whitespace().count() as f64
            );
            if expected == Outcome::Fail {
                assert_eq!(result.errors.len(), 1);
            }
        }
    }
}

#[test]
fn flaky_cannot_hide_a_failure_or_malformed_attempt_behind_a_pass() {
    for previous in [
        "setup:passed call:failed teardown:passed",
        "setup:passed teardown:failed",
        "setup:failed teardown:passed",
        "setup:passed call:rerun teardown:failed",
    ] {
        let report = retried(&format!(
            "{previous} setup:passed call:passed teardown:passed"
        ));
        assert_eq!(report.completed.len(), 1, "{previous}");
        assert_eq!(report.completed[0].path, "a.py");
    }
}

#[test]
fn flaky_teardown_failure_is_retained_or_blocks_a_later_pass() {
    let failed = retried(
        "setup:passed call:passed teardown:failed setup:passed call:failed teardown:passed",
    );
    assert!(!failed.unmatched_failure);
    assert_eq!(failed.completed.len(), 2);
    assert_eq!(failed.completed[1].results[0].outcome, Outcome::Fail);

    let hidden = retried(
        "setup:passed call:passed teardown:failed setup:passed call:passed teardown:passed",
    );
    assert!(!hidden.unmatched_failure);
    assert_eq!(hidden.completed.len(), 1);
}

#[test]
fn a_killed_flaky_retry_cannot_pass_on_a_teardown_without_a_call() {
    for sequence in [
        "teardown:passed",
        "teardown:passed teardown:passed",
        "setup:passed teardown:passed",
        "teardown:passed setup:passed",
        "setup:passed teardown:passed setup:passed",
        "teardown:passed setup:passed teardown:passed",
    ] {
        let report = retried(sequence);
        assert_eq!(report.completed.len(), 1, "{sequence}");
        assert_eq!(report.completed[0].path, "a.py");
    }
}

#[test]
fn pytest_retry_shares_setup_and_teardown_but_needs_a_final_call() {
    for (outcome, expected) in [("passed", Outcome::Pass), ("failed", Outcome::Fail)] {
        let report = retried(&format!(
            "setup:passed call:retried call:{outcome} teardown:passed"
        ));
        assert_eq!(report.completed.len(), 2);
        assert!(!report.unmatched_failure);
        assert_eq!(report.completed[1].results[0].outcome, expected);
    }
    for sequence in [
        "setup:passed call:retried teardown:passed",
        "setup:passed call:retried call:passed",
        "setup:retried call:passed teardown:passed",
        "call:retried setup:passed call:passed teardown:passed",
        "setup:passed call:passed teardown:retried",
        "call:retried teardown:passed",
    ] {
        assert_eq!(retried(sequence).completed.len(), 1, "{sequence}");
    }
}

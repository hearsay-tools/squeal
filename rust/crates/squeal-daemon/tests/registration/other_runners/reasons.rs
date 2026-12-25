//! 737 beside 736: why a file has no result, and a pass that is taken over.
use super::*;

/// Hangs in the second worktree once `N` is above 1.
const TEST: &str = "import os, time
N = 1
def test_works():
    end = time.monotonic() + 20
    while N > 1 and os.getcwd().endswith('peer') and time.monotonic() < end:
        time.sleep(0.02)
";

/// Of the second worktree.
fn reasons(two: &Two) -> String {
    let sql = "SELECT coalesce((SELECT value FROM meta WHERE key=?),'[]')";
    let key = format!("unknown-files:{}", id(&two.peer));
    two.repo.read(|tx| tx.query_row(sql, [key], |r| r.get(0)))
}

/// A run that took too long leaves its reason at the key. The pass that the
/// other worktree has for that key answers it, without a run.
#[test]
fn a_pass_that_is_taken_over_ends_the_reason_of_a_time_limit() {
    let later = TEST.replace("N = 1", "N = 2");
    for runner in [Pytest, PytestInContainer] {
        let two = Two::new(runner, TEST);
        for root in [&two.repo.root, &two.peer] {
            let path = root.join("squeal.config.json");
            let config = fs::read_to_string(&path).unwrap();
            let config = config.replacen('{', r#"{"runner":{"timeoutMs":4000},"#, 1);
            fs::write(path, config).unwrap();
        }
        let second = two.start(&two.peer);
        let own = current(&second, None);
        two.write(&two.peer, &later);
        wait(|| reasons(&two) != "[]");
        two.write(&two.peer, TEST);
        let back = current(&second, None);
        assert_eq!((&back.key, &back.run), (&own.key, &own.run), "{runner:?}");

        two.write(&two.repo.root, &later);
        let first = two.start(&two.repo.root);
        let there = current(&first, None);
        assert_ne!(there.key, own.key, "{runner:?}");
        let ran = two.runs(&two.peer);
        two.write(&two.peer, &later);
        assert_eq!(current(&second, Some(&own)), there, "{runner:?}");
        assert_eq!(two.runs(&two.peer), ran, "{runner:?}");
        assert_eq!(reasons(&two), "[]", "{runner:?}");
        end_all([second, first]);
    }
}

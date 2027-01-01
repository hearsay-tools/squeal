//! 032-571: a peer that lists the shared files under another key does not
//! cost a tool hook its news, each time the peer publishes.
use super::*;

/// After the projection, and before the last comparison.
const HELD: [usize; 2] = [1, 2];
/// What a test does in a held call is not the time of a comparison.
const HOLDS: Duration = Duration::from_secs(8);

const PEER: &str = "(SELECT id FROM worktrees WHERE root LIKE '%/peer')";
/// Told only from a list that is this worktree's.
const CHANGED: &str = "its imports include";

impl Pair {
    /// The hook's text, its report, and the git calls it made.
    fn tool(&self, held: &[usize], during: impl FnMut(usize)) -> (Reply, usize) {
        // A held call makes a comparison look slow, and the next hook would
        // then compare before its read.
        self.compared();
        let before = self.calls();
        let held: Vec<_> = held.iter().map(|n| before + n).collect();
        let (mut during, mut ran) = (during, 0);
        let (reply, took) = self.run_in(HOLDS, &after_a_tool(false), &held, |n| {
            ran += 1;
            during(n - before)
        });
        assert_eq!(ran, held.len());
        let reply = reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}"));
        (reply, self.calls() - before)
    }

    pub(super) fn vote_for(&self, reply: &Reply, delivered: bool) {
        let Reply::Answer {
            report: Some(r), ..
        } = reply
        else {
            panic!("no report")
        };
        vote(
            &self.f,
            &self.id,
            &after_a_tool(false),
            r.clone(),
            delivered,
        );
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_peer_under_another_key_during_every_read_costs_no_hook() {
    let p = Pair::new();
    fixed(&p);
    let (reply, calls) = p.tool(&HELD, |n| p.publish(n));
    // A vote that fails owes it again. That hook has the peer beside it too.
    p.vote_for(&reply, false);
    assert!(news(reply).unwrap().contains("FAIL -> PASS"));
    assert_eq!(calls, READ / 2, "one read");
    // The peer is back at the shared key before the next hook.
    p.publish(0);
    let (reply, calls) = p.tool(&HELD, |n| p.publish(n + 2));
    p.vote_for(&reply, true);
    assert!(news(reply).unwrap().contains("FAIL -> PASS"));
    assert_eq!(calls, READ / 2, "one read");
    p.silent();
}

/// The same key stands for the same imports, however their list is spelled.
#[test]
#[ignore = "requires paired Node executables"]
fn a_new_list_under_the_same_key_costs_no_second_read() {
    let p = Pair::new();
    fixed(&p);
    let (reply, calls) = p.tool(&[1], |_| {
        p.sql(|tx| {
            tx.execute(
                "UPDATE test_files SET closure_paths=json_insert(closure_paths,'$[#]','new.mjs')",
                [],
            )
        })
    });
    p.vote_for(&reply, true);
    assert!(news(reply).unwrap().contains("FAIL -> PASS"));
    assert_eq!(calls, READ / 2, "one read");
    p.silent();
}

/// A told failure names the changed files that it read. It keeps the peer's
/// list out while the peer lists the file again, or only loses its key.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_is_told_with_the_list_that_the_hook_read() {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    run(&p.f, &p.id, FAIL);
    // The peer listed the file last, under the shared key.
    p.sql(|tx| tx.execute(&format!("UPDATE test_files SET updated_by={PEER}"), []));
    p.sql(|tx| {
        let ours = "SELECT key FROM test_file_keys WHERE worktree_id<>";
        let sql =
            format!("UPDATE main.test_file_keys SET key=({ours}{PEER}) WHERE worktree_id={PEER}");
        tx.execute(&sql, [])
    });
    let told = |held: &[usize], change: &'static str, delivered| {
        let (reply, calls) = p.tool(held, |_| {
            p.sql(move |tx| tx.execute(&change.replace("PEER", PEER), []))
        });
        p.vote_for(&reply, delivered);
        assert_eq!(calls, READ / 2, "one read: {change}");
        news(reply).unwrap()
    };
    let read = told(&[], "", false);
    assert!(
        read.contains("PASS -> FAIL") && read.contains(CHANGED),
        "{read}"
    );
    let unkeyed = "UPDATE main.test_file_keys SET key=NULL WHERE worktree_id=PEER";
    assert_eq!(told(&[1], unkeyed, false), read);
    let again = "UPDATE main.test_file_keys SET key=(SELECT key FROM test_file_keys WHERE worktree_id<>PEER) WHERE worktree_id=PEER";
    p.sql(|tx| tx.execute(&again.replace("PEER", PEER), []));
    let listed = "UPDATE main.test_file_keys SET key='another' WHERE worktree_id=PEER";
    assert_eq!(told(&[1], listed, false), read);
    // The next hook reads that the list is not ours.
    let next = told(&[], "", true);
    assert!(
        next.contains("PASS -> FAIL") && !next.contains(CHANGED),
        "{next}"
    );
    p.silent();
}

/// 032-706: a hook that needs no other list still says what the list of the
/// failing file says, so it reads again when that one is replaced.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_is_not_told_with_a_list_that_was_replaced() {
    let p = Pair::with(false);
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    p.edit("new.mjs", "export default 1;");
    run(&p.f, &p.id, FAIL);
    let names = |reply: &Reply| {
        let text = news(reply.clone()).unwrap();
        assert!(text.contains("PASS -> FAIL"), "{text}");
        let line = text.lines().find(|l| l.contains(CHANGED)).unwrap();
        line.contains("new.mjs")
    };
    let (reply, calls) = p.tool(&[], |_| ());
    p.vote_for(&reply, false);
    assert!(!names(&reply));
    assert_eq!(calls, READ / 2, "one read");
    let (reply, _) = p.tool(&[1], |_| {
        p.sql(|tx| {
            let list = r#"["new.mjs","x.test.mjs"]"#;
            tx.execute("UPDATE test_files SET closure_paths=?", [list])
        })
    });
    p.vote_for(&reply, true);
    assert!(names(&reply), "the list as it is now");
    p.silent();
}

/// Its own key says that the failure is of other content.
#[test]
#[ignore = "requires paired Node executables"]
fn an_own_key_that_moves_beside_a_failure_withholds_it() {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    run(&p.f, &p.id, FAIL);
    let own = |sql: &'static str| {
        let wt =
            squeal_store::layout::worktree_id_of_real_path(p.f.settings.root.to_str().unwrap());
        p.sql(move |tx| tx.execute(sql, [&wt]));
    };
    p.compared();
    let held = p.calls() + 1;
    let (reply, _) = p.run_in(HOLDS, &after_a_tool(false), &[held], |_| {
        own("UPDATE main.test_file_keys SET key='x'||key WHERE worktree_id=?");
    });
    assert_eq!(reply.ok().and_then(news), None);
    own("UPDATE main.test_file_keys SET key=substr(key,2) WHERE worktree_id=?");
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    p.silent();
}

/// 032-577: each hook writes that its session was there. That is no reason for
/// the next one to read every recorded result again.
#[test]
#[ignore = "requires paired Node executables"]
fn a_second_hook_with_nothing_changed_rebuilds_nothing() {
    use crate::test_news::cache::BUILT;
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    // What it told is in the store now.
    assert!(news(p.batch()).is_none());
    BUILT.take();
    for _ in 0..3 {
        assert!(news(p.batch()).is_none());
    }
    assert_eq!(BUILT.take(), 0);
    run(&p.f, &p.id, FAIL);
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    assert_ne!(BUILT.take(), 0);
}

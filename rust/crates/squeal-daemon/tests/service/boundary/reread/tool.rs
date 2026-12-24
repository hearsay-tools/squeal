//! 032-571: a peer that lists the shared files under another key does not
//! cost a tool hook its news, each time the peer publishes.
use super::*;

/// After the projection, and before the last comparison.
const HELD: [usize; 2] = [3, 4];

impl Pair {
    /// The hook's text, its report, and the git calls it made.
    fn tool(&self, held: &[usize], during: impl FnMut(usize)) -> (Reply, usize) {
        // A held call makes a comparison look slow, and the next hook would
        // then compare once.
        self.compared();
        let before = self.calls();
        let held: Vec<_> = held.iter().map(|n| before + n).collect();
        let (mut during, mut ran) = (during, 0);
        let (reply, took) = self.run(&after_a_tool(false), &held, |n| {
            ran += 1;
            during(n - before)
        });
        assert_eq!(ran, held.len());
        let reply = reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}"));
        (reply, self.calls() - before)
    }

    fn vote_for(&self, reply: &Reply, delivered: bool) {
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
    assert_eq!(calls, READ, "one read");
    // The peer is back at the shared key before the next hook.
    p.publish(0);
    let (reply, calls) = p.tool(&HELD, |n| p.publish(n + 4));
    p.vote_for(&reply, true);
    assert!(news(reply).unwrap().contains("FAIL -> PASS"));
    assert_eq!(calls, READ, "one read");
    p.silent();
}

/// It saw a name that this worktree's key does not have.
#[test]
#[ignore = "requires paired Node executables"]
fn a_walk_with_new_paths_under_the_same_key_is_read_again() {
    let p = Pair::new();
    fixed(&p);
    let (reply, calls) = p.tool(&[3], |_| {
        p.sql(|tx| {
            tx.execute(
                "UPDATE test_files SET closure_paths=json_insert(closure_paths,'$[#]','new.mjs')",
                [],
            )
        })
    });
    p.vote_for(&reply, true);
    assert!(news(reply).unwrap().contains("FAIL -> PASS"));
    assert_eq!(calls, 2 * READ);
    p.silent();
}

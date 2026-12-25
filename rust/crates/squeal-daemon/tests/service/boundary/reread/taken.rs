//! 032-649: the fix that a hook tells comes from the peer, without a run here.
use super::*;

const STATUS: fn(PathBuf, String) -> Request = |root, registration| Request::Refresh {
    root,
    registration,
    files: true,
};

/// A told failure here. The peer has run its fix.
fn fixed_there() -> Pair {
    let p = Pair::new();
    let hook = p.start();
    let (report, _) = told(call(&p.f, &p.id, hook.clone()).unwrap());
    vote(&p.f, &p.id, &hook, report, true);
    run(&p.f, &p.id, FAIL);
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    fs::write(p.peer.join("x.test.mjs"), FIX).unwrap();
    let request = STATUS(p.peer.clone(), p.peer_id.clone());
    p.f.service.dispatch(request, end()).unwrap();
    p.settled(&p.peer, &p.peer_id);
    p
}

const FIX: &str = "import test from 'node:test';test('works',()=>{});// fixed";

impl Pair {
    fn take_over(&self) {
        let root = &self.f.settings.root;
        let before = self.own_runs();
        fs::write(root.join("x.test.mjs"), FIX).unwrap();
        let request = STATUS(root.clone(), self.id.clone());
        self.f.service.dispatch(request, end()).unwrap();
        self.settled(root, &self.id);
        assert_eq!(self.own_runs(), before);
    }

    fn own_runs(&self) -> i64 {
        let root = self.f.settings.root.to_str().unwrap();
        let wt = squeal_store::layout::worktree_id_of_real_path(root);
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            let sql = "SELECT count(*) FROM runs WHERE worktree_id=?";
            tx.query_row(sql, [&wt], |r| r.get(0))
        })
        .unwrap()
    }
}

/// Exactly one of the replies tells it, with whose run it was.
fn once(p: &Pair, replies: Vec<Option<String>>) {
    let told: Vec<_> = replies.into_iter().flatten().collect();
    let fixes: Vec<_> = told.iter().filter(|t| t.contains("FAIL -> PASS")).collect();
    assert_eq!(fixes.len(), 1, "{told:?}");
    assert!(fixes[0].contains("inherited from"), "{told:?}");
    p.silent();
}

/// At each of the hook's looks at the tree.
#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_taken_over_while_a_hook_reads_is_told_once() {
    for held in 1..=READ {
        let p = fixed_there();
        p.compared();
        let hook = after_a_tool(false);
        let n = p.calls() + held;
        let mut ran = false;
        let (reply, _) = p.run(&hook, &[n], |_| {
            // The listing asks the same git, which holds this call only.
            p.take_over();
            ran = true;
        });
        if let Ok(reply) = &reply
            && matches!(
                reply,
                Reply::Answer {
                    report: Some(_),
                    ..
                }
            )
        {
            p.vote_for(reply, true);
        }
        let first = reply.ok().and_then(news);
        if !ran {
            p.take_over();
        }
        once(&p, vec![first, news(p.batch())]);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_waiting_stop_and_the_hooks_beside_it_tell_a_taken_over_fix_once() {
    let p = fixed_there();
    let stop = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::Stop {
            active: false,
            guarded: false,
        },
    );
    let (reply, ()) = thread::scope(|scope| {
        let waits = scope.spawn(|| call(&p.f, &p.id, stop.clone()));
        p.take_over();
        (waits.join().unwrap(), ())
    });
    if let Ok(
        reply @ Reply::Answer {
            report: Some(r), ..
        },
    ) = &reply
    {
        let _ = reply;
        vote(&p.f, &p.id, &stop, r.clone(), true);
    }
    once(&p, vec![reply.ok().and_then(news), news(p.batch())]);
}

/// 032-655: the file has the bytes again that it passed with here.
impl Pair {
    fn undo(&self) {
        let root = &self.f.settings.root;
        let before = self.own_runs();
        fs::write(root.join("x.test.mjs"), PASS).unwrap();
        let request = STATUS(root.clone(), self.id.clone());
        self.f.service.dispatch(request, end()).unwrap();
        self.settled(root, &self.id);
        assert_eq!(self.own_runs(), before);
    }
}

/// The peer moves on, so that only the own rows are left.
fn broken_here() -> Pair {
    let p = fixed_there();
    fs::write(p.peer.join("x.test.mjs"), format!("{PASS}//elsewhere")).unwrap();
    let request = STATUS(p.peer.clone(), p.peer_id.clone());
    p.f.service.dispatch(request, end()).unwrap();
    p.settled(&p.peer, &p.peer_id);
    p
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_undo_while_a_hook_or_a_stop_reads_is_told_once() {
    let stop = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::Stop {
            active: false,
            guarded: false,
        },
    );
    for hook in [after_a_tool(false), stop] {
        for held in 1..=READ {
            let p = broken_here();
            p.compared();
            let n = p.calls() + held;
            let mut ran = false;
            let (reply, _) = p.run(&hook, &[n], |_| {
                p.undo();
                ran = true;
            });
            if let Ok(Reply::Answer {
                report: Some(r), ..
            }) = &reply
            {
                vote(&p.f, &p.id, &hook, r.clone(), true);
            }
            let first = reply.ok().and_then(news);
            if !ran {
                p.undo();
            }
            let told = [first, news(p.batch())];
            let fixes = told.iter().flatten().filter(|t| t.contains("FAIL -> PASS"));
            assert_eq!(fixes.count(), 1, "{told:?}");
            p.silent();
        }
    }
}

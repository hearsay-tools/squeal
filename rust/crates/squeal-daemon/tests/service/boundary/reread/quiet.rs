//! 032-577: a tool hook with nothing to tell asks the store and no one else,
//! and what it could not know yet is told by the next hook.
use super::*;
use crate::test_news::cache::{DECODING, FETCHED};
use std::sync::{Arc, Mutex};

#[path = "late.rs"]
mod late;

impl Pair {
    fn asked(&self, edited: bool) -> (Option<String>, usize) {
        let hook = event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::PostToolBatch { edited },
        );
        let before = self.calls();
        let (reply, took) = self.run(&hook, &[], |_| ());
        let reply = reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}"));
        if let Reply::Answer {
            report: Some(r), ..
        } = &reply
        {
            vote(&self.f, &self.id, &hook, r.clone(), true);
        }
        (news(reply), self.calls() - before)
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_with_nothing_to_tell_looks_at_no_file_and_counts_nothing() {
    use crate::{context::STATUS_QUERIES, test_news::cache::BUILT};
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    for edited in [false, true, false] {
        assert_eq!(p.asked(edited), (None, 0), "edited: {edited}");
    }
    STATUS_QUERIES.take();
    BUILT.take();
    assert!(news(p.batch()).is_none());
    assert_eq!((STATUS_QUERIES.take(), BUILT.take()), (0, 0));
    run(&p.f, &p.id, &again());
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    p.silent();
}

/// An edit that the engine reads after the hook of that edit. Only a hook
/// after an edit says that no test reads the file.
#[test]
#[ignore = "requires paired Node executables"]
fn a_file_that_no_test_reads_is_named_by_the_hook_after_its_edit_is_known() {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    let write = |name: &str| p.edit(name, "export default 1;");
    assert_eq!(p.asked(true).0, None);
    write("other.mjs");
    let told = p.asked(false).0.unwrap();
    assert!(told.contains("No result for other.mjs"), "{told}");
    assert_eq!(p.asked(false).0, None);
    // Without an edit of this agent it is not asked, as before.
    write("third.mjs");
    assert_eq!(p.asked(false).0, None);
    let told = p.asked(true).0.unwrap();
    assert!(told.contains("No result for third.mjs"), "{told}");
    p.silent();
}

/// A failure at a state without a result: `FAIL` itself has run (032-655).
pub(super) fn again() -> String {
    format!("{FAIL}\n// again")
}

impl Pair {
    /// A Stop within a hook's time, on this thread, and its vote.
    fn ends(&self) -> Result<Option<String>, Refusal> {
        let at_end = Event::Stop {
            active: false,
            guarded: false,
        };
        let hook = event(Harness::ClaudeCode, "main", None, at_end);
        let request = Request::Hook {
            registration: self.id.clone(),
            root: self.f.settings.root.clone(),
            hook: hook.clone(),
        };
        let reply = self.f.service.dispatch(request, Instant::now() + BUDGET)?;
        let Reply::Answer { answer, report, .. } = Reply::decode(&reply).unwrap() else {
            panic!("expected an answer")
        };
        if let Some(report) = report {
            vote(&self.f, &self.id, &hook, report, true);
        }
        Ok(match answer {
            Answer::Context(text) | Answer::Block(text) => Some(text.as_str().unwrap().into()),
            _ => None,
        })
    }

    /// The engine knows of this edit, and nothing has run it yet.
    fn edit(&self, name: &str, text: &str) {
        fs::write(self.f.settings.root.join(name), text).unwrap();
        let request = Request::Refresh {
            root: self.f.settings.root.clone(),
            registration: self.id.clone(),
            files: true,
        };
        self.f.service.dispatch(request, end()).unwrap();
    }

    /// `during` runs in the decode that a quiet hook starts here, after an
    /// edit. The edited test fails, but it has no result before `lands`. A
    /// result does not make this decode worthless, an edit would.
    fn decoding(during: impl FnOnce() + Send + 'static) -> Self {
        let p = Self::new();
        fixed(&p);
        assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
        let held = p.file(".run");
        fs::write(&held, "").unwrap();
        let held = if late::SECOND.get() {
            format!(
                "import {{existsSync,appendFileSync,readFileSync}} from 'node:fs';\
                 appendFileSync({held:?}+'.n','x');const n=readFileSync({held:?}+'.n').length;\
                 while(existsSync({held:?}+(n>1?'.2':'')))await new Promise(r=>setTimeout(r,5));"
            )
        } else {
            format!(
                "import {{existsSync}} from 'node:fs';\
                 while(existsSync({held:?}))await new Promise(r=>setTimeout(r,5));"
            )
        };
        p.edit("x.test.mjs", &(held + FAIL));
        // Its run follows all writes of this edit.
        wait(|| {
            let request = Request::Status {
                root: p.f.settings.root.clone(),
                registration: p.id.clone(),
                files: true,
            };
            let v = p.f.service.dispatch(request, end()).unwrap();
            v["observation"]["running"].as_bool() == Some(true)
        });
        // A decode whose snapshot meets a write at each of its three tries does
        // not begin, 1 of 1,063 (the hook's own contact comes some 0.8 ms after
        // its start, 032-624). Then the next quiet hook starts one.
        let during = Arc::new(Mutex::new(Some(during)));
        for _ in 0..3 {
            let (reached, reaches) = std::sync::mpsc::channel();
            let during = during.clone();
            DECODING.set(Some(Box::new(move || {
                reached.send(()).unwrap();
                let during = during.lock().unwrap().take().unwrap();
                during();
            })));
            assert!(news(p.batch()).is_none());
            if reaches.recv().is_ok() {
                return p;
            }
        }
        panic!("no quiet hook began a decode")
    }

    /// Ends the held run, on any thread, and waits for its failure.
    fn lands(&self) -> impl FnOnce() + 'static {
        let (held, scratch) = (self.file(".run"), self.f.service.scratch.clone());
        let root = self.f.settings.root.to_str().unwrap();
        let wt = squeal_store::layout::worktree_id_of_real_path(root);
        move || {
            fs::remove_file(held).unwrap();
            let sql = "SELECT 1 FROM known_states WHERE worktree_id=? AND outcome='fail'";
            wait(|| {
                writer::snapshot(&scratch, StoreKind::Main, |tx| {
                    tx.prepare(sql)?.exists([&wt])
                })
                .unwrap()
            });
        }
    }
}

/// The first quiet hook after an edit is listed leaves the results decoded.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_after_a_quiet_hook_decodes_no_result() {
    let p = Pair::decoding(|| ());
    FETCHED.take();
    assert_eq!(p.ends(), Ok(None));
    assert_eq!(FETCHED.take(), 0);
}

/// Runs `then` before look `n` of the next hook of this thread at the disk.
fn before_look(n: usize, then: impl FnOnce() + 'static) {
    BEFORE_FRESH.set(Some(Box::new(move || match n {
        1 => then(),
        _ => before_look(n - 1, then),
    })));
}

/// The result of the edited file lands after the decode: before the Stop (0),
/// or before one of its two looks, for news and to end the turn. The Stop reads
/// that one file again. The hook that waits tells what came after the news.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_that_lands_before_or_in_a_stop_is_told_once() {
    for look in 0..=2 {
        let p = Pair::decoding(|| ());
        FETCHED.take();
        match look {
            0 => {
                p.lands()();
                // A new failure runs once more, and that result is read as well.
                landed(&p.f, &p.id, "x.test.mjs", FAIL);
            }
            _ => before_look(look, p.lands()),
        }
        let told = p.ends().unwrap();
        assert!(BEFORE_FRESH.take().is_none(), "no look {look}");
        // Each of the two results can come between two reads of a slow Stop.
        let read = FETCHED.take();
        let most = if look == 0 { 1 } else { 2 };
        assert!((1..=most).contains(&read), "{look}: {read}, {told:?}");
        let waits = Event::Wait { timeout_ms: 60_000 };
        let waits = event(Harness::ClaudeCode, "main", None, waits);
        let by = end();
        let mut reply = call(&p.f, &p.id, waits.clone()).unwrap();
        // It tells nothing before the second run of the failure has ended.
        while look == 2
            && let Reply::Pending { wait, retry_ms } = reply
        {
            assert!(Instant::now() < by, "the wait never told it");
            thread::sleep(Duration::from_millis(retry_ms.into()));
            let action = Action::Poll(wait);
            reply = call(
                &p.f,
                &p.id,
                Hook {
                    action,
                    ..waits.clone()
                },
            )
            .unwrap();
        }
        let woken = match reply {
            Reply::Answer {
                report: Some(report),
                answer: Answer::Wake(text),
                ..
            } => {
                vote(&p.f, &p.id, &waits, report, true);
                Some(text.as_str().unwrap().to_owned())
            }
            Reply::Pending { .. } => None,
            _ => panic!("expected a wake or a wait"),
        };
        let failures =
            |text: Option<String>| text.map_or(0, |text| text.matches("PASS -> FAIL").count());
        let by = (failures(told), failures(woken));
        assert_eq!(by, if look < 2 { (1, 0) } else { (0, 1) }, "{look}");
        p.silent();
    }
}

/// A decode that never ends costs that Stop its answer, and no news. A writer
/// that rests forgets the decode: where the result took over a second to come,
/// the Stop reads for itself and tells it. It is told once, by one of the two.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_that_a_decode_holds_to_its_end_leaves_its_news_to_the_next_hook() {
    let (go, gone) = std::sync::mpsc::channel::<()>();
    let p = Pair::decoding(move || _ = gone.recv());
    p.lands()();
    let told = match p.ends() {
        Ok(text) => Some(text.expect("the Stop answered without the failure")),
        // No tool hook waits for it.
        Err(_) => news(p.batch()),
    };
    assert_eq!(told.unwrap().matches("PASS -> FAIL").count(), 1);
    p.silent();
    drop(go);
}

/// A failure that is recorded while the decode runs is told by the Stop, once,
/// also where the decode fails: the Stop then reads for itself, in its time.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_tells_what_came_beside_the_decode() {
    for fails in [false, true] {
        let (go, gone) = std::sync::mpsc::channel::<()>();
        let p = Pair::decoding(move || {
            gone.recv().unwrap();
            // The Stop has come meanwhile.
            thread::sleep(Duration::from_millis(200));
            assert!(!fails, "on purpose");
        });
        p.lands()();
        go.send(()).unwrap();
        let told = p.ends().unwrap().expect("a failure");
        assert_eq!(told.matches("PASS -> FAIL").count(), 1, "{told}");
        p.silent();
    }
}

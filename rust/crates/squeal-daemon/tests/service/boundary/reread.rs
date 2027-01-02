//! 032-521: a peer worktree publishes while a session start reads. The peer
//! is a second registration of the same service. The only seam is the
//! target's configured git: it holds the numbered calls the test names, so
//! the peer publishes between a read's projection and its last comparison.
use super::*;
use crate::{hook_read::BEFORE_FRESH, registration::BEFORE_CONFIRM};
use std::{os::unix::fs::PermissionsExt, path::PathBuf, sync::mpsc};

#[path = "reread/ahead.rs"]
mod ahead;
#[path = "reread/asleep.rs"]
mod asleep;
#[path = "reread/before.rs"]
mod before;
#[path = "reread/lost.rs"]
mod lost;
#[path = "reread/once.rs"]
mod once;
#[path = "reread/quiet.rs"]
pub(super) mod quiet;
#[path = "reread/started.rs"]
mod started;
#[path = "reread/stop.rs"]
mod stop;
#[path = "reread/taken.rs"]
mod taken;
#[path = "reread/tool.rs"]
mod tool;
#[path = "reread/words.rs"]
mod words;

pub(super) const GIT: &str = r#"#!/bin/sh
umask 077
while [ -e "$0.stuck" ]; do /bin/sleep 0.01; done
case "$*" in *get-regexp*) ;; *) # the settings are one small file (032-1422)
    if [ -e "$0.slow" ]; then /bin/sleep 0.15; fi
    if [ -e "$0.crawl" ]; then /bin/sleep 0.9; fi
    if [ -e "$0.slower" ]; then /bin/sleep 0.35; fi
esac
if [ -e "$0.armed" ]; then
    echo call >> "$0.calls"
    n=$(($(/usr/bin/wc -l < "$0.calls")))
    if [ -e "$0.hold.$n" ] ; then
        : > "$0.held.$n"
        while [ ! -e "$0.go.$n" ]; do /bin/sleep 0.002; done
    fi
fi
exec /usr/bin/git "$@"
"#;

struct Pair {
    f: Fixture,
    id: String,
    git: PathBuf,
    peer: PathBuf,
    peer_id: String,
}

impl Pair {
    fn new() -> Self {
        Self::with(true)
    }

    fn with(code: bool) -> Self {
        let (f, id) = live_as(code, |s| {
            s.git = s.root.parent().unwrap().join("git");
            fs::write(&s.git, GIT).unwrap();
            fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
        });
        let git = f.settings.git.clone();
        let root = &f.settings.root;
        repo::git(root, &["worktree", "add", "-q", "--detach", "../peer"]);
        let peer = root.parent().unwrap().join("peer");
        for name in ["squeal.config.json", "x.test.mjs"] {
            fs::copy(root.join(name), peer.join(name)).unwrap();
        }
        fs::create_dir(peer.join("node_modules")).unwrap();
        let mut s = f.settings.clone();
        s.git = "/usr/bin/git".into();
        s.root = peer.clone();
        let reply = f.service.register(s, None, end()).unwrap();
        let peer_id = reply["registration"].as_str().unwrap().into();
        let pair = Self {
            f,
            id,
            git,
            peer,
            peer_id,
        };
        // Both settled, the target the last to publish its own paths.
        for (root, id) in [
            (&pair.peer, &pair.peer_id),
            (&pair.f.settings.root, &pair.id),
        ] {
            pair.settled(root, id);
        }
        pair
    }

    fn settled(&self, root: &std::path::Path, id: &str) {
        wait(|| {
            let request = Request::Status {
                root: root.into(),
                registration: id.into(),
                files: true,
            };
            let v = self.f.service.dispatch(request, end()).unwrap();
            v["observation"]["ready"].as_bool() == Some(true)
                && v["observation"]["running"].as_bool() == Some(false)
                && v["files"][0]["current"].as_bool() == Some(true)
                && looked_again(&v)
        });
    }

    /// It writes no list of inputs after this.
    fn retire_peer(&self) {
        let peer = Request::Unregister {
            root: self.peer.clone(),
            registration: self.peer_id.clone(),
        };
        self.f.service.dispatch(peer, end()).unwrap();
    }

    /// The peer's edit moves its own key and republishes the shared paths.
    /// Neither the target's file, key nor revision moves.
    fn publish(&self, n: usize) {
        let before = self.published();
        fs::write(
            self.peer.join("x.test.mjs"),
            if n == 0 {
                PASS.into()
            } else {
                format!("{PASS}//{n}")
            },
        )
        .unwrap();
        self.f
            .service
            .dispatch(
                Request::Refresh {
                    root: self.peer.clone(),
                    registration: self.peer_id.clone(),
                    files: true,
                    rest: false,
                },
                end(),
            )
            .unwrap();
        crate::poll::until(end(), 2, || self.published() != before);
    }

    fn published(&self) -> (String, String, i64) {
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(
                "SELECT t.updated_by,k.key,t.updated_at FROM test_files t JOIN test_file_keys k
                 ON k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
        })
        .unwrap()
    }

    /// The checked open's debt, and the start that collects it.
    fn start(&self) -> Hook {
        let source = Some(squeal_json::JsString::from("startup"));
        let origin = Origin::Start {
            source: source.clone(),
        };
        let g = lifecycle(&self.f, Harness::ClaudeCode, "main", origin);
        event(
            Harness::ClaudeCode,
            "main",
            Some(g),
            Event::Start { source },
        )
    }

    /// One start under the shipping 1,800 ms. While its git call `n` is held,
    /// `during(n)` runs, for every `n` in `held`.
    fn run(
        &self,
        hook: &Hook,
        held: &[usize],
        during: impl FnMut(usize),
    ) -> (Result<Reply, Refusal>, Duration) {
        self.run_in(BUDGET, hook, held, during)
    }

    fn run_in(
        &self,
        budget: Duration,
        hook: &Hook,
        held: &[usize],
        mut during: impl FnMut(usize),
    ) -> (Result<Reply, Refusal>, Duration) {
        for n in held {
            fs::write(self.file(&format!(".hold.{n}")), "").unwrap();
        }
        fs::write(self.file(".armed"), "").unwrap();
        let request = Request::Hook {
            registration: self.id.clone(),
            root: self.f.settings.root.clone(),
            hook: Hook::decode(&hook.encode().unwrap()).unwrap(),
        };
        let result = thread::scope(|scope| {
            let began = Instant::now();
            let start = scope.spawn(move || {
                let reply = self.f.service.dispatch(request, began + budget);
                (reply.map(|v| Reply::decode(&v).unwrap()), began.elapsed())
            });
            for n in held {
                let reached = self.file(&format!(".held.{n}"));
                crate::poll::until(end(), 2, || reached.exists() || start.is_finished());
                if reached.exists() {
                    during(*n);
                }
                fs::write(self.file(&format!(".go.{n}")), "").unwrap();
            }
            start.join().unwrap()
        });
        fs::remove_file(self.file(".armed")).unwrap();
        result
    }

    fn undelivered(&self, hook: &Hook, reply: &Reply) {
        if let Reply::Answer {
            report: Some(r), ..
        } = reply
        {
            vote(&self.f, &self.id, hook, r.clone(), false);
        }
    }

    /// `run` on this thread, whose seams the hook then meets.
    fn here(&self, hook: &Hook) -> Result<Reply, Refusal> {
        let request = Request::Hook {
            registration: self.id.clone(),
            root: self.f.settings.root.clone(),
            hook: hook.clone(),
        };
        let reply = self.f.service.dispatch(request, Instant::now() + BUDGET);
        reply.map(|v| Reply::decode(&v).unwrap())
    }

    fn batch(&self) -> Reply {
        self.after_tool(false)
    }

    /// On this thread, so what it counts can be read.
    fn after_tool(&self, edited: bool) -> Reply {
        let hook = event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::PostToolBatch { edited },
        );
        let reply = call(&self.f, &self.id, hook.clone()).unwrap();
        if let Reply::Answer {
            report: Some(r), ..
        } = &reply
        {
            vote(&self.f, &self.id, &hook, r.clone(), true);
        }
        reply
    }

    /// Measures one comparison, as any earlier hook has.
    fn compared(&self) {
        let mut registry = self.f.service.registry.lock().unwrap();
        let active = registry.active(&self.f.settings.root, &self.id, end());
        let handle = active.unwrap().handle.clone();
        drop(registry);
        handle.fresh(end()).unwrap();
    }

    fn silent(&self) {
        assert_eq!(owed(&self.f, "main"), None);
        for _ in 0..2 {
            let Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            } = self.batch()
            else {
                panic!("told again")
            };
        }
    }

    fn sql(
        &self,
        change: impl Fn(&rusqlite::Transaction<'_>) -> rusqlite::Result<usize> + Send + 'static,
    ) {
        let wt =
            squeal_store::layout::worktree_id_of_real_path(self.f.settings.root.to_str().unwrap());
        let writer = self.f.writers.as_ref().unwrap().writer(StoreKind::Main);
        let job = Job::new(wt, Priority::Edit, move |tx| {
            assert_eq!(change(tx)?, 1);
            Ok(())
        });
        let mut ticket = writer.submit(job).unwrap();
        wait(|| match ticket.poll() {
            None => false,
            Some(writer::Completion::Committed(())) => true,
            Some(_) => panic!("fixture write"),
        });
    }

    fn file(&self, suffix: &str) -> PathBuf {
        let mut path = self.git.clone().into_os_string();
        path.push(suffix);
        path.into()
    }

    fn calls(&self) -> usize {
        fs::read_to_string(self.file(".calls")).map_or(0, |s| s.lines().count())
    }
}

const BUDGET: Duration = Duration::from_millis(1800);
/// Git calls of one read: its publication's comparison, then its recheck, each
/// with the settings, the status and the ignored names (032-1422). A
/// tool or prompt hook without an edit makes the second only (032-691), and so
/// does the first read of a start (032-1018).
const READ: usize = 6;
const FIRST: usize = READ / 2;
/// More than fit into `BUDGET`.
const READS: usize = 64;
const CONFIRMED: &str = "all 1 test file is current (run on the files as they are now).";
const RECORDED: &str = "Recorded at revision 0; workspace not confirmed.";

/// The whole startup message, header and primer, with its report.
#[track_caller]
fn told(reply: Reply) -> (ReportId, String) {
    let Reply::Answer {
        report: Some(r),
        answer: Answer::Context(text),
        ..
    } = reply
    else {
        panic!("expected the startup message")
    };
    let text = text.as_str().unwrap().to_owned();
    for part in ["SQUEAL · registered at revision 0\n", header::OPENING] {
        assert_eq!(text.matches(part).count(), 1, "{text}");
    }
    (r, text)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_quiet_start_reads_once() {
    let p = Pair::new();
    let hook = p.start();
    let (reply, _) = p.run(&hook, &[], |_| ());
    let (report, text) = told(reply.unwrap());
    assert!(text.contains(CONFIRMED), "{text}");
    assert_eq!(p.calls(), FIRST);
    vote(&p.f, &p.id, &hook, report, true);
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_peer_publishing_during_the_read_costs_a_second_read_not_the_message() {
    let p = Pair::new();
    let hook = p.start();
    let (reply, took) = p.run(&hook, &[1], |n| p.publish(n));
    let (report, text) = told(reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}")));
    // The peer's paths no longer vouch for the saved seed. The first read
    // could still claim the current files; this text cannot be that one.
    assert!(
        text.contains(RECORDED) && !text.contains(CONFIRMED),
        "{text}"
    );
    assert_eq!(p.calls(), FIRST + READ);
    assert!(took < BUDGET, "{took:?}");
    vote(&p.f, &p.id, &hook, report, true);
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_peer_publishing_during_every_read_leaves_one_message_for_the_first_batch() {
    let p = Pair::new();
    let hook = p.start();
    // More reads than the time allows on any computer: a hook that gets past
    // the last one answers, and rightly (032-1399).
    let held: Vec<usize> = (0..READS).map(|n| 1 + READ * n).collect();
    let mut published = 0;
    // Its key leaves the target's and returns, so every recheck sees a move.
    let (reply, took) = p.run(&hook, &held, |n| {
        published += 1;
        p.publish(if n % (2 * READ) == 1 { n } else { 0 })
    });
    assert!(reply.is_err(), "{published} publications in {took:?}");
    assert!(took < BUDGET + Duration::from_millis(50), "{took:?}");
    assert!((2..READS).contains(&published), "{published} in {took:?}");
    assert!(p.calls() <= FIRST + published * READ, "{}", p.calls());
    assert_eq!(owed(&p.f, "main"), Some(true));
    told(p.batch());
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_side_line_that_lands_during_the_read_is_in_the_message() {
    let p = Pair::new();
    let hook = p.start();
    let (reply, _) = p.run(&hook, &[1], |_| {
        p.sql(|tx| {
            tx.execute(
                r#"UPDATE meta SET value='[["new code",null,false],null]' WHERE key LIKE 'dev.lifecycle-lines:%'"#,
                [],
            )
        })
    });
    let (report, text) = told(reply.unwrap());
    assert!(
        text.contains(CONFIRMED) && text.contains("new code"),
        "{text}"
    );
    assert_eq!(p.calls(), FIRST + READ);
    vote(&p.f, &p.id, &hook, report, true);
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn results_that_catch_up_with_the_publication_are_read_again() {
    let p = Pair::new();
    let hook = p.start();
    let root = p.f.settings.root.to_str().unwrap();
    let wt = squeal_store::layout::worktree_id_of_real_path(root);
    let set = |outcome: &'static str| {
        let wt = wt.clone();
        p.sql(move |tx| {
            tx.execute(
                "UPDATE main.known_states SET outcome=?2 WHERE worktree_id=?1 AND check_id=
                 (SELECT min(check_id) FROM known_states WHERE worktree_id=?1)",
                [wt.as_str(), outcome],
            )
        })
    };
    set("fail");
    // The first read ends at its projection, without a call, and the second
    // at its own, one comparison in.
    let (reply, _) = p.run(&hook, &[FIRST + 1], |_| set("pass"));
    let (_, text) = told(reply.unwrap());
    // The rewrite moved the states marker, so the seed is not confirmed.
    assert!(text.contains(RECORDED), "{text}");
    assert_eq!(p.calls(), READ / 2 + READ);
}

/// The comparison after the read is the only proof of a start. What it finds
/// ends the claim, and the start still speaks, also where git is slow.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_between_the_read_and_its_comparison_is_not_told_as_current() {
    for slow in [false, true] {
        let p = Pair::new();
        let hook = p.start();
        if slow {
            fs::write(p.file(".slow"), "").unwrap();
        }
        let test = p.f.settings.root.join("x.test.mjs");
        let (reply, took) = p.run(&hook, &[1], |_| fs::write(&test, FAIL).unwrap());
        let (_, text) = told(reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}")));
        assert!(!text.contains(CONFIRMED), "{text}");
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn another_turn_ends_the_start_even_when_the_evidence_moved() {
    let p = Pair::new();
    let request = Request::Hook {
        registration: p.id.clone(),
        root: p.f.settings.root.clone(),
        hook: p.start(),
    };
    let (looks, look) = mpsc::channel();
    let (go, gone) = mpsc::channel();
    let looked_again = thread::scope(|scope| {
        let start = scope.spawn(|| {
            BEFORE_CONFIRM.set(Some(Box::new(move || {
                BEFORE_CONFIRM.set(Some(Box::new(|| ())));
                BEFORE_FRESH.set(Some(Box::new(|| ())));
                looks.send(()).unwrap();
                gone.recv().unwrap();
            })));
            // Not the time of a hook: a slow machine has none for two reads.
            assert!(p.f.service.dispatch(request, end()).is_err());
            assert!(BEFORE_FRESH.take().is_none(), "no second read");
            BEFORE_CONFIRM.take().is_none()
        });
        look.recv().unwrap();
        p.publish(3);
        let root = p.f.settings.root.to_str().unwrap();
        let wt = squeal_store::layout::worktree_id_of_real_path(root);
        let key = Key::new(&wt, "s", "main").unwrap();
        p.sql(move |tx| key.resolve(tx)?.unwrap().advance_turn(tx).map(|_| 1));
        go.send(()).unwrap();
        start.join().unwrap()
    });
    assert!(!looked_again, "the second read ends at its projection");
    assert_eq!(owed(&p.f, "main"), Some(true));
}

/// A comparison takes 0.5 s in a repository of 12,000 files, and the read of
/// its 46,000 checks as long or longer. With a comparison before the read and
/// one after it no hook could tell a fix before its deadline (032-549). Slower
/// than 0.8 s it might not end after the read, and is asked before it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_tool_hook_compares_once_unless_that_takes_long() {
    compares_once(FAIL, "PASS -> FAIL", READ);
    // A fix alone the hook of an edit proves by itself (032-640), and then it
    // asks the engine whether that is more than recorded (032-926).
    compares_once(PASS, "FAIL -> PASS", READ / 2);
}

/// The store has one list of inputs for a test file, of the worktree that wrote
/// it last. That of a peer at another key proves nothing here, so the hook of
/// an edit reads with the engine, as with any other news.
#[test]
#[ignore = "requires paired Node executables"]
fn the_hook_of_an_edit_asks_once_a_peer_has_written_the_inputs() {
    for (written, calls) in [(false, READ / 2), (true, READ)] {
        let p = Pair::new();
        fixed(&p);
        p.settled(&p.f.settings.root, &p.id);
        if written {
            p.publish(7);
            let root = p.f.settings.root.to_str().unwrap();
            let own = squeal_store::layout::worktree_id_of_real_path(root);
            assert_ne!(p.published().0, own);
        } else {
            p.retire_peer();
        }
        begins_an_edit(&p.f, &p.id, None);
        let before = p.calls();
        let (reply, _) = p.run(&after_a_tool(true), &[], |_| ());
        assert_eq!(p.calls() - before, calls);
        assert!(news(reply.unwrap()).unwrap().contains("FAIL -> PASS"));
    }
}

/// With one kind of news that is owed all the time. `edited`: the calls of a
/// hook after an edit.
fn compares_once(test: &str, owed: &str, edited: usize) {
    let p = Pair::new();
    p.retire_peer();
    fixed(&p);
    if test != PASS {
        assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
        // A state that has not run, as in `fixed` (032-655).
        run(&p.f, &p.id, &format!("{test}// again"));
        p.settled(&p.f.settings.root, &p.id);
    }
    let count = |edited| {
        // It would tell a failure itself.
        if edited && test == PASS {
            begins_an_edit(&p.f, &p.id, None);
        }
        let before = p.calls();
        let hook = after_a_tool(edited);
        let (reply, _) = p.run(&hook, &[], |_| ());
        let (calls, reply) = (p.calls() - before, reply.unwrap());
        // Not delivered, so the next hook owes it again.
        if let Reply::Answer {
            report: Some(r), ..
        } = &reply
        {
            vote(&p.f, &p.id, &hook, r.clone(), false);
        }
        let told = news(reply).unwrap();
        assert!(told.contains(owed), "{told}");
        calls
    };
    fs::write(p.file(".slow"), "").unwrap();
    for _ in 0..2 {
        assert_eq!(count(false), READ / 2);
    }
    // An edit is found before the read, not after it.
    assert_eq!(count(true), edited);
    // A hook that told a fix alone leaves its edit to the next ones.
    if edited != READ {
        return;
    }
    // Two calls of 0.45 s are one comparison of more than 0.8 s.
    fs::write(p.file(".slower"), "").unwrap();
    p.compared();
    fs::remove_file(p.file(".slower")).unwrap();
    fs::remove_file(p.file(".slow")).unwrap();
    assert_eq!(count(false), READ);
    assert_eq!(count(false), READ / 2);
}

/// What the read did not see, the one comparison after it does.
#[test]
#[ignore = "requires paired Node executables"]
fn a_change_before_the_one_comparison_withholds_the_fix() {
    for install in [false, true] {
        let p = Pair::new();
        let root = p.f.settings.root.clone();
        let manifest = root.join("node_modules/pkg/package.json");
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::create_dir(root.join("node_modules/pkg")).unwrap();
        fs::write(&manifest, r#"{"name":"pkg","version":"1.0.0"}"#).unwrap();
        // The install is read from the manifests when its lock is no use.
        fs::write(root.join("node_modules/.package-lock.json"), "not JSON").unwrap();
        run(&p.f, &p.id, PASS);
        p.settled(&root, &p.id);
        fixed(&p);
        fs::write(p.file(".slow"), "").unwrap();
        p.compared();
        let file = root.join("x.test.mjs");
        BEFORE_FRESH.set(Some(Box::new(move || {
            if install {
                fs::write(manifest, r#"{"name":"pkg","version":"2.0.0"}"#).unwrap();
            } else {
                fs::write(file, format!("{PASS}//newer")).unwrap();
            }
        })));
        let reply = call(&p.f, &p.id, after_a_tool(false));
        assert!(BEFORE_FRESH.take().is_none());
        let text = reply.ok().and_then(news);
        // On a slow host the engine has stored the edit before the second look.
        // The hook then tells the fix, and names the revision that is pending.
        let named = text
            .as_deref()
            .is_none_or(|t| t.contains("revision 4 pending"));
        assert!(named, "an older pass, install: {install}: {text:?}");
        fs::remove_file(p.file(".slow")).unwrap();
        // The current pass is told once it is known.
        run(&p.f, &p.id, PASS);
        let text = news(p.batch()).expect("the fix");
        assert!(text.contains("FAIL -> PASS"), "{text}");
        p.silent();
    }
}

/// The one comparison does not end. The hook tells the failure as recorded, in
/// its own time, and so does the next one (032-702).
#[test]
#[ignore = "requires paired Node executables"]
fn a_comparison_that_does_not_end_costs_no_failure() {
    for edited in [false, true] {
        let p = Pair::new();
        let hook = p.start();
        let (report, _) = told(call(&p.f, &p.id, hook.clone()).unwrap());
        vote(&p.f, &p.id, &hook, report, true);
        run(&p.f, &p.id, FAIL);
        let (first, took) = cut(&p, edited, !edited);
        assert!(took < BUDGET, "{took:?}");
        let first = first.expect("an answer");
        // Not delivered, so the next hook owes it again. That one does not wait.
        let hook = after_a_tool(edited);
        let (second, next) = p.run(&hook, &[], |_| ());
        assert!(next < Duration::from_millis(900), "{next:?}");
        let second = second.unwrap();
        p.undelivered(&hook, &second);
        for reply in [first, second] {
            let text = news(reply).expect("the recorded failure");
            assert!(
                text.contains("PASS -> FAIL") && text.contains("Recorded at revision"),
                "{text}"
            );
        }
        // With the proof, once.
        assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
        p.silent();
    }
}

/// A fix is never told as current then. With time left the hook proves the
/// inputs of that file itself (032-607), without it the next one tells the fix.
#[test]
#[ignore = "requires paired Node executables"]
fn a_comparison_that_does_not_end_calls_no_fix_current() {
    for slow in [false, true] {
        let p = Pair::new();
        fixed(&p);
        let (reply, took) = cut(&p, false, slow);
        assert!(took < BUDGET, "{took:?}");
        // On a slow host there may be no time for its own proof, or for a vote.
        if let Some(text) = reply.ok().and_then(news) {
            assert!(!slow, "{text}");
            let label = "Recorded at revision 2; workspace not confirmed.";
            assert!(text.contains(label) && text.contains("stale"), "{text}");
        }
        assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
        p.silent();
    }
}

/// A hook whose last comparison hangs, after a slow one, so it makes only that.
/// With an edit it makes one before that ends. After a slow read there is no
/// time for another one, and the comparison has all that is left (032-691).
/// What is recorded takes a while to read, as in a large store.
fn cut(p: &Pair, edited: bool, slow: bool) -> (Result<Reply, Refusal>, Duration) {
    fs::write(p.file(".slow"), "").unwrap();
    p.compared();
    fs::remove_file(p.file(".slow")).unwrap();
    let stuck = p.file(".stuck");
    BEFORE_CONFIRM.set(Some(Box::new({
        let stuck = stuck.clone();
        move || fs::write(stuck, "").unwrap()
    })));
    if slow {
        BEFORE_FRESH.set(Some(Box::new(|| {
            thread::sleep(Duration::from_millis(900));
        })));
    }
    crate::hook_read::AFTER_UNANSWERED.set(Some(Box::new(|| {
        thread::sleep(Duration::from_millis(200));
    })));
    let hook = after_a_tool(edited);
    let began = Instant::now();
    let reply = p.here(&hook);
    let took = began.elapsed();
    fs::remove_file(stuck).unwrap();
    if let Ok(reply) = &reply {
        p.undelivered(&hook, reply);
    }
    (reply, took)
}

fn after_a_tool(edited: bool) -> Hook {
    event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited },
    )
}

fn news(reply: Reply) -> Option<String> {
    match reply {
        Reply::Answer {
            answer: Answer::Context(text),
            ..
        } => Some(text.as_str().unwrap().into()),
        _ => None,
    }
}

/// The session's start, a told failure, and its fix saved but not told. The
/// fix is a state that has not run: an earlier result stands before the
/// watcher's own comparison of the edit has ended (032-655).
fn fixed(p: &Pair) {
    let hook = p.start();
    let Reply::Answer {
        report: Some(report),
        ..
    } = call(&p.f, &p.id, hook.clone()).unwrap()
    else {
        panic!("expected the startup message")
    };
    vote(&p.f, &p.id, &hook, report, true);
    run(&p.f, &p.id, FAIL);
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    run(&p.f, &p.id, &format!("{PASS}// fixed"));
}

//! 032-521: a peer worktree publishes while a session start reads. The peer
//! is a second registration of the same service. The only seam is the
//! target's configured git: it holds the numbered calls the test names, so
//! the peer publishes between a read's projection and its last comparison.
use super::*;
use std::{os::unix::fs::PermissionsExt, path::PathBuf};

const GIT: &str = r#"#!/bin/sh
umask 077
if [ -e "$0.armed" ]; then
    echo "$*" >> "$0.calls"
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
        let (f, id) = live_with(|s| {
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
        });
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
                let reply = self.f.service.dispatch(request, began + BUDGET);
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

    fn batch(&self) -> Reply {
        let hook = event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::PostToolBatch { edited: false },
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
/// Git calls of one read: its publication's comparison, then its recheck.
const READ: usize = 4;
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
    assert_eq!(p.calls(), READ);
    vote(&p.f, &p.id, &hook, report, true);
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_peer_publishing_during_the_read_costs_a_second_read_not_the_message() {
    let p = Pair::new();
    let hook = p.start();
    let (reply, took) = p.run(&hook, &[3], |n| p.publish(n));
    let (report, text) = told(reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}")));
    // The peer's paths no longer vouch for the saved seed. The first read
    // could still claim the current files; this text cannot be that one.
    assert!(
        text.contains(RECORDED) && !text.contains(CONFIRMED),
        "{text}"
    );
    assert_eq!(p.calls(), 2 * READ);
    assert!(took < BUDGET, "{took:?}");
    vote(&p.f, &p.id, &hook, report, true);
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_peer_publishing_during_every_read_leaves_one_message_for_the_first_batch() {
    let p = Pair::new();
    let hook = p.start();
    let held = [3, 7, 11, 15, 19];
    let mut published = 0;
    // Its key leaves the target's and returns, so every recheck sees a move.
    let (reply, took) = p.run(&hook, &held, |n| {
        published += 1;
        p.publish(if n % 8 == 3 { n } else { 0 })
    });
    assert!(reply.is_err(), "{published} publications in {took:?}");
    assert!(took < BUDGET + Duration::from_millis(50), "{took:?}");
    assert!((2..=5).contains(&published), "{published} in {took:?}");
    assert!(p.calls() <= 5 * READ, "{}", p.calls());
    assert_eq!(owed(&p.f, "main"), Some(true));
    told(p.batch());
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_side_line_that_lands_during_the_read_is_in_the_message() {
    let p = Pair::new();
    let hook = p.start();
    let (reply, _) = p.run(&hook, &[3], |_| {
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
    assert_eq!(p.calls(), 2 * READ);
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
                "UPDATE known_states SET outcome=?2 WHERE worktree_id=?1 AND check_id=
                 (SELECT min(check_id) FROM known_states WHERE worktree_id=?1)",
                [wt.as_str(), outcome],
            )
        })
    };
    set("fail");
    // The first read ends at its projection, two calls in.
    let (reply, _) = p.run(&hook, &[3], |_| set("pass"));
    let (_, text) = told(reply.unwrap());
    // The rewrite moved the states marker, so the seed is not confirmed.
    assert!(text.contains(RECORDED), "{text}");
    assert_eq!(p.calls(), READ / 2 + READ);
}

#[test]
#[ignore = "requires paired Node executables"]
fn another_turn_ends_the_start_even_when_the_evidence_moved() {
    let p = Pair::new();
    let hook = p.start();
    let (reply, _) = p.run(&hook, &[3], |n| {
        p.publish(n);
        let root = p.f.settings.root.to_str().unwrap();
        let wt = squeal_store::layout::worktree_id_of_real_path(root);
        let key = Key::new(&wt, "s", "main").unwrap();
        p.sql(move |tx| key.resolve(tx)?.unwrap().advance_turn(tx).map(|_| 1));
    });
    assert!(reply.is_err());
    // The second read stopped at its projection, before any recheck.
    assert_eq!(p.calls(), READ + READ / 2);
    assert_eq!(owed(&p.f, "main"), Some(true));
}

fn after_a_tool() -> Hook {
    event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited: false },
    )
}

/// The session's start, a told failure, and its fix saved but not told.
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
    run(&p.f, &p.id, PASS);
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

/// A comparison takes 0.5 s in a repository of 12,000 files, and the read of
/// its 46,000 checks as long. With two full comparisons per hook none could
/// tell a fix before its deadline (032-549). Git is asked about a missing
/// input only by a pass that looks at every file.
#[test]
#[ignore = "requires paired Node executables"]
fn a_tool_hook_looks_at_every_file_once() {
    let p = Pair::new();
    let config = p.f.settings.root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        text.replacen('{', r#"{"inputs":["missing.txt"],"#, 1),
    )
    .unwrap();
    fixed(&p);
    let before = p.calls();
    let hook = after_a_tool();
    let (reply, _) = p.run(&hook, &[], |_| ());
    let text = news(reply.unwrap()).expect("the fix");
    assert!(text.contains("FAIL -> PASS"), "{text}");
    let log = fs::read_to_string(p.file(".calls")).unwrap();
    let calls: Vec<_> = log.lines().skip(before).collect();
    let count = |name| calls.iter().filter(|c| c.contains(name)).count();
    assert_eq!(
        (count("--porcelain=v2"), count("check-ignore")),
        (2, 1),
        "{calls:?}"
    );
}

/// What the short second comparison leaves to the watch, and what the watch
/// never hears of: installed packages, which git ignores too.
#[test]
#[ignore = "requires paired Node executables"]
fn a_change_after_the_comparison_still_withholds_the_fix() {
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
        let file = root.join("x.test.mjs");
        crate::hook_read::BEFORE_FRESH.set(Some(Box::new(move || {
            if install {
                fs::write(manifest, r#"{"name":"pkg","version":"2.0.0"}"#).unwrap();
            } else {
                fs::write(file, format!("{PASS}//newer")).unwrap();
            }
        })));
        let reply = call(&p.f, &p.id, after_a_tool());
        assert!(crate::hook_read::BEFORE_FRESH.take().is_none());
        let text = reply.ok().and_then(news);
        assert_eq!(text, None, "an older pass, install: {install}");
        // The current pass is told once it is known.
        run(&p.f, &p.id, PASS);
        let text = news(p.batch()).expect("the fix");
        assert!(text.contains("FAIL -> PASS"), "{text}");
        p.silent();
    }
}

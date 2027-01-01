use super::*;
use squeal_hooks::PiRegistration;
use squeal_store::repos::TestFileRef;

pub(super) fn live() -> (Fixture, String) {
    live_with(|_| {})
}

/// Settings that can start a real runner.
fn runnable(s: &mut crate::socket::Settings) {
    s.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    s.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    s.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(&s.node, None).unwrap(),
    );
    fs::create_dir(s.root.join("node_modules")).unwrap();
}

fn live_with(change: impl FnOnce(&mut crate::socket::Settings)) -> (Fixture, String) {
    live_as(true, change)
}

/// Without `code` no hook has use for the lists of files that a test reads.
fn live_as(code: bool, change: impl FnOnce(&mut crate::socket::Settings)) -> (Fixture, String) {
    let mut f = Fixture::new();
    change(&mut f.settings);
    let s = &mut f.settings;
    runnable(s);
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    fs::write(
        s.root.join("squeal.config.json"),
        format!(
            r#"{{
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}},"complexity":{{"enabled":{code}}},"inputs":["declared/*"]
    }}"#
        ),
    )
    .unwrap();
    fs::write(s.root.join("x.test.mjs"), PASS).unwrap();
    let id = f.register();
    run(&f, &id, PASS);
    (f, id)
}
pub(super) const PASS: &str = "import test from 'node:test';test('works',()=>{});";
pub(super) const FAIL: &str =
    "import test from 'node:test';test('works',()=>{throw Error('failed')});";

/// Asks for a run as the CLI does: again while the daemon compares the watcher's
/// own batch for this edit, or saves a run.
pub(super) fn ask(f: &Fixture, id: &str, file: &str) {
    wait(|| {
        let request = Request::Run {
            root: f.settings.root.clone(),
            registration: id.into(),
            files: vec![TestFileRef::new("app", file)],
            promote_ms: 5000,
        };
        match f.service.dispatch(request, end()) {
            Err(Refusal::Busy) => false,
            reply => reply.is_ok() || panic!("{:?}", reply.err()),
        }
    });
}

pub(super) fn run(f: &Fixture, id: &str, test: &str) {
    let root = &f.settings.root;
    if fs::read_to_string(root.join("x.test.mjs")).unwrap() != test {
        fs::write(root.join("x.test.mjs"), test).unwrap();
    }
    f.service
        .dispatch(
            Request::Refresh {
                root: root.clone(),
                registration: id.into(),
                files: true,
                rest: false,
            },
            end(),
        )
        .unwrap();
    ask(f, id, "x.test.mjs");
    landed(f, id, "x.test.mjs", test);
}

/// The row of this file as a later list leaves it: its revision is an older one
/// than that of the list, and counts as that of the list (032-1233). In a
/// repository this small each edit withdraws all, which writes every row.
pub(super) fn left(f: &Fixture, name: &'static str) {
    let job = Job::new("engine", Priority::Edit, move |tx| {
        let revisions = || {
            let sql = format!(
                "SELECT revision,{} FROM test_file_keys k
                 WHERE worktree_id=?1 AND path=?2",
                squeal_store::repos::KEY_REVISION
            );
            let id: String = tx.query_row("SELECT id FROM worktrees", [], |r| r.get(0))?;
            tx.query_row(&sql, [id.as_str(), name], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
            })
        };
        let before = revisions()?;
        let sql = "UPDATE main.test_file_keys SET revision=revision-1 WHERE path=?";
        tx.execute(sql, [name])?;
        Ok((before, revisions()?))
    });
    let done = f.service.writers[0].submit(job).unwrap();
    let writer::Completion::Committed((before, after)) = done.wait_until(end()) else {
        panic!("not stored");
    };
    assert_eq!(after, (before.0 - 1, before.1));
}

/// Each new failure of this status has run once more (032-904).
pub(super) fn looked_again(status: &Value) -> bool {
    let mut files = status["files"].as_array().unwrap().iter();
    files.all(|f| f["looksAgain"].as_bool().is_none())
}

/// The result of this text, and of its second look where it fails anew.
pub(super) fn landed(f: &Fixture, id: &str, file: &str, test: &str) {
    let root = &f.settings.root;
    wait(|| {
        let v = f
            .service
            .dispatch(
                Request::Status {
                    root: root.clone(),
                    registration: id.into(),
                    files: true,
                },
                end(),
            )
            .unwrap();
        let files = v["files"].as_array().unwrap();
        let file = files.iter().find(|v| v["path"] == file).unwrap();
        let known = &file["known"];
        if test.starts_with(FAIL) {
            // A new failure runs once more.
            known["fail"] == 1 && file["looksAgain"].as_bool().is_none()
        } else {
            known["pass"] == 2
        }
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn pi_silent_handed_retry_needs_acceptance_then_observed_clear() {
    let (f, id) = live();
    let first = event(Harness::Pi, "main", None, Event::Run);
    let Reply::PiAnswer {
        generation: g,
        report: Some(r),
        answer: Answer::Run {
            primer: Some(_),
            news: Some(text),
        },
        registration: PiRegistration::Included,
    } = call(&f, &id, first.clone()).unwrap()
    else {
        panic!("expected run header")
    };
    assert!(!text.as_str().unwrap().contains(header::OPENING));
    assert!(
        text.as_str().unwrap().contains(
            "Known failures: 0; all 1 test file is current (run on the files as they are now)."
        ),
        "{text:?}"
    );
    vote(&f, &id, &first, r, false);
    let mut next = event(
        Harness::Pi,
        "main",
        Some(g.clone()),
        Event::Boundary {
            edited: false,
            primed: true,
        },
    );
    let Action::Prepare(p) = next.action else {
        unreachable!()
    };
    next.action = Action::PrepareHanded(p);
    for accepted in [false, true] {
        let Reply::Answer {
            generation: Some(ref got),
            report: Some(r),
            answer: Answer::Text(None),
        } = call(&f, &id, next.clone()).unwrap()
        else {
            panic!("expected silent vote without clear marker")
        };
        assert!(got == &g);
        assert_eq!(owed(&f, "main"), Some(false));
        vote(&f, &id, &next, r, accepted);
    }
    assert_eq!(owed(&f, "main"), None);
    for _ in 0..2 {
        let Reply::PiAnswer {
            generation,
            answer: Answer::Text(None),
            report: None,
            registration: PiRegistration::Cleared,
        } = call(&f, &id, next.clone()).unwrap()
        else {
            panic!("expected observed clear")
        };
        assert!(generation == g);
    }
}

fn recount(f: &Fixture) {
    let wt = squeal_store::layout::worktree_id_of_real_path(f.settings.root.to_str().unwrap());
    let at = hooks::now().unwrap();
    let w = f.writers.as_ref().unwrap().writer(StoreKind::Code);
    let mut ticket = w
        .submit(Job::new(wt.clone(), Priority::Edit, move |tx| {
            let data = format!(r#"{{"threshold":22,"revision":2,"at":{at},"reason":"threshold"}}"#);
            tx.execute(
                "INSERT OR REPLACE INTO meta VALUES(?,?)",
                [format!("recount:{wt}"), data],
            )?;
            Ok(())
        }))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(())) => true,
        Some(_) => panic!("seed side"),
    });
}

fn spoken(f: &Fixture, id: &str, hook: &Hook, parts: &[&str]) -> ReportId {
    said(call(f, id, hook.clone()).unwrap(), parts)
}

fn said(reply: Reply, parts: &[&str]) -> ReportId {
    let Reply::Answer {
        report: Some(r),
        answer: Answer::Context(text),
        ..
    } = reply
    else {
        panic!("expected news")
    };
    let text = text.as_str().unwrap();
    let mut rest = text;
    for part in parts {
        rest = rest
            .split_once(part)
            .unwrap_or_else(|| panic!("missing {part}: {text}"))
            .1;
    }
    r
}

#[test]
#[ignore = "requires paired Node executables"]
fn prompt_takes_over_lost_tool_and_mixed_reports_leave_recovery_owed_per_consumer() {
    let (f, id) = live();
    let prompt = |agent| {
        event(
            Harness::ClaudeCode,
            agent,
            None,
            Event::Prompt { interactive: true },
        )
    };
    let tool = |agent| {
        event(
            Harness::ClaudeCode,
            agent,
            None,
            Event::PostToolBatch { edited: false },
        )
    };
    for agent in ["main", "child"] {
        let hook = prompt(agent);
        let r = spoken(&f, &id, &hook, &[header::OPENING]);
        vote(&f, &id, &hook, r, true);
    }
    run(&f, &id, FAIL);
    recount(&f);
    let mixed = ["PASS -> FAIL", "Complexity threshold is now 22"];
    let old = spoken(&f, &id, &tool("main"), &mixed);
    let cancel = Hook {
        action: Action::Verdict {
            report: old,
            accepted: true,
        },
        ..tool("main")
    };
    let main = spoken(&f, &id, &prompt("main"), &mixed);
    assert!(matches!(call(&f, &id, cancel), Err(Refusal::Conflict)));
    let child = spoken(&f, &id, &tool("child"), &mixed);
    vote(&f, &id, &tool("child"), child, false);
    let child = spoken(&f, &id, &prompt("child"), &mixed);
    run(&f, &id, PASS);
    for (agent, r) in [("main", main), ("child", child)] {
        vote(&f, &id, &prompt(agent), r, true);
        let recovery = spoken(&f, &id, &tool(agent), &["FAIL -> PASS"]);
        vote(&f, &id, &tool(agent), recovery, true);
        for next in [tool(agent), prompt(agent)] {
            assert!(matches!(
                call(&f, &id, next).unwrap(),
                Reply::Answer {
                    report: None,
                    answer: Answer::Silent,
                    ..
                }
            ));
        }
    }
}

#[path = "turn.rs"]
mod turn;

#[path = "presentation.rs"]
mod presentation;

#[path = "history_news.rs"]
mod history_news;

#[path = "post_edit.rs"]
mod post_edit;

#[path = "settling.rs"]
mod settling;

#[path = "counts.rs"]
mod counts;
#[path = "first_pass.rs"]
mod first_pass;
#[path = "late.rs"]
mod late;
#[path = "nested.rs"]
mod nested;
#[path = "part.rs"]
mod part;
#[path = "start_many.rs"]
mod start_many;
#[path = "told.rs"]
mod told;
#[path = "unknown.rs"]
mod unknown;
#[path = "waited.rs"]
mod waited;

#[path = "growth.rs"]
mod growth;

#[cfg(test)]
#[path = "busy.rs"]
mod busy;
#[path = "first_part.rs"]
mod first_part;
#[path = "reread.rs"]
mod reread;
#[path = "short.rs"]
mod short;
#[path = "unmade.rs"]
mod unmade;

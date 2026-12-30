//! Owed recovery at the PostToolBatch right after a real edit (beta.5 R5).
//! See `docs/specifications/032-rust-core/research/beta-5-r5-post-edit.md`.
//! With no flight the edited Fresh read waits for readiness and speaks. Beside
//! an active flight on the same adapter the engine stays Dirty until that
//! flight ends, so the edited read is a comparison that refuses. A recovery
//! that the files on the disk prove needs no engine and is told at once
//! (032-640). For anything else the hook then reads what is recorded (032-669).
use super::*;

const OTHER: &str = "import test from 'node:test';test('other',()=>{});";
const SLOW: &str = "import test from 'node:test';test('slow',async()=>{await new Promise(r=>setTimeout(r,3000))});";

fn status(f: &Fixture, id: &str) -> squeal_json::Value {
    f.service
        .dispatch(
            Request::Status {
                root: f.settings.root.clone(),
                registration: id.into(),
                files: true,
            },
            end(),
        )
        .unwrap()
}

fn refresh(f: &Fixture, id: &str) {
    f.service
        .dispatch(
            Request::Refresh {
                root: f.settings.root.clone(),
                registration: id.into(),
                files: true,
            },
            end(),
        )
        .unwrap();
}

/// x recovered at the last settled revision and its recovery is owed to
/// main, which was told the failure. y and z pass.
fn owed_recovery() -> (Fixture, String) {
    let (f, id) = live();
    let root = &f.settings.root;
    fs::write(root.join("y.test.mjs"), OTHER).unwrap();
    fs::write(root.join("z.test.mjs"), SLOW).unwrap();
    refresh(&f, &id);
    f.service
        .dispatch(
            Request::Run {
                root: root.clone(),
                registration: id.clone(),
                files: vec![
                    TestFileRef::new("app", "y.test.mjs"),
                    TestFileRef::new("app", "z.test.mjs"),
                ],
                promote_ms: 5000,
            },
            end(),
        )
        .unwrap();
    wait(|| {
        let v = status(&f, &id);
        v["files"][1]["known"]["pass"] == 2 && v["files"][2]["known"]["pass"] == 2
    });
    let prompt = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::Prompt { interactive: true },
    );
    let r = spoken(&f, &id, &prompt, &[header::OPENING]);
    vote(&f, &id, &prompt, r, true);
    run(&f, &id, FAIL);
    let r = spoken(&f, &id, &tool(false), &["PASS -> FAIL"]);
    vote(&f, &id, &tool(false), r, true);
    run(&f, &id, PASS);
    (f, id)
}

fn tool(edited: bool) -> Hook {
    event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited },
    )
}

fn silent(r: Result<Reply, Refusal>) -> bool {
    matches!(
        r,
        Ok(Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        })
    )
}

#[test]
#[ignore = "requires paired Node executables"]
fn idle_post_edit_hook_speaks_owed_recovery_once() {
    let (f, id) = owed_recovery();
    fs::write(
        f.settings.root.join("y.test.mjs"),
        format!("{OTHER}\n// e\n"),
    )
    .unwrap();
    let reply = beside_edit(|| call(&f, &id, tool(true)));
    let r = said(reply, &["FAIL -> PASS"]);
    vote(&f, &id, &tool(true), r, true);
    assert!(silent(call(&f, &id, tool(false))));
}

/// A real edit of the slow file starts its own flight.
fn flies(f: &Fixture, id: &str) {
    fs::write(
        f.settings.root.join("z.test.mjs"),
        format!("{SLOW}\n// busy\n"),
    )
    .unwrap();
    refresh(f, id);
    wait(|| {
        let o = &status(f, id)["observation"];
        o["running"].as_bool() == Some(true) && o["executing"].as_bool() == Some(true)
    });
}

fn edits_y(f: &Fixture) -> Instant {
    let edited = Instant::now();
    let y = f.settings.root.join("y.test.mjs");
    fs::write(y, format!("{OTHER}\n// e\n")).unwrap();
    edited
}

#[test]
#[ignore = "requires paired Node executables"]
fn post_edit_hook_beside_a_flight_speaks_a_proven_recovery_once() {
    let (f, id) = owed_recovery();
    flies(&f, &id);
    begins_an_edit(&f, &id, None);
    let edited = edits_y(&f);
    let reply = call(&f, &id, tool(true)).unwrap();
    if let Reply::Answer {
        answer: Answer::Context(text),
        ..
    } = &reply
    {
        assert_eq!(text.as_str().unwrap().matches("FAIL -> PASS").count(), 1);
    }
    let r = said(reply, &["FAIL -> PASS"]);
    assert!(edited.elapsed() < Duration::from_millis(500));
    assert_eq!(
        status(&f, &id)["observation"]["executing"].as_bool(),
        Some(true)
    );
    vote(&f, &id, &tool(true), r, true);
    wait(|| status(&f, &id)["observation"]["running"].as_bool() == Some(false));
    // The restored first-edit reassurance is independent of the recovery.
    let reply = call(&f, &id, tool(false)).unwrap();
    if let Reply::Answer {
        report: Some(report),
        answer: Answer::Context(text),
        ..
    } = &reply
    {
        let text = text.as_str().unwrap();
        assert!(text.contains("Squeal saw your edit"), "{text}");
        assert!(
            !text.contains("FAIL -> PASS") && !text.contains("PASS -> FAIL"),
            "{text}"
        );
        vote(&f, &id, &tool(false), report.clone(), true);
    } else {
        assert!(silent(Ok(reply)));
    }
    assert!(silent(call(&f, &id, tool(false))));
}

/// No file on the disk proves a failure. It is told as it is recorded.
#[test]
#[ignore = "requires paired Node executables"]
fn post_edit_hook_beside_a_flight_speaks_a_recorded_failure_once() {
    let (f, id) = owed_recovery();
    let r = spoken(&f, &id, &tool(false), &["FAIL -> PASS"]);
    vote(&f, &id, &tool(false), r, true);
    run(&f, &id, FAIL);
    flies(&f, &id);
    let edited = edits_y(&f);
    // The edited read compares against the running flight and ends fast, well
    // inside the 2 s hook budget.
    let r = spoken(&f, &id, &tool(true), &["not confirmed", "PASS -> FAIL"]);
    assert!(edited.elapsed() < Duration::from_millis(500));
    vote(&f, &id, &tool(true), r, true);
    wait(|| status(&f, &id)["observation"]["running"].as_bool() == Some(false));
    assert!(silent(call(&f, &id, tool(false))));
}

/// 032-1042: a file that no test reads comes or goes between the read and the
/// last look. Only the hint depends on it, so the news is told all the same.
#[test]
#[ignore = "requires paired Node executables"]
fn a_file_that_no_test_reads_never_costs_the_news() {
    for comes in [true, false] {
        let (f, id) = owed_recovery();
        let file = f.settings.root.join("alone.mjs");
        let write = {
            let file = file.clone();
            move || fs::write(&file, "export default 1;").unwrap()
        };
        write();
        refresh(&f, &id);
        if comes {
            fs::remove_file(&file).unwrap();
            refresh(&f, &id);
        }
        crate::hook_read::AFTER_LOOK.set(Some(Box::new(move || {
            if comes {
                write();
            } else {
                fs::remove_file(&file).unwrap();
            }
        })));
        let Reply::Answer {
            answer: Answer::Context(text),
            ..
        } = call(&f, &id, tool(true)).unwrap()
        else {
            panic!("no news")
        };
        let text = text.as_str().unwrap();
        assert!(crate::hook_read::AFTER_LOOK.take().is_none(), "{text}");
        assert!(text.contains("FAIL -> PASS"), "{text}");
        assert!(!text.contains("No result for"), "{text}");
    }
}

/// 032-1042: the hook of a write had no answer, so its edit is still open. The
/// next hook reads the changed files for it, also when its tool only read. The
/// engine is too slow to be asked about the one file with news.
#[test]
#[ignore = "requires paired Node executables"]
fn a_read_after_a_write_without_an_answer_hears_the_news() {
    let (f, id) = live();
    let prompt = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::Prompt { interactive: true },
    );
    let r = spoken(&f, &id, &prompt, &[header::OPENING]);
    vote(&f, &id, &prompt, r, true);
    assert!(silent(call(&f, &id, tool(true))));
    let engine = {
        let mut registry = f.service.registry.lock().unwrap();
        let engine = registry.engine(&f.settings.root, end()).unwrap();
        engine.unwrap().handle.clone()
    };
    assert!(engine.edit("s\nmain").is_some(), "no open edit");
    for i in 0..2100 {
        fs::write(f.settings.root.join(format!("{i}.txt")), "").unwrap();
    }
    run(&f, &id, FAIL);
    engine.compared_in(900);
    spoken(&f, &id, &tool(false), &["PASS -> FAIL"]);
}

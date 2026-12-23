//! Owed recovery at the PostToolBatch right after a real edit (beta.5 R5).
//! Characterizes the current refusal; see `docs/specifications/032-rust-core/
//! research/beta-5-r5-post-edit.md`. With no flight the edited Fresh read
//! waits for readiness and speaks. Beside an active flight on the same
//! adapter the engine stays Dirty until that flight ends, so the edited
//! read is a comparison that refuses Busy, leaving the news owed.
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
    let r = spoken(&f, &id, &tool(true), &["FAIL -> PASS"]);
    vote(&f, &id, &tool(true), r, true);
    assert!(silent(call(&f, &id, tool(false))));
}

#[test]
#[ignore = "requires paired Node executables"]
fn post_edit_hook_beside_a_flight_refuses_and_leaves_recovery_owed() {
    let (f, id) = owed_recovery();
    let root = &f.settings.root;
    // A real edit of the slow file starts its own flight first.
    fs::write(root.join("z.test.mjs"), format!("{SLOW}\n// busy\n")).unwrap();
    refresh(&f, &id);
    wait(|| {
        let o = &status(&f, &id)["observation"];
        o["running"].as_bool() == Some(true) && o["executing"].as_bool() == Some(true)
    });
    let edited = Instant::now();
    fs::write(root.join("y.test.mjs"), format!("{OTHER}\n// e\n")).unwrap();
    // The edited read compares against the running flight and refuses fast,
    // well inside the 2 s hook budget, with no text and no payment.
    assert!(matches!(call(&f, &id, tool(true)), Err(Refusal::Busy)));
    assert!(edited.elapsed() < Duration::from_millis(500));
    // Readiness returns only after the flight; then the news is told once.
    let mut refused = 0;
    let r = loop {
        assert!(edited.elapsed() < Duration::from_secs(20), "never spoke");
        match call(&f, &id, tool(false)) {
            Err(Refusal::Busy | Refusal::Unavailable) => refused += 1,
            Ok(Reply::Answer {
                report: Some(r),
                answer: Answer::Context(text),
                ..
            }) => {
                assert!(text.as_str().unwrap().contains("FAIL -> PASS"), "{text:?}");
                break r;
            }
            Ok(_) => panic!("owed recovery was not offered"),
            Err(e) => panic!("unexpected refusal {e:?}"),
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(refused > 0, "a poll during the flight should refuse");
    vote(&f, &id, &tool(false), r, true);
    assert!(silent(call(&f, &id, tool(false))));
}

//! 032-545: a worktree with more recorded checks than the old limit of 16,384,
//! which refused every hook. Real runs write the rows, so every proof is the engine's own.
//! No hook may answer with a refusal because of the number of checks.
use super::*;
use std::{
    fs,
    time::{Duration, Instant},
};

const FILES: i64 = 4;
const TESTS: &str = "import test from 'node:test';
for (let i = 0; i < 5000; i++) test(`a check with a name of usual length, number ${i}`, () => {});";

#[track_caller]
fn hook(pair: &Pair<'_>, entry: &str, payload: Value) -> String {
    let out = pair.native(0, ClaudeCode, entry, payload, Capture).finish();
    assert_eq!((out.code, out.err.as_str()), (0, ""), "{entry}");
    out.out.unwrap()
}

fn batch(pair: &Pair<'_>) -> Value {
    object! {
        "session_id" => "big",
        "hook_event_name" => "PostToolBatch",
        "cwd" => pair.roots[0].name(),
        "tool_calls" => squeal_json::array![object! {"tool_name" => "Edit"}]
    }
}

fn settled(pair: &Pair<'_>, d: &Live, revision: i64) {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let v = pair.roots[0].snapshot(&d.server, "status");
        let files = v["files"].as_array().unwrap();
        if v["observation"]["revision"] == revision
            && files.len() as i64 == FILES + 1
            && files.iter().all(|f| f["current"].as_bool() == Some(true))
        {
            return;
        }
        assert!(Instant::now() < end, "{v:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn every_hook_answers_with_many_checks() {
    fixture::with_clone(|pair| {
        let root = pair.roots[0].path.clone();
        for i in 0..FILES {
            fs::write(root.join(format!("g{i}.test.mjs")), TESTS).unwrap();
        }
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "many checks"]);
        let first = start(pair, "startup");
        let mut call = pair.native(0, ClaudeCode, "session-start", first, Capture);
        pair.launcher.wait(1, &mut call);
        pair.launcher.release();
        assert_eq!(call.finish().code, 0);
        let d = pair.connect(1, 0);
        settled(pair, &d, 0);
        let checks = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            tx.query_row("SELECT count(*) FROM state_born", [], |r| {
                r.get::<_, i64>(0)
            })
        });
        assert_eq!(checks.unwrap(), FILES * 5001 + 2);

        let name = pair.roots[0].name();
        for source in ["startup", "resume", "compact"] {
            let text = hook(
                pair,
                "session-start",
                inputs::session_start("big", name, source),
            );
            // A kept registration repeats the primer only. On a busy machine a start
            // tells its record as history, "5 of 5 test files matched recorded inputs"
            // or "0 of 5 test files are current" (032-675).
            let known = if source == "compact" {
                "squeal status"
            } else {
                "5 test files"
            };
            assert!(text.contains(known), "{source}: {text}");
        }
        hook(
            pair,
            "user-prompt-submit",
            inputs::event("big", "UserPromptSubmit", name),
        );
        assert_eq!(hook(pair, "post-tool-batch", batch(pair)), "");

        pair.roots[0].edit("broken", "alert");
        settled(pair, &d, 1);
        let alert = hook(pair, "post-tool-batch", batch(pair));
        assert!(alert.contains("FAIL  [app] x.test.mjs > linked"), "{alert}");
        pair.roots[0].edit("good", "fix");
        settled(pair, &d, 2);
        let fixed = hook(pair, "post-tool-batch", batch(pair));
        assert!(fixed.contains("FAIL -> PASS"), "{fixed}");
        assert_eq!(hook(pair, "stop", inputs::event("big", "Stop", name)), "");
        pair.shutdown(d);
    });
}

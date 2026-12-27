//! 032-1042: a session hears the news however many files changed since its start.
//! The list of changed files only serves the line about edits that no test reads,
//! and that line may be left out. The news may not.
use super::*;
use std::{
    fs,
    time::{Duration, Instant},
};

const HINT: &str = "no test Squeal runs reads";
const FAILS: &str = "PASS -> FAIL, seen by Squeal's run";
const PASSES: &str = "FAIL -> PASS";

/// A shell command may have edited, so the hook reads the changed files.
fn bash(pair: &Pair<'_>) -> (Duration, String) {
    after(pair, "Bash")
}

fn after(pair: &Pair<'_>, tool: &str) -> (Duration, String) {
    let input = object! {
        "session_id" => C.session,
        "hook_event_name" => "PostToolBatch",
        "cwd" => pair.roots[0].name(),
        "tool_calls" => array![object! {"tool_name" => tool}]
    };
    let began = Instant::now();
    let out = pair
        .native(0, C.host, "post-tool-batch", input, Capture)
        .finish();
    assert_eq!((out.code, out.err.as_str()), (0, ""));
    (began.elapsed(), out.out.unwrap())
}

fn write(pair: &Pair<'_>, files: usize, ending: &str) {
    let dir = pair.roots[0]
        .path
        .join("a-folder-of-generated-files/".repeat(5));
    fs::create_dir_all(&dir).unwrap();
    for i in 0..files {
        fs::write(dir.join(format!("generated-{i}.{ending}")), i.to_string()).unwrap();
    }
}

/// The engine has seen the files, and `x.test.mjs` is current with `fail` failures.
fn seen(pair: &Pair<'_>, d: &Live, files: i64, fail: i64) {
    let recorded = || {
        writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            tx.query_row(
                "SELECT count(DISTINCT c.value->>'path') FROM revisions r, json_each(r.changes) c
                 WHERE r.trigger<>'start' AND c.value->>'path'<>'helper.mjs'",
                [],
                |r| r.get::<_, i64>(0),
            )
        })
        .unwrap()
    };
    crate::poll::until(Instant::now() + Duration::from_secs(60), 50, || {
        recorded() == files
    });
    pair.roots[0].until(&d.server, |v| {
        let file = &v["files"][0];
        v["observation"]["ready"].as_bool() == Some(true)
            && file["current"].as_bool() == Some(true)
            && file["known"]["fail"] == fail
            && file["looksAgain"].as_bool().is_none()
    });
}

fn told(pair: &Pair<'_>, d: &Live, files: i64) -> String {
    pair.roots[0].edit("broken", "many");
    seen(pair, d, files, 1);
    let (_, text) = bash(pair);
    assert!(text.contains(FAILS), "{text:?}");
    text
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn news_beside_many_changed_texts() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        C.start(pair, "startup", &header(0, true));
        write(pair, 2500, "txt");
        let text = told(pair, &d, 2500);
        assert!(!text.contains(HINT), "{text}");
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn news_beside_many_changed_code_files() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        C.start(pair, "startup", &header(0, true));
        write(pair, 2500, "mjs");
        told(pair, &d, 2500);
        pair.shutdown(d);
    });
}

/// The hook of a write comes before the engine has seen it. The edit then stays
/// open, and the next hook reads the changed files whatever its tool did.
#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn news_at_a_read_after_a_write_without_an_answer() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        C.start(pair, "startup", &header(0, true));
        assert_eq!(after(pair, "Write").1, "");
        write(pair, 2500, "txt");
        pair.roots[0].edit("broken", "many");
        seen(pair, &d, 2500, 1);
        let (_, text) = after(pair, "Read");
        assert!(text.contains(FAILS), "{text:?}");
        pair.shutdown(d);
    });
}

/// Only the link is left out. The file beside it is still named.
#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn news_beside_a_changed_link_out_of_the_project() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        C.start(pair, "startup", &header(0, true));
        let root = &pair.roots[0].path;
        fs::write(root.join("../outside.mjs"), "export default 1;").unwrap();
        std::os::unix::fs::symlink("../outside.mjs", root.join("link.mjs")).unwrap();
        std::os::unix::fs::symlink("round.mjs", root.join("round.mjs")).unwrap();
        fs::write(root.join("other.mjs"), "export default 1;").unwrap();
        let text = told(pair, &d, 3);
        assert!(text.contains("No result for other.mjs: no test"), "{text}");
        pair.shutdown(d);
    });
}

/// In a release build, 20,000 files have more than 4 MiB of recorded changes, as
/// after a switch to an old branch, and every hook has to stay in its time.
#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn hooks_stay_in_time_beside_changed_files() {
    let rounds = std::env::var("SQUEAL_MANY_ROUNDS").map_or(1, |n| n.parse().unwrap());
    let many = if cfg!(debug_assertions) { 5000 } else { 20_000 };
    for (files, ending) in [(2500, "txt"), (2500, "mjs"), (many, "txt"), (many, "mjs")] {
        fixture::with_clone(|pair| {
            let d = empty_start(pair);
            C.start(pair, "startup", &header(0, true));
            write(pair, files, ending);
            let (mut news, mut quiet) = (vec![], vec![]);
            let mut hinted = false;
            for i in 0..rounds {
                for (value, fail, expected) in [("broken", 1, FAILS), ("good", 0, PASSES)] {
                    pair.roots[0].edit(value, &format!("round {i}"));
                    seen(pair, &d, files as i64, fail);
                    let (took, text) = bash(pair);
                    assert!(text.contains(expected), "{files} {ending}: {text:?}");
                    hinted |= text.contains(HINT);
                    news.push(took);
                    let (took, text) = bash(pair);
                    // The hint about code files without a test comes once, from the
                    // first hook that has the time to look at all of them.
                    let hint = ending == "mjs" && !hinted && text.contains(HINT);
                    hinted |= hint;
                    assert!(text.is_empty() || hint, "{files} {ending}: {text}");
                    quiet.push(took);
                }
            }
            for (name, mut times) in [("news", news), ("quiet", quiet)] {
                times.sort();
                let (half, longest) = (times[times.len() / 2], times[times.len() - 1]);
                println!("{files} {ending} {name}: p50 {half:?}, longest {longest:?}");
                assert!(longest < Duration::from_millis(1800), "{name} {longest:?}");
            }
            pair.shutdown(d);
        });
    }
}

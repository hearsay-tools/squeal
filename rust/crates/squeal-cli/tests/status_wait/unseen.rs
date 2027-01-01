//! 032-680: with no daemon nobody has seen an edit. A named path that holds
//! other bytes than Squeal last recorded leaves no stored result current
//! (`src/cli/status-unseen.ts`, row 011-444).
use super::Repo;
use squeal_json::Value;
use std::{
    fs,
    time::{Duration, Instant},
};

const LIB: &str = "export const x = 1;";
const TEST: &str = "import test from 'node:test'; import {x} from './lib.mjs'; test('x',()=>{if(x!==1)throw Error('x')});";

/// Two test files with a stored pass, one of which reads `lib.mjs`, and no daemon.
fn tested() -> Repo {
    let r = Repo::new();
    fs::write(r.root.join("lib.mjs"), LIB).unwrap();
    fs::write(r.root.join("reads.test.mjs"), TEST).unwrap();
    let mut child = r.start();
    let args = ["--wait=20000", "lib.mjs", "reads.test.mjs", "x.test.mjs"];
    r.status(&args, 0);
    r.stop();
    assert!(child.wait().unwrap().success());
    r
}

fn file<'a>(status: &'a Value, path: &str) -> &'a Value {
    let files = status["selection"]["testFiles"].as_array().unwrap();
    files.iter().find(|f| f["path"] == path).unwrap()
}

#[test]
fn an_edit_with_no_daemon_leaves_the_named_test_file_not_current() {
    let r = tested();
    let before = r.status(&["reads.test.mjs"], 3);
    assert_eq!(file(&before, "reads.test.mjs")["state"], "current");
    assert!(before["selection"]["unseen"].is_null());

    fs::write(r.root.join("reads.test.mjs"), format!("{TEST}\n// edited")).unwrap();
    for args in [&["reads.test.mjs"][..], &["--wait=20", "reads.test.mjs"]] {
        let now = r.status(args, 3);
        let since = now["revision"].as_i64().unwrap();
        let why = format!("edited since revision {since}, not tested yet (no daemon is running)");
        let f = file(&now, "reads.test.mjs");
        assert_eq!(f["state"], "unseen-edit", "{f}");
        assert!(f["verdict"].is_null(), "{f}");
        assert_eq!(f["reason"], why.as_str());
        assert_eq!(f["since"].as_i64(), Some(since));
        assert_eq!(f["edited"][0], "reads.test.mjs");
        assert_eq!(now["selection"]["reason"], "no-daemon");
        let unseen = &now["selection"]["unseen"][0];
        assert_eq!(unseen["path"], "reads.test.mjs");
        assert_eq!(unseen["why"], "no daemon");
        assert_eq!(unseen["readers"][0], "reads.test.mjs");

        let text = r.run(&[&["status"][..], args].concat(), 3);
        let block = format!(
            "Edited, not tested yet (1):\n  reads.test.mjs: {why}; run the same command again\n"
        );
        assert!(text.contains(&block), "{text}");
        assert!(!text.contains("Current ("), "{text}");
    }
    // The same bytes again: the stored result is about them.
    fs::write(r.root.join("reads.test.mjs"), TEST).unwrap();
    let back = r.status(&["reads.test.mjs"], 3);
    assert_eq!(file(&back, "reads.test.mjs")["state"], "current");
}

/// The last look for a daemon can run out of time. That is no sign of one, and the
/// command took it for one and looked until the end of the wait.
#[test]
fn a_long_wait_with_no_daemon_says_so_at_once() {
    let r = tested();
    for _ in 0..3 {
        let began = Instant::now();
        let told = r.status(&["--wait=20000", "x.test.mjs"], 3);
        assert_eq!(told["selection"]["reason"], "no-daemon");
        assert!(began.elapsed() < Duration::from_secs(5), "{told}");
    }
}

#[test]
fn an_edited_source_leaves_its_readers_not_current_and_the_rest_as_they_were() {
    let r = tested();
    fs::write(r.root.join("lib.mjs"), "export const x = 2;").unwrap();
    let now = r.status(&["lib.mjs", "x.test.mjs"], 3);
    let f = file(&now, "reads.test.mjs");
    assert_eq!(f["state"], "unseen-edit", "{f}");
    assert!(
        f["reason"]
            .as_str()
            .unwrap()
            .starts_with("reads lib.mjs, edited since")
    );
    assert_eq!(file(&now, "x.test.mjs")["state"], "current");
    let text = r.run(&["status", "lib.mjs", "x.test.mjs"], 3);
    assert!(
        text.contains("\n    read by 1 test file, whose result from before the edit is not current: reads.test.mjs\n")
            && text.contains("Current (1):\n  1 pass: app: x.test.mjs\n"),
        "{text}"
    );

    // A daemon tests the edit: its result is current again.
    let mut child = r.start();
    let told = r.status(&["--wait=20000", "lib.mjs"], 1);
    let f = file(&told, "reads.test.mjs");
    assert_eq!(
        (&f["state"], &f["verdict"]),
        (&"current".into(), &"fail".into())
    );
    assert!(told["selection"]["unseen"].is_null());
    r.stop();
    assert!(child.wait().unwrap().success());
}

/// No recorded test file reads the edited path, so each selected one may.
#[test]
fn an_edited_file_that_no_test_reads_leaves_no_selected_result_current() {
    let r = tested();
    let config = r.root.join("squeal.config.json");
    let was = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{was}\n")).unwrap();
    let now = r.status(&["squeal.config.json", "x.test.mjs"], 3);
    let f = file(&now, "x.test.mjs");
    assert_eq!(f["state"], "unseen-edit", "{f}");
    assert!(
        f["reason"]
            .as_str()
            .unwrap()
            .starts_with("may read squeal.config.json, ")
    );
    assert_eq!(
        now["selection"]["unseen"][0]["uncertain"].as_bool(),
        Some(true)
    );
}

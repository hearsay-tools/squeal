//! 011-500 (005 D1, amended 2026-12-22): a revision recorded after the
//! request's ends no request. A checkpoint (032-735) and a group's request
//! (032-697) follow what it moved.
use super::{
    CONFIG, Repo,
    repairs::{gate, until},
};
use squeal_json::Value;
use std::{fs, process::Child};

const SLOW: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"slow":{"include":["**/z.test.mjs"]},"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#;
const PLAIN: &str = "import test from 'node:test'; test('plain',()=>{});";

fn repo() -> Repo {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    gate(&r, "x");
    r
}
fn begin(r: &Repo, args: &[&str]) -> Child {
    let child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    until(|| r.root.join("../started-x").exists());
    child
}
#[track_caller]
fn end(child: Child, code: i32) -> String {
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(code), "{text} {err}");
    text
}
fn revision(r: &Repo) -> i64 {
    r.db()
        .query_row("SELECT coalesce(max(number),0) FROM revisions", [], |r| {
            r.get(0)
        })
        .unwrap()
}
/// The daemon has recorded what the harness just did, as a revision of its own.
#[track_caller]
fn recorded(r: &Repo, act: impl FnOnce()) -> i64 {
    let before = revision(r);
    act();
    until(|| revision(r) > before);
    let mut last = revision(r);
    // macOS tells of a rename in two parts, and each can be a revision.
    while cfg!(target_os = "macos") {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let now = revision(r);
        if now == last {
            break;
        }
        last = now;
    }
    last
}
fn starts(r: &Repo) -> usize {
    fs::read_to_string(r.root.join("../started-x"))
        .unwrap()
        .len()
}
/// The verdict line, the daemon's record and `fullSuite` name one revision.
#[track_caller]
fn agrees(r: &Repo, text: &str, last: i64) {
    let line = format!("completed at revision {last}: no known failures");
    assert!(text.contains(&line), "{line}: {text}");
    let id = text.split_whitespace().nth(1).unwrap();
    let row: (i64, String) = r
        .db()
        .query_row(
            "SELECT revision,end_state FROM checkpoints WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(row, (last, "completed".into()));
    let full = &r.json(&["status", "--json"], 0)["fullSuite"];
    assert_eq!(full["lastCompletedRevision"], last);
    assert_eq!(full["atCurrentRevision"], Value::Bool(true));
}

#[test]
fn a_scratch_file_created_and_removed_keeps_the_verdict() {
    let r = repo();
    let run = begin(&r, &["run", "--all", "--wait", "20000"]);
    recorded(&r, || r.put("scratch.mjs", "export const v = 1;"));
    let last = recorded(&r, || fs::remove_file(r.root.join("scratch.mjs")).unwrap());
    r.put("../done-x", "");
    agrees(&r, &end(run, 0), last);
    assert_eq!(starts(&r), 1);
}

#[test]
fn a_file_that_stays_unread_keeps_the_verdict_and_its_own_forced_runs() {
    let r = repo();
    r.put("../done-x", "");
    r.cli(&["run", "tests", "--wait", "10000"], 0);
    fs::remove_file(r.root.join("../done-x")).unwrap();
    let run = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["run", "--all", "--force", "--wait", "20000"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    until(|| starts(&r) == 2);
    let last = recorded(&r, || r.put("stays.mjs", "export const v = 1;"));
    r.put("../done-x", "");
    let text = end(run, 0);
    agrees(&r, &text, last);
    assert_eq!(starts(&r), 2);
    let id = text.split_whitespace().nth(1).unwrap();
    let owned: i64 = r
        .db()
        .query_row(
            "SELECT count(*) FROM runs WHERE checkpoint_id=? AND end_state='completed'",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(owned, 1);
}

#[test]
fn a_run_started_at_the_newer_revision_is_credited_to_a_forced_checkpoint() {
    let r = repo();
    r.put("squeal.config.json", SLOW);
    r.put("z.test.mjs", PLAIN);
    let run = begin(&r, &["run", "--all", "--force", "--wait", "20000"]);
    let last = recorded(&r, || r.put("stays.mjs", "export const v = 1;"));
    // The slow file starts only now, so its run carries the newer revision.
    r.put("../done-x", "");
    let text = end(run, 0);
    agrees(&r, &text, last);
    let id = text.split_whitespace().nth(1).unwrap();
    let (first, second): (i64, i64) = r
        .db()
        .query_row(
            "SELECT min(revision),max(revision) FROM runs WHERE checkpoint_id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(first < second && second == last, "{first} {second} {last}");
}

#[test]
fn a_second_request_joins_the_checkpoint_the_newer_revision_kept() {
    let r = repo();
    r.put("squeal.config.json", SLOW);
    gate(&r, "z");
    let run = begin(&r, &["run", "--all", "--wait", "20000"]);
    recorded(&r, || r.put("stays.mjs", "export const v = 1;"));
    // The new inventory is published between the two tiers.
    r.put("../done-x", "");
    until(|| r.root.join("../started-z").exists());
    let joined = r.cli(&["run", "--all"], 0);
    r.put("../done-z", "");
    let text = end(run, 0);
    let id = |s: &str| s.split_whitespace().nth(1).unwrap().to_owned();
    assert_eq!(id(&text), id(&joined));
    assert_eq!(starts(&r), 1);
}

#[test]
fn a_group_request_and_its_json_name_the_revision_that_was_read() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    let commit = "git add . && git -c user.name=T -c user.email=t@example.org commit -qm config";
    assert!(r.cmd("sh").args(["-c", commit]).status().unwrap().success());
    gate(&r, "x");
    let json = begin(
        &r,
        &[
            "run", "tests", "--base", "HEAD", "--json", "--wait", "20000",
        ],
    );
    let text = begin(&r, &["run", "tests", "--wait", "20000"]);
    let last = recorded(&r, || r.put("stays.mjs", "export const v = 1;"));
    r.put("../done-x", "");
    let line = format!("completed at revision {last}: no known failures");
    let text = end(text, 0);
    assert!(text.contains(&line), "{text}");
    let json = squeal_json::parse(&end(json, 0)).unwrap();
    assert_eq!(json["revision"], last);
    assert_eq!(json["code"], 0);
    assert_eq!(json["verdict"]["code"], 0);
    let said = json["verdict"]["line"].as_str().unwrap();
    assert!(said.contains(&line), "{said}");
}

/// What a later revision moved, and the request that must then have no verdict.
fn refused(args: &[&str], act: impl FnOnce(&Repo)) {
    let r = Repo::new();
    refuses(&r, PLAIN, args, || act(&r));
}
#[track_caller]
fn refuses(r: &Repo, y: &str, args: &[&str], act: impl FnOnce()) {
    r.put("squeal.config.json", SLOW);
    gate(r, "x");
    r.put("y.test.mjs", y);
    gate(r, "z");
    let run = begin(r, args);
    let last = recorded(r, act);
    // The running tier ends, then the new inventory is published. Nothing
    // waits for the rest of the work: z.test.mjs is held open to the end.
    r.put("../done-x", "");
    let text = end(run, 3);
    let line = format!("revision {last} was recorded after the request's revision 0");
    assert!(text.contains(&line), "{line}: {text}");
    let states: Vec<String> = r
        .db()
        .prepare("SELECT end_state FROM checkpoints")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(states.iter().all(|s| s == "abandoned"), "{states:?}");
    let full = &r.json(&["status", "--json"], 0)["fullSuite"];
    assert!(full["lastCompletedRevision"].is_null());
    r.put("../done-z", "");
}
const FAST: &[&str] = &["run", "--fast", "--wait", "20000"];
const GROUP: &[&str] = &["run", "tests", "--wait", "20000"];

#[test]
fn a_changed_config_has_no_group_verdict() {
    let config = SLOW.replace("**/z.test.mjs", "**/y.test.mjs");
    refused(GROUP, |r| r.put("squeal.config.json", &config));
}
#[test]
fn a_changed_config_has_no_fast_verdict() {
    let config = SLOW.replace("**/z.test.mjs", "**/y.test.mjs");
    let r = Repo::new();
    r.put("squeal.config.json", SLOW);
    gate(&r, "x");
    r.put("y.test.mjs", PLAIN);
    let run = begin(&r, FAST);
    recorded(&r, || r.put("squeal.config.json", &config));
    r.put("../done-x", "");
    let text = end(run, 3);
    assert!(text.contains("was recorded after the request's"), "{text}");
}

/// 032-735, 032-697: a request follows what a later revision moved. Its verdict
/// is of the files as they are then, so a file that only fails now is in it.
#[track_caller]
fn followed(r: &Repo, y: &str, lane: &str, files: &str, fails: &[&str], act: impl FnOnce()) {
    r.put("squeal.config.json", SLOW);
    gate(r, "x");
    r.put("y.test.mjs", y);
    if lane == "--all" {
        gate(r, "z");
    }
    let args: Vec<_> = lane.split(' ').collect();
    let run = begin(r, &[&["run"], &args[..], &["--wait", "20000"]].concat());
    let last = recorded(r, act);
    r.put("../done-x", "");
    r.put("../done-z", "");
    let text = end(run, i32::from(!fails.is_empty()));
    assert!(text.contains(&format!("; {files}, ")), "{files}: {text}");
    if fails.is_empty() {
        let line = format!("completed at revision {last}: no known failures");
        assert!(text.contains(&line), "{line}: {text}");
    }
    for path in fails {
        assert!(
            text.contains(&format!("FAIL  [app] {path}")),
            "{path}: {text}"
        );
    }
    if !lane.starts_with("--") {
        return;
    }
    let id = text.split_whitespace().nth(1).unwrap();
    let row: (i64, String) = r
        .db()
        .query_row(
            "SELECT revision,end_state FROM checkpoints WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(row, (last, "completed".into()));
}
const FAILS: &str = "import test from 'node:test'; test('plain',()=>{throw 1});";

#[test]
fn an_edited_input_counts_with_its_new_key() {
    for lane in ["--all", "--fast", "tests", "tests x.test.mjs y.test.mjs"] {
        let files = if lane == "--all" {
            "3 test files"
        } else {
            "2 test files"
        };
        let r = Repo::new();
        followed(&r, PLAIN, lane, files, &["y.test.mjs"], || {
            r.put("y.test.mjs", FAILS)
        });
        let r = Repo::new();
        followed(&r, FAILS, lane, files, &[], || r.put("y.test.mjs", PLAIN));
    }
}
#[test]
fn a_new_test_file_runs_for_the_checkpoint_too() {
    let r = Repo::new();
    followed(&r, PLAIN, "--all", "4 test files", &["w.test.mjs"], || {
        r.put("w.test.mjs", FAILS)
    });
    let r = Repo::new();
    followed(&r, PLAIN, "tests", "3 test files", &["w.test.mjs"], || {
        r.put("w.test.mjs", FAILS)
    });
}
/// The paths select by what the tests read, also what a new one reads.
#[test]
fn a_new_reader_of_a_named_source_runs_too() {
    let read = |body: &str| format!("import './s.mjs'; {body}");
    let r = Repo::new();
    r.put("s.mjs", "export default 1;");
    let lane = "tests x.test.mjs s.mjs";
    followed(
        &r,
        &read(PLAIN),
        lane,
        "3 test files",
        &["w.test.mjs"],
        || r.put("w.test.mjs", &read(FAILS)),
    );
}
#[test]
fn a_removed_or_renamed_test_file_leaves_the_checkpoint() {
    let r = Repo::new();
    let path = |name: &str| r.root.join(name);
    followed(&r, FAILS, "tests", "1 test file", &[], || {
        fs::remove_file(path("y.test.mjs")).unwrap()
    });
    let r = Repo::new();
    let path = |name: &str| r.root.join(name);
    followed(&r, FAILS, "--all", "2 test files", &[], || {
        fs::remove_file(path("y.test.mjs")).unwrap()
    });
    let r = Repo::new();
    let path = |name: &str| r.root.join(name);
    followed(&r, FAILS, "--all", "3 test files", &["w.test.mjs"], || {
        fs::rename(path("y.test.mjs"), path("w.test.mjs")).unwrap()
    });
}
#[test]
fn a_changed_config_keeps_the_checkpoint_of_all_files() {
    let r = Repo::new();
    let config = SLOW.replace("**/z.test.mjs", "**/y.test.mjs");
    followed(&r, PLAIN, "--all", "3 test files", &[], || {
        r.put("squeal.config.json", &config)
    });
}

#[test]
fn a_changed_install_counts_with_its_new_key() {
    let r = Repo::new();
    let version = |v: &str| {
        r.put(
            "node_modules/dep/package.json",
            &format!(r#"{{"name":"dep","version":"{v}","main":"i.js"}}"#),
        );
        let lock = format!(
            r#"{{"name":"r","lockfileVersion":3,"packages":{{"":{{"name":"r"}},"node_modules/dep":{{"version":"{v}"}}}}}}"#
        );
        r.put("package-lock.json", &lock);
        r.put("node_modules/.package-lock.json", &lock);
    };
    fs::create_dir(r.root.join("node_modules/dep")).unwrap();
    r.put("node_modules/dep/i.js", "module.exports = 1;");
    r.put(".gitignore", "node_modules/\n");
    version("1.0.0");
    let y = "import v from 'dep/package.json' with {type:'json'}; import test from 'node:test'; test('plain',()=>{if(v.version!=='1.0.0')throw 1});";
    followed(&r, y, "--all", "3 test files", &["y.test.mjs"], || {
        version("2.0.0")
    });
}

/// The wait ends, not the checkpoint, and the answer says so.
#[test]
fn a_deadline_says_that_the_checkpoint_goes_on() {
    let r = repo();
    let text = end(begin(&r, &["run", "--all", "--wait", "3000"]), 3);
    let why = "has no verdict: the deadline passed before every test file had a result";
    assert!(text.contains(why), "{text}");
    assert!(
        text.contains("the checkpoint goes on in the daemon"),
        "{text}"
    );
    r.put("../done-x", "");
    let text = r.cli(&["run", "--all", "--wait", "20000"], 0);
    assert!(text.contains("completed at revision 0"), "{text}");
    assert_eq!(starts(&r), 1);
}

/// A forced request needs a run of its own at the new key.
#[test]
fn a_forced_checkpoint_runs_an_edited_file_again() {
    let r = Repo::new();
    r.put("squeal.config.json", SLOW);
    gate(&r, "x");
    gate(&r, "y");
    r.put("../done-y", "");
    let run = begin(&r, &["run", "--all", "--force", "--wait", "20000"]);
    let own = fs::read_to_string(r.root.join("y.test.mjs")).unwrap();
    let last = recorded(&r, || r.put("y.test.mjs", &format!("{own}//")));
    r.put("../done-x", "");
    let text = end(run, 0);
    agrees(&r, &text, last);
    let id = text.split_whitespace().nth(1).unwrap();
    let revision: i64 = r
        .db()
        .query_row(
            "SELECT max(revision) FROM runs WHERE checkpoint_id=? AND test_files LIKE '%y.test.mjs%'",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(revision, last);
}

/// 032-1039. While a test runs, a forced request waits for the daemon to take
/// it. A change in that time makes it a request for the newer revision.
#[test]
fn a_change_before_the_checkpoint_begins_refuses_nothing() {
    let r = repo();
    let first = begin(&r, &["run", "--all", "--wait", "30000"]);
    let forced = begin(&r, &["run", "--all", "--force", "--wait", "30000"]);
    // It has listed the files by then, and asks again and again.
    std::thread::sleep(std::time::Duration::from_secs(2));
    let last = recorded(&r, || r.put("note.txt", "new"));
    r.put("../done-x", "");
    agrees(&r, &end(first, 0), last);
    agrees(&r, &end(forced, 0), last);
    r.stop();
}

/// The same with other settings, which put `z` in the lane in place of `y`.
#[test]
fn a_changed_config_before_a_fast_checkpoint_begins_has_no_verdict() {
    let r = repo();
    r.put("squeal.config.json", SLOW);
    r.put("y.test.mjs", PLAIN);
    r.put("z.test.mjs", PLAIN);
    let first = begin(&r, &["run", "--all", "--wait", "30000"]);
    let forced = begin(&r, &["run", "--fast", "--force", "--wait", "30000"]);
    std::thread::sleep(std::time::Duration::from_secs(2));
    let config = SLOW.replace("**/z.test.mjs", "**/y.test.mjs");
    recorded(&r, || r.put("squeal.config.json", &config));
    r.put("../done-x", "");
    let text = end(forced, 3);
    assert!(text.contains("refused the request (Invalid)"), "{text}");
    end(first, 0);
    r.stop();
}

/// An owed row keeps the requested revision through the stop. The restarted
/// daemon finds the harmless edit and completes at the revision it confirmed.
#[test]
fn an_owed_checkpoint_completes_at_a_harmless_newer_revision_after_a_restart() {
    let r = repo();
    let text = r.cli(&["run", "--all", "--force"], 0);
    let id = text.split_whitespace().nth(1).unwrap();
    until(|| r.root.join("../started-x").exists());
    let row = || {
        r.db()
            .query_row(
                "SELECT revision,end_state FROM checkpoints WHERE id=?",
                [id],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .unwrap()
    };
    let asked = revision(&r);
    r.cli(&["stop"], 0);
    assert_eq!(row(), (asked, None));
    r.put("stays.mjs", "export const v = 1;");
    r.cli(&["start"], 0);
    until(|| starts(&r) == 2);
    assert!(revision(&r) > asked);
    assert_eq!(row(), (asked, None));
    r.put("../done-x", "");
    until(|| row().1.is_some());
    agrees(
        &r,
        &format!(
            "Checkpoint {id} completed at revision {}: no known failures",
            revision(&r)
        ),
        revision(&r),
    );
    assert_eq!(starts(&r), 2);
}

/// Equal keys at the end are not enough: the run that saw the other bytes, or
/// could have, is discarded, and no verdict comes before the file ran again.
/// `recorded` reverts only after the daemon stored the edit as a revision.
fn changed_back(store_both: bool) {
    let r = repo();
    let own = fs::read_to_string(r.root.join("x.test.mjs")).unwrap();
    let edited = format!("{own}//");
    let run = begin(&r, &["run", "--all", "--wait", "20000"]);
    if store_both {
        recorded(&r, || r.put("x.test.mjs", &edited));
        recorded(&r, || r.put("x.test.mjs", &own));
    } else {
        r.put("x.test.mjs", &edited);
        r.put("x.test.mjs", &own);
    }
    r.put("../done-x", "");
    let text = end(run, 0);
    assert!(starts(&r) >= 2, "the first run was credited: {text}");
    let kept: i64 = r
        .db()
        .query_row(
            "SELECT count(*) FROM results WHERE key IS NOT NULL
             AND run_id=(SELECT id FROM runs ORDER BY rowid LIMIT 1)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kept, 0, "the discarded run saved a keyed result");
}
#[test]
fn an_input_changed_and_changed_back_at_once_runs_again() {
    changed_back(false);
}
#[test]
fn an_input_changed_and_changed_back_as_two_revisions_runs_again() {
    changed_back(true);
}

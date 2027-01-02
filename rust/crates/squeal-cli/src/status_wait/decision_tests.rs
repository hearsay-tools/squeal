//! Named waits: the decision follows local validation, not just the proof RPC.
use super::*;
use squeal_states::model::KeyRow;
use squeal_store::repos::TestFileRef;

pub(super) const LIMIT: Duration = Duration::from_millis(2500);
const TICK: Duration = Duration::from_nanos(1);

pub(super) fn current(fail: bool) -> Answer {
    let file = selection::File {
        row: KeyRow {
            test_file: TestFileRef::new("", "x.test.mjs"),
            revision: 1,
            key: Some("new".into()),
            pending: None,
        },
        state: Validity::Current,
        verdict: Some(if fail { "fail" } else { "pass" }),
        seen: None,
        told: false,
        away: None,
        why: None,
        named: true,
        source: false,
        folder: false,
        live: None,
    };
    let mut selected = Selection::of(vec![file]);
    selected
        .paths
        .push(object! {"path"=>"x.test.mjs","kind"=>"test-file","selects"=>1i64});
    let mut failures = vec![];
    if fail {
        let id =
            object! {"kind"=>"test", "project"=>"", "testPath"=>"x.test.mjs", "fullName"=>"bad"};
        failures.push(
            object! {"check"=>id, "validity"=>"current", "summary"=>"broken", "observedAt"=>1i64},
        );
    }
    Answer {
        status: object! {"revision"=>1i64, "testFilesListed"=>true, "knownFailures"=> failures},
        selected,
        outcome: "settled",
        start: Instant::now(),
        edit: None,
        taking: false,
        synced: true,
        asked: vec![],
        alone: false,
        as_of: None,
    }
}

fn output(a: Answer, opts: &Options, after_marker: Duration) -> (u8, String, String) {
    let (mut stdout, mut stderr) = (vec![], vec![]);
    // Resolving the command for display takes us past the deadline. The
    // same clock would report 2525 ms if sampled at that point or later.
    let start = a.start;
    let clock = std::cell::Cell::new(start + after_marker);
    let printed = start + LIMIT + Duration::from_millis(25);
    let mut io = Io {
        cwd: "/".into(),
        env: &|_| {
            clock.set(printed);
            None
        },
        stdout: &mut stdout,
        stderr: &mut stderr,
        origin: start,
        now: 0.,
    };
    let decision = report::decide(&a, opts, || clock.get());
    let code = report::print(&a, opts, &mut io, decision, None);
    assert_eq!(clock.get(), printed);
    (
        code,
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

fn render(a: Answer, wait: Option<Duration>, after_marker: Duration) -> (Value, String) {
    let opts = Options {
        wait,
        paths: vec!["x.test.mjs".into()],
        checks: if a.selected.focus.is_some() {
            vec!["bad".into(), "a name".into()]
        } else {
            vec![]
        },
        json: true,
        ..Options::default()
    };
    let (code, stdout, stderr) = output(a, &opts, after_marker);
    let json = squeal_json::parse(&stdout).unwrap();
    let sel = &json["selection"];
    assert_eq!(json[if wait.is_some() { "wait" } else { "named" }], *sel);
    assert_eq!(sel["code"], i64::from(code));
    (sel.clone(), stderr)
}

pub(super) fn at(a: Answer, after_marker: Duration) -> (Value, String) {
    render(a, Some(LIMIT), after_marker)
}

#[test]
fn a_marker_finishing_at_expiry_cannot_confirm_a_pass() {
    let (_dir, store, _db) = marker_store();
    let mut a = current(false);
    a.synced = store.unchanged(&a.selected);
    let (sel, text) = at(a, LIMIT);
    assert_eq!(sel["outcome"], "timeout", "{sel}");
    assert_eq!(sel["result"], "none");
    assert_eq!(sel["code"], 3);
    assert_eq!(sel["waitedMs"], 2500);
    assert_eq!(sel["reason"], "deadline");
    assert!(yes(&sel["complete"]));
    assert_eq!(sel["testFiles"][0]["verdict"], "pass");
    assert!(
        text.contains("no verdict") && text.contains("deadline"),
        "{text}"
    );
}

#[test]
fn a_late_failure_stays_visible_but_is_not_a_verdict() {
    let mut a = current(true);
    a.selected.unmatched.push("other".into());
    let (sel, text) = at(a, LIMIT + TICK);
    assert_eq!(sel["reason"], "deadline");
    assert_eq!(sel["unmatched"][0], "other");
    assert!(text.contains("other"), "{text}");
    assert_eq!(sel["outcome"], "timeout", "{sel}");
    assert_eq!(sel["result"], "none");
    assert_eq!(sel["code"], 3);
    assert_eq!(sel["testFiles"][0]["verdict"], "fail");
    assert_eq!(sel["verdict"]["failures"]["tests"], 1);
    assert!(text.contains("known failures 1"), "{text}");
}

#[test]
fn delayed_printing_does_not_change_a_timely_failure_with_an_unmatched_path() {
    let mut a = current(true);
    a.selected.unmatched.push("other".into());
    let (sel, text) = at(a, LIMIT - TICK);
    assert_eq!(sel["outcome"], "settled");
    assert_eq!(sel["result"], "fail", "{sel}");
    assert_eq!(sel["code"], 1);
    assert!(text.contains("other"), "{text}");
    assert_eq!(sel["waitedMs"], 2499);
}

#[test]
fn delayed_printing_does_not_redate_a_timely_pass() {
    let (sel, _) = at(current(false), LIMIT - TICK);
    assert_eq!(sel["result"], "pass");
    assert_eq!(sel["waitedMs"], 2499);
}

#[test]
fn even_a_timeout_with_current_rows_must_not_print_a_verdict() {
    let mut a = current(false);
    a.outcome = "timeout";
    let (sel, text) = at(a, LIMIT + Duration::from_millis(12));
    assert_eq!(sel["waitedMs"], 2512);
    assert_eq!(sel["result"], "none", "{text}");
    assert_eq!(sel["code"], 3);
}

#[test]
fn a_focused_failure_is_an_exit_one_only_while_timely() {
    for (time, code, outcome) in [
        (LIMIT - TICK, 1, "focused"),
        (LIMIT, 3, "timeout"),
        (LIMIT + TICK, 3, "timeout"),
    ] {
        let mut a = current(true);
        let count = object! {"failed"=>1i64,"total"=>1i64};
        a.selected.focus =
            Some(object! {"testFiles"=>vec![object! {"path"=>"x.test.mjs","count"=>count}]});
        let (sel, text) = at(a, time);
        assert_eq!(sel["focused"]["testFiles"][0]["count"]["failed"], 1);
        assert_eq!(sel["code"], code);
        assert_eq!(sel["outcome"], outcome);
        if code == 3 {
            assert_eq!(sel["result"], "none");
            assert_eq!(sel["reason"], "deadline");
            assert!(text.contains("--check bad --check 'a name'"), "{text}");
        } else {
            assert_eq!(sel["result"], "fail");
        }
    }
}

#[test]
fn a_late_snapshot_is_still_a_snapshot() {
    for (fail, code) in [(false, 0), (true, 1)] {
        let (sel, _) = render(current(fail), None, LIMIT + TICK);
        assert_eq!(sel["outcome"], "snapshot");
        assert_eq!(sel["code"], code);
    }
}

#[test]
fn a_failure_alongside_pending_work_is_evidence_only() {
    let mut a = current(true);
    let mut other = current(false).selected.files.remove(0);
    other.row.test_file = TestFileRef::new("", "y.test.mjs");
    other.state = Validity::Pending;
    other.verdict = None;
    a.selected.files.push(other);
    a.outcome = "timeout";
    let (sel, text) = at(a, LIMIT);
    assert_eq!(sel["code"], 3);
    assert_eq!(sel["reason"], "pending");
    assert_eq!(sel["testFiles"][0]["verdict"], "fail");
    assert_eq!(sel["testFiles"][1]["state"], "pending");
    assert!(
        text.contains("pending") && text.contains("known failures 1"),
        "{text}"
    );
}

#[test]
fn expiry_keeps_a_real_reason() {
    let mut unmatched = current(false);
    unmatched.selected.unmatched.push("other".into());
    let (sel, _) = at(unmatched, LIMIT);
    assert_eq!(sel["reason"], "unmatched");
    let mut focused = current(false);
    focused.selected.focus =
        Some(object! {"testFiles"=>vec![object! {"count"=>object! {"failed"=>0i64}}]});
    let (sel, _) = at(focused, LIMIT);
    assert_eq!(sel["reason"], "focused");
    assert_eq!(sel["code"], 3);
}

fn marker_store() -> (tempfile::TempDir, Store, rusqlite::Connection) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join(".git/squeal")).unwrap();
    let store = Store::new(root, root, &Options::default()).unwrap();
    let db = rusqlite::Connection::open(&store.paths.store).unwrap();
    db.execute_batch(
        "PRAGMA user_version=1; CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);",
    )
    .unwrap();
    (dir, store, db)
}

#[test]
fn a_publication_after_the_rpc_invalidates_the_marker_even_at_the_same_revision() {
    let (_dir, store, db) = marker_store();
    let mut old = current(true);
    old.selected.files[0].row.key = Some("old".into());
    assert!(store.unchanged(&old.selected));
    let before = object! {"revision"=>1i64,"failed"=>1i64,"total"=>1i64,"heartbeat"=>1i64};
    let proof = object! {"revision"=>1i64,"failed"=>1i64,"total"=>1i64,"heartbeat"=>2i64};
    assert!(same_cut(&before, &proof));
    db.execute(
        "INSERT INTO meta VALUES (?1, 'published')",
        [format!("states-marker.{}", store.id)],
    )
    .unwrap();
    old.synced = store.unchanged(&old.selected);
    assert!(!old.synced);
    old.outcome = "timeout";
    let (sel, _) = at(old, LIMIT);
    assert_eq!(sel["reason"], "unsynced");
    assert_eq!(sel["code"], 3);
}

#[test]
fn a_late_failure_in_text_keeps_its_detail_and_explains_the_timeout() {
    let opts = Options {
        wait: Some(LIMIT),
        paths: vec!["x.test.mjs".into()],
        ..Options::default()
    };
    let (code, text, stderr) = output(current(true), &opts, LIMIT);
    assert_eq!(code, 3);
    assert!(stderr.is_empty(), "{stderr}");
    for word in [
        "FAIL",
        "broken",
        "no verdict",
        "deadline",
        "revision 1",
        "status --wait 2500 x.test.mjs",
    ] {
        assert!(text.contains(word), "{word}: {text}");
    }
    assert!(!text.contains("without a current result"), "{text}");
}

#[test]
fn a_pathless_wait_does_not_get_a_named_deadline() {
    let mut a = current(false);
    a.outcome = "quiet";
    let opts = Options {
        wait: Some(LIMIT),
        json: true,
        ..Options::default()
    };
    let (code, stdout, _) = output(a, &opts, LIMIT + TICK);
    let json = squeal_json::parse(&stdout).unwrap();
    assert_eq!(code, 0);
    assert_eq!(json["wait"]["outcome"], "quiet");
    assert!(json["selection"].is_null());
}

#[test]
fn an_excluded_file_is_named_as_not_run_beside_its_readers() {
    let mut a = current(false);
    a.selected.not_run.push("gone.test.mjs".into());
    let (sel, text) = at(a, LIMIT - TICK);
    assert_eq!(
        (&sel["result"], &sel["reason"]),
        (&"none".into(), &"not-run".into())
    );
    assert_eq!(sel["code"], 3);
    let line = "Named test files have no verdict: Squeal does not run gone.test.mjs, which is not a test file any runner here lists; the test files selected at revision";
    assert!(text.contains(line), "{text}");
    // A failure among the readers is still the verdict.
    let mut a = current(true);
    a.selected.not_run.push("gone.test.mjs".into());
    let (sel, text) = at(a, LIMIT - TICK);
    assert_eq!(
        (&sel["result"], &sel["code"]),
        (&"fail".into(), &1i64.into())
    );
    assert!(
        text.contains("; Squeal does not run gone.test.mjs, "),
        "{text}"
    );
}

#[test]
fn an_excluded_file_and_an_unknown_path_are_told_apart() {
    let mut a = current(false);
    a.selected.files.clear();
    a.selected.unmatched = vec!["gone.test.mjs".into(), "other".into()];
    a.selected.not_run.push("gone.test.mjs".into());
    let (_, text) = at(a, LIMIT - TICK);
    let line = "No verdict: Squeal does not run gone.test.mjs, which is not a test file any runner here lists; no test file's closure holds other";
    assert!(text.contains(line), "{text}");
}

/// 032-587. The header calls an empty list no list.
#[test]
fn an_empty_list_counts_only_where_the_setting_leaves_the_file_out() {
    let empty = || {
        let mut a = current(false);
        a.selected.files.clear();
        a.selected.unmatched = vec!["gone.test.mjs".into()];
        a.selected.not_run = a.selected.unmatched.clone();
        a.status = object! {"revision"=>1i64, "testFilesListed"=>false, "refinedRevision"=>1i64};
        a
    };
    let reason = |a: Answer| at(a, LIMIT - TICK).0["reason"].clone();
    assert_eq!(reason(empty()), "not-run");
    for (key, value) in [
        ("refinedRevision", Value::Null),
        ("runnerPartPending", true.into()),
        ("awaitingInstall", true.into()),
        ("remoteState", "dormant".into()),
    ] {
        let mut a = empty();
        insert(&mut a.status, key, value);
        assert_eq!(reason(a), "unlisted", "{key}");
    }
    let mut a = empty();
    a.selected.failed = true;
    assert_eq!(reason(a), "unlisted", "a runner that failed");
    let mut a = empty();
    a.selected.not_run.clear();
    assert_eq!(reason(a), "unlisted", "a path that no setting explains");
}

/// 032-1416. Only a listed test file is all that a name can ask for.
#[test]
fn beside_a_failed_runner_only_test_files_pass_and_a_known_failure_stays_one() {
    let beside = |fail, kind: Option<&str>| {
        let mut a = current(fail);
        a.selected.failed = true;
        if let Some(kind) = kind {
            let path = object! {"path"=>"src","kind"=>kind,"selects"=>1i64};
            a.selected.paths.push(path);
        }
        a
    };
    let result = |a: Answer, wait| {
        let (json, text) = render(a, wait, LIMIT - TICK);
        let of = |key: &str| json[key].as_str().unwrap_or("").to_owned();
        ((of("result"), of("reason")), text)
    };
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    for wait in [Some(LIMIT), None] {
        assert_eq!(result(beside(false, None), wait).0, pair("pass", ""));
        for (kind, may) in [
            ("source", "may read src;"),
            ("directory", "may lie in src;"),
        ] {
            let (said, text) = result(beside(false, Some(kind)), wait);
            assert_eq!(said, pair("none", "runner-failed"), "{kind}");
            assert!(
                text.contains(may) && text.contains("the test files selected at"),
                "{text}"
            );
            let (said, _) = result(beside(true, Some(kind)), wait);
            assert_eq!(said, pair("fail", ""), "{kind}");
        }
    }
}

/// Its next try can still bring the file. What fails already needs none.
#[test]
fn a_wait_for_a_source_hears_the_next_try_of_a_failed_runner() {
    let awaits = |fail, failed, kind: &str| {
        let mut a = current(fail);
        a.selected.failed = failed;
        a.selected.paths = vec![object! {"path"=>"src","kind"=>kind,"selects"=>1i64}];
        let obs = |now: bool| object! {"failedRetrying"=>now};
        assert!(!a.selected.awaits_runner(&obs(false)));
        a.selected.awaits_runner(&obs(true))
    };
    assert!(awaits(false, true, "source") && awaits(false, true, "directory"));
    assert!(!awaits(false, true, "test-file"));
    assert!(!awaits(true, true, "source"));
    assert!(!awaits(false, false, "source"));
}

/// 032-1425: a list that was confirmed is in doubt again when another one differs.
/// What the first answer says of each file must not pass with the second then.
#[test]
fn an_import_list_that_gets_unconfirmed_meanwhile_ends_the_proof() {
    let seen = |open: i64, taken: i64| match open {
        0 => object! {"revision"=>1i64},
        _ => object! {"revision"=>1i64,"unconfirmed"=>open,"walksTaken"=>taken},
    };
    // Nothing open, or only fewer than before.
    assert!(same_lists(&seen(0, 0), &seen(0, 0)));
    assert!(same_lists(&seen(3, 7), &seen(3, 7)));
    assert!(same_lists(&seen(3, 7), &seen(1, 7)));
    assert!(same_lists(&seen(3, 7), &seen(0, 0)));
    // The first answer knew of none, or as many are open and not the same ones.
    assert!(!same_lists(&seen(0, 0), &seen(3, 7)));
    assert!(!same_lists(&seen(3, 7), &seen(3, 9)));
    assert!(!same_lists(&seen(3, 7), &seen(1, 9)));
}

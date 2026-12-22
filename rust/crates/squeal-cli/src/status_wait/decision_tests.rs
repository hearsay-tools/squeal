//! Named waits: the decision follows local validation, not just the proof RPC.
use super::*;
use squeal_states::model::KeyRow;
use squeal_store::repos::TestFileRef;

const LIMIT: Duration = Duration::from_millis(2500);
const TICK: Duration = Duration::from_nanos(1);

fn current(fail: bool) -> Answer {
    let file = selection::File {
        row: KeyRow {
            test_file: TestFileRef::new("", "x.test.mjs"),
            revision: 1,
            key: Some("new".into()),
            pending: None,
        },
        state: Validity::Current,
        verdict: Some(if fail { "fail" } else { "pass" }),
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
        transitions: 0,
        synced: true,
        asked: vec![],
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
    let code = report::print(a, opts, &mut io, || clock.get());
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
            vec!["bad".into()]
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

fn at(a: Answer, after_marker: Duration) -> (Value, String) {
    render(a, Some(LIMIT), after_marker)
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

#[test]
fn a_publication_after_the_rpc_invalidates_the_marker_even_at_the_same_revision() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join(".git/squeal")).unwrap();
    let store = Store::new(root, root, &Options::default()).unwrap();
    let db = rusqlite::Connection::open(&store.paths.store).unwrap();
    db.execute_batch(
        "PRAGMA user_version=1; CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);",
    )
    .unwrap();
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

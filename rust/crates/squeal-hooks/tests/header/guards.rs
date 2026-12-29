use squeal_hooks::header::*;
use squeal_json::{JsString, Value, object, parse, to_string};
use squeal_text::zone::UTC;

#[test]
fn unproved_failure_and_own_count_are_not_current() {
    let h = Header::decode(&object! {"revision"=>9}, false).unwrap();
    let v = parse(
        r#"{
        "check":{"project":"","kind":"file","testPath":"a"},
        "validity":"current","observedAt":9,"summary":"bad","location":null
    }"#,
    )
    .unwrap();
    let known = [Failure::decode(&v, "failure").unwrap()];
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let w = "w".into();
    let r = super::registration(&h, &known, &w);
    assert!(r.status(&d).is_err());
    assert!(r.render(&d, 10000).is_err());
    let news = News {
        own: Some(Own {
            files: 1,
            owed: 0,
            unknown: 0,
            since: None,
        }),
        ..Default::default()
    };
    assert!(h.parts(&d, Some(news)).is_err());
}

#[test]
fn keyed_command_hold_waits_at_stop_and_is_only_acked_once_shown() {
    let header = parse(
        r#"{
        "revision":7,"daemon":{"state":"alive","lastHeartbeatAt":90000},
        "holds":[{"cause":"command","since":1000,"until":10000,"command":"run","pid":4}]
    }"#,
    )
    .unwrap();
    let h = Header::decode(&header, true).unwrap();
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let probe = |stop, prior_holds: &Value| {
        h.changes(
            &d,
            Boundary {
                stop,
                transitions: false,
                rest: Rest::None,
                prior_live: &Value::Null,
                prior_holds,
                hold_ids: &["one".into()],
                alone: false,
                queued: 0,
                running: 0,
            },
        )
        .unwrap()
    };
    assert!(probe(true, &Value::Null).holds.is_none());
    let shown = probe(false, &Value::Null);
    assert_eq!(
        shown.hold_lines[0],
        "SQUEAL · validation on hold at revision 7: `sq hold` runs `run` (pid 4). Edits are recorded and not run until it exits, at most until 00:00:10; `sq start` ends the hold."
    );
    let mark = shown.holds.unwrap();
    assert_eq!(
        squeal_json::to_string(&mark),
        r#"[{"id":"one","ended":{"cause":"command","command":"run","pid":4}}]"#
    );
    assert!(probe(false, &mark).holds.is_none());
}

const ALIVE: &str = r#"{"state":"alive","lastHeartbeatAt":90000}"#;
const MERGE: &str = r#"{"cause":"merge","revision":7,"since":1,"paths":["a"],"pathCount":1}"#;
const TOLD: &str = r#"{"id":"merge","ended":{"cause":"merge"}}"#;
const HELD: &str = "SQUEAL · validation on hold at revision 7: git lists 1 unmerged path (a). No test runs until git lists none: resolve it and `git add` it, or abort.";

fn says(
    daemon: &str,
    holds: &str,
    before: &str,
    ids: &[JsString],
    alone: bool,
) -> (Vec<String>, Option<String>) {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let header = format!(r#"{{"revision":7,"daemon":{daemon},"holds":[{holds}]}}"#);
    let h = Header::decode(&parse(&header).unwrap(), true).unwrap();
    let boundary = Boundary {
        stop: false,
        transitions: false,
        rest: Rest::None,
        prior_live: &Value::Null,
        prior_holds: &parse(before).unwrap(),
        hold_ids: ids,
        alone,
        queued: 2,
        running: 0,
    };
    let changes = h.changes(&d, boundary).unwrap();
    let lines: Vec<_> = changes
        .hold_lines
        .iter()
        .map(|l| l.to_string_lossy().into_owned())
        .collect();
    (lines, changes.holds.map(|v| to_string(&v)))
}

/// The hook reads settings itself (032-908). A starting engine cannot vouch
/// for the merge record; a live one can, even without a listing (032-1138).
#[test]
fn only_a_live_engine_can_add_a_merge_to_the_settings_hold() {
    let starts = r#"{"state":"down","since":null,"startingSince":90000,"startMark":"start"}"#;
    let stopped = r#"{"state":"down","since":null,"stopped":true}"#;
    let settings = r#"{"cause":"settings","reason":"x"}"#;
    let s = r#"{"id":"s","ended":{"cause":"settings"}}"#;
    for (daemon, alone) in [(ALIVE, true), (starts, false)] {
        // Neither can confirm the end of the merge from a missing row.
        let (lines, mark) = says(daemon, "", &format!("[{TOLD},{s}]"), &[], alone);
        let loads = "SQUEAL · validating again at revision 7: squeal.config.json loads, so edits run their tests again.";
        assert_eq!(lines, [loads]);
        assert_eq!(mark.unwrap(), format!("[{TOLD}]"));
        let ids = ["merge".into(), "s".into()];
        let (lines, mark) = says(daemon, &format!("{MERGE},{settings}"), "[]", &ids, alone);
        let (line, rest) = lines.split_last().unwrap();
        assert!(line.contains("on hold at revision 7: squeal.config.json does not load: x"));
        if daemon == ALIVE {
            assert_eq!(rest, [HELD]);
            assert_eq!(mark.unwrap(), format!("[{TOLD},{s}]"));
        } else {
            assert!(rest.is_empty());
            assert_eq!(mark.unwrap(), format!("[{s}]"));
            assert_eq!(says(daemon, MERGE, "[]", &ids[..1], alone), (vec![], None));
        }
        assert_eq!(
            says(daemon, MERGE, &format!("[{TOLD}]"), &ids[..1], alone),
            (vec![], None)
        );
    }
    assert_eq!(
        says(stopped, "", &format!("[{s}]"), &[], false),
        (vec![], None)
    );
}

/// 0.1.812: `git add` has resolved the conflict on disk, but the live daemon
/// still holds validation until its next index read. The hook sees the same
/// record as before the add; it cannot tell the two cases apart (032-1138).
#[test]
fn a_resolved_merge_still_recorded_is_told_once_until_the_engine_confirms_release() {
    let ids = ["merge".into()];
    let (lines, mark) = says(ALIVE, MERGE, "[]", &ids, true);
    assert_eq!(lines, [HELD]);
    let told = mark.unwrap();
    assert_eq!(told, format!("[{TOLD}]"));
    assert_eq!(says(ALIVE, MERGE, &told, &ids, true), (vec![], None));
    assert_eq!(says(ALIVE, "", &told, &[], true), (vec![], None));
    let (lines, mark) = says(ALIVE, "", &told, &[], false);
    assert_eq!(
        lines,
        [
            "SQUEAL · validating again at revision 7: git lists no unmerged path; 2 test files queued."
        ]
    );
    assert_eq!(mark.as_deref(), Some("null"));
    assert_eq!(says(ALIVE, "", "null", &[], false), (vec![], None));
}

/// Without a listing no own count can be made (032-1076).
#[test]
fn tests_that_are_still_open_are_said_with_their_least_number() {
    let v = parse(
        r#"{"revision":4,"runnerPartPending":true,"listingRunners":["vitest"],
        "daemon":{"state":"alive","lastHeartbeatAt":90000}}"#,
    )
    .unwrap();
    let h = Header::decode(&v, true).unwrap();
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let own = Own {
        files: 3,
        owed: 2,
        unknown: 0,
        since: None,
    };
    let line = |open, own| {
        let news = News {
            open,
            own,
            ..Default::default()
        };
        let line = h.parts(&d, Some(news)).unwrap().line;
        line.unwrap().as_str().unwrap().to_owned()
    };
    let most =
        "Revision 4: at least 2127 test files that recent edits affect are still to be checked. ";
    assert!(line(2127, None).starts_with(most), "{}", line(2127, None));
    let one = "Revision 4: at least 1 test file that recent edits affect is still to be checked. ";
    assert!(line(1, None).starts_with(one), "{}", line(1, None));
    assert!(!line(0, None).contains("checked"));
    // The exact count of a listing goes first.
    assert!(!line(1, Some(own)).contains("checked"));
}

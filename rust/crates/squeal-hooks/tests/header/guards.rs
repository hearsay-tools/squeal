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

/// Of a hook that no engine answers, only the settings are its own evidence (032-908).
#[test]
fn without_an_engine_only_the_hold_for_the_settings_moves() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let says = |daemon: &str, holds: &str, before: &str, ids: &[JsString], alone| {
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
    };
    let alive = r#"{"state":"alive","lastHeartbeatAt":90000}"#;
    let starts = r#"{"state":"down","since":null,"startingSince":90000,"startMark":"start"}"#;
    let stopped = r#"{"state":"down","since":null,"stopped":true}"#;
    let settings = r#"{"cause":"settings","reason":"x"}"#;
    let merge = r#"{"cause":"merge","revision":7,"since":1,"paths":["a"],"pathCount":1}"#;
    let (s, m) = (
        r#"{"id":"s","ended":{"cause":"settings"}}"#,
        r#"{"id":"merge","ended":{"cause":"merge"}}"#,
    );
    for (daemon, alone) in [(alive, true), (starts, false)] {
        // The merge has ended, or begun, for all that this hook knows.
        let (lines, mark) = says(daemon, "", &format!("[{m},{s}]"), &[], alone);
        let loads = "SQUEAL · validating again at revision 7: squeal.config.json loads, so edits run their tests again.";
        assert_eq!(lines, [loads]);
        assert_eq!(mark.unwrap(), format!("[{m}]"));
        let ids = ["merge".into(), "s".into()];
        let (lines, mark) = says(daemon, &format!("{merge},{settings}"), "[]", &ids, alone);
        let [line] = &lines[..] else {
            panic!("{lines:?}")
        };
        assert!(line.contains("on hold at revision 7: squeal.config.json does not load: x"));
        assert_eq!(mark.unwrap(), format!("[{s}]"));
        assert_eq!(
            says(daemon, merge, &format!("[{m}]"), &ids[..1], alone),
            (vec![], None)
        );
        assert_eq!(says(daemon, merge, "[]", &ids[..1], alone), (vec![], None));
    }
    let (lines, mark) = says(stopped, "", &format!("[{s}]"), &[], false);
    assert_eq!((lines, mark), (vec![], None));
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

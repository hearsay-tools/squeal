use squeal_hooks::header::*;
use squeal_json::{Value, object, parse};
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

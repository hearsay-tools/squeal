//! Row 032-19: the shared daemon texts (`daemon.rs`) against what the TypeScript functions print,
//! and the liveness decoder's strictness. The status-work golden replays them through the
//! renderers too.

use squeal_json::JsString;
use squeal_text::daemon::{
    DEATH_CAUSE, Daemon, Death, InFlightRun, InvalidTime, Short, Stop, Stopping, age_text,
    death_text, hold_across_edits_text, late_heartbeat_detail, short_text, start_stopped_text,
    stop_of, stopping_next, stopping_state, stopping_text, until_start_text,
};
use squeal_text::views::TestFileRef;

const T: f64 = 1_765_402_400_000.0;

fn sq() -> JsString {
    "sq".into()
}

#[test]
fn ages_as_typescript() {
    let cases = [
        (0.0, "0 s"),
        (59_499.0, "59 s"),
        (7_199_999.0, "120 min"),
        (7_200_000.0, "2 h"),
        (9_000_000.0, "3 h"),
        (10_800_001.0, "3 h"),
        (-5.0, "0 s"),
        (f64::NAN, "NaN h"),
    ];
    for (ms, text) in cases {
        assert_eq!(age_text(ms), text, "{ms}");
    }
}

#[test]
fn heartbeat_and_start_texts_as_typescript() {
    assert_eq!(
        late_heartbeat_detail(14_000.0, Some(T)).unwrap(),
        "the last one was 14 s ago, at 2025-12-10T21:33:20.000Z; the daemon may be busy or stopped"
    );
    assert_eq!(
        late_heartbeat_detail(8_000_000.0, None).unwrap(),
        "the last one was 2 h ago; the daemon may be busy or stopped"
    );
    assert_eq!(
        start_stopped_text(None).unwrap(),
        "a daemon has been starting, and it may be stopped: no results come until it runs again"
    );
    assert_eq!(
        start_stopped_text(Some(T)).unwrap(),
        "a daemon has been starting since 2025-12-10T21:33:20.000Z, and it may be stopped: no results come until it runs again"
    );
    // TypeScript's `toISOString` throws `RangeError: Invalid time value` past the range.
    assert_eq!(start_stopped_text(Some(1e16)), Err(InvalidTime));
    assert_eq!(late_heartbeat_detail(0.0, Some(f64::NAN)), Err(InvalidTime));
    assert_eq!(
        hold_across_edits_text(&sq()),
        "For a manual run across edits, `sq hold -- <command>` holds validation until the command exits."
    );
    assert_eq!(
        until_start_text(&sq()),
        "stopped until `sq start` (`sq stop --until-start`)"
    );
}

fn files(n: usize) -> Vec<TestFileRef> {
    (0..n)
        .map(|i| TestFileRef {
            project: if i % 2 == 1 { "p" } else { "" }.into(),
            path: format!("t{i}.test.ts").into(),
        })
        .collect()
}

#[test]
fn deaths_as_typescript() {
    assert_eq!(
        death_text(&Death { runs: vec![] }),
        "died without shutting down, between runs"
    );
    let died = Death {
        runs: vec![
            InFlightRun {
                id: "r1".into(),
                revision: 4.0,
                test_files: files(1),
            },
            InFlightRun {
                id: "r2".into(),
                revision: 5.0,
                test_files: files(7),
            },
        ],
    };
    assert_eq!(
        death_text(&died),
        "died without shutting down, during run r1 (revision 4) of t0.test.ts; run r2 (revision 5) of t0.test.ts, [p] t1.test.ts, t2.test.ts, [p] t3.test.ts, t4.test.ts and 2 more"
    );
    assert_eq!(
        DEATH_CAUSE,
        "A SIGKILL, or a test that signals its own process group (`kill(0, ...)`), ends a daemon this way."
    );
}

#[test]
fn stopping_as_typescript() {
    let s = Stopping {
        from: "0.1.1".into(),
        since: T,
        to: None,
        overdue: false,
    };
    let handing = Stopping {
        to: Some("0.1.2".into()),
        ..s.clone()
    };
    let overdue = Stopping {
        overdue: true,
        ..handing.clone()
    };
    assert_eq!(
        stopping_state(&s, None).unwrap(),
        "stopping since 2025-12-10T21:33:20.000Z"
    );
    assert_eq!(
        stopping_state(&overdue, Some("3 s")).unwrap(),
        "handing over from 0.1.1 to 0.1.2 since 2025-12-10T21:33:20.000Z (3 s), past its 130 s bound"
    );
    assert_eq!(
        stopping_next(&s, &sq()),
        "nothing validates until its lock frees"
    );
    assert_eq!(
        stopping_next(&handing, &sq()),
        "0.1.2 serves once the old daemon's lock frees"
    );
    assert_eq!(
        stopping_next(
            &Stopping {
                overdue: true,
                ..s.clone()
            },
            &sq()
        ),
        "`sq start` finishes it"
    );
    assert_eq!(
        stopping_text(&handing, &sq(), Some("1 min")).unwrap(),
        "handing over from 0.1.1 to 0.1.2 since 2025-12-10T21:33:20.000Z (1 min); 0.1.2 serves once the old daemon's lock frees"
    );
    let short = Short {
        version: "0.1.1".into(),
        claimed: "0.1.2".into(),
        since: 0.0,
    };
    assert_eq!(
        short_text(&short, &sq()).unwrap(),
        "the handoff to 0.1.2 ended at 1970-01-01T00:00:00.000Z with a 0.1.1 daemon, which validates; no hook asks it to step down again, and `sq start` of 0.1.2 replaces it"
    );
}

fn daemon(json: &str) -> Result<Daemon, String> {
    Daemon::decode(&squeal_json::parse(json).unwrap(), "daemon").map_err(|e| e.0)
}

#[test]
fn stop_of_reads_a_held_stop_only_without_a_current_start() {
    let down = |extra: &str| daemon(&format!(r#"{{"state":"down","since":null{extra}}}"#)).unwrap();
    assert_eq!(stop_of(None), None);
    assert_eq!(stop_of(Some(&down(""))), None);
    assert_eq!(
        stop_of(Some(&down(r#","stopped":true"#))),
        Some(Stop::UntilEdit)
    );
    assert_eq!(
        stop_of(Some(&down(r#","stopped":true,"untilStart":true"#))),
        Some(Stop::UntilStart)
    );
    assert_eq!(
        stop_of(Some(&down(r#","stopped":true,"startingSince":5"#))),
        None
    );
    let alive = daemon(r#"{"state":"alive","lastHeartbeatAt":1}"#).unwrap();
    assert_eq!(stop_of(Some(&alive)), None);
}

#[test]
fn the_liveness_decoder_is_strict() {
    let full = daemon(
        r#"{"state":"down","since":3,"startingSince":4,"startMark":"spawn","startSlow":true,
        "startStopped":true,"resting":true,"stopped":true,"untilStart":true,
        "died":{"runs":[{"id":"r","revision":2,"testFiles":[{"project":"","path":"a"}]}]},
        "heartbeatLate":{"ageMs":9},"stopping":{"from":"a","since":1,"to":"b","overdue":false}}"#,
    )
    .unwrap();
    let Daemon::Down(d) = full else {
        panic!("down")
    };
    assert!(d.start_stopped && d.until_start && d.resting);
    assert_eq!(d.heartbeat_late, Some(9.0));
    let alive = daemon(
        r#"{"state":"alive","lastHeartbeatAt":1,"late":{"since":7},
        "short":{"of":"a","version":"v","claimed":"c","since":2}}"#,
    )
    .unwrap();
    assert!(alive.is_alive());
    for (bad, path) in [
        (r#"{"state":"gone"}"#, "daemon.state"),
        (r#"{"state":"down"}"#, "daemon.since: missing"),
        (r#"{"state":"down","since":"x"}"#, "daemon.since"),
        (
            r#"{"state":"down","since":null,"stopped":false}"#,
            "daemon.stopped",
        ),
        (
            r#"{"state":"down","since":null,"startMark":"other"}"#,
            "daemon.startMark",
        ),
        (
            r#"{"state":"down","since":null,"died":{"runs":[{"id":"r","revision":"1","testFiles":[]}]}}"#,
            "daemon.died.runs[0].revision",
        ),
        (
            r#"{"state":"alive","lastHeartbeatAt":1,"late":null}"#,
            "daemon.late",
        ),
        (
            r#"{"state":"alive","lastHeartbeatAt":1,"stopping":{"from":"a","since":1}}"#,
            "daemon.stopping.overdue: missing",
        ),
    ] {
        let error = daemon(bad).unwrap_err();
        assert!(error.starts_with(path), "{bad}: {error}");
    }
}

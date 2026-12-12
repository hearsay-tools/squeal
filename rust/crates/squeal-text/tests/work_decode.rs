//! Row 032-19: the work views decode once and fail on a value of the wrong type, naming its
//! path: `null` only where TypeScript's type holds it, `false` never for a literal `true`, a
//! text outside its enum never, and a missing required field never.

use squeal_json::Value;
use squeal_text::decode::Decoded;
use squeal_text::work::focused_views::Focused;
use squeal_text::work::standing::{Outage, Standing, outage_of};
use squeal_text::work::views::{HeldSlot, Hold, Outstanding, WorkSnapshot};

fn parse(json: &str) -> Value {
    squeal_json::parse(json).unwrap()
}

/// Each `(json, path)`: the decode fails, its message starting with `path`.
fn fails<T: std::fmt::Debug>(decode: fn(&Value, &str) -> Decoded<T>, cases: &[(&str, &str)]) {
    for (json, path) in cases {
        let error = decode(&parse(json), "v").expect_err(json);
        assert!(error.0.starts_with(path), "{json}: {}", error.0);
    }
}

#[test]
fn standings_are_strict() {
    fails(
        Standing::decode,
        &[
            (r#"{"kind":"gone"}"#, "v.kind"),
            (r#"{"kind":"listing"}"#, "v.kind"),
            (r#"{"kind":"no-daemon","revision":1}"#, "v.since: missing"),
            (
                r#"{"kind":"stale","verdict":"error","lookupOnly":false}"#,
                "v.verdict",
            ),
            (
                r#"{"kind":"stale","verdict":null,"lookupOnly":0}"#,
                "v.lookupOnly",
            ),
            (
                r#"{"kind":"never-run","lookupOnly":true,"notCurrent":null}"#,
                "v.notCurrent",
            ),
            (r#"{"kind":"timed-out","reason":"r"}"#, "v.load: missing"),
            (
                r#"{"kind":"queued","lane":"l","behind":null,"promoted":"yes"}"#,
                "v.promoted",
            ),
            (
                r#"{"kind":"queued","lane":"l","behind":null,"quietCatchUp":false}"#,
                "v.quietCatchUp",
            ),
            (
                r#"{"kind":"running","lane":"l","since":1,"yields":{"kind":"later"}}"#,
                "v.yields.kind",
            ),
            (
                r#"{"kind":"running","lane":"l","since":1,"setup":{}}"#,
                "v.setup.file: missing",
            ),
            (
                r#"{"kind":"running","lane":"l","since":1,"lastYield":{"at":1,"to":"edit","rule":"cut","remainderMs":1,"files":[],"runStartedAt":1,"runEndedAt":null}}"#,
                "v.lastYield.rule",
            ),
            (
                r#"{"kind":"running","lane":"l","since":1,"overrun":{"path":"p","ranMs":1,"usualMs":1,"deadline":null,"laneWaits":"beside"}}"#,
                "v.overrun.laneWaits",
            ),
            (
                r#"{"kind":"running","lane":"l","since":1,"pool":{"busyCores":1,"cpus":1,"hostSlots":1,"grants":1}}"#,
                "v.pool.since: missing",
            ),
            (r#"{"kind":"slow","pausesOnly":false}"#, "v.pausesOnly"),
            (
                r#"{"kind":"slow","group":{"name":"e2e","at":"later"}}"#,
                "v.group.at",
            ),
            (
                r#"{"kind":"runner","reason":"r","notRun":{"kind":"remote-lost"}}"#,
                "v.notRun.whenLost: missing",
            ),
            (r#"{"kind":"claim","worktree":"w"}"#, "v.until: missing"),
        ],
    );
}

#[test]
fn a_not_run_reason_reads_as_outage_of_reads_it() {
    let outage = |json: &str| outage_of(&parse(json), "r").unwrap();
    assert_eq!(outage(r#"{"kind":"cancelled"}"#), Outage::None);
    assert_eq!(
        outage(r#"{"kind":"remote-lost","whenLost":"local"}"#),
        Outage::None
    );
    assert_eq!(
        outage(r#"{"kind":"not-planned","state":"not connected"}"#),
        Outage::NotConnected
    );
    assert_eq!(
        outage(r#"{"kind":"several","reasons":[{"kind":"pool-full"},{"kind":"remote-refused"}]}"#),
        Outage::Refused
    );
    let error = outage_of(
        &parse(r#"{"kind":"several","reasons":[{"kind":"cancelled"},{"kind":7}]}"#),
        "r",
    )
    .unwrap_err();
    assert!(error.0.starts_with("r.reasons[1].kind"), "{}", error.0);
}

#[test]
fn holds_slots_and_groups_are_strict() {
    fails(
        Hold::decode,
        &[
            (
                r#"{"cause":"merge","since":1,"paths":[],"pathCount":0}"#,
                "v.revision: missing",
            ),
            (
                r#"{"cause":"command","since":1,"command":"c","pid":null,"until":2,"placement":"elsewhere"}"#,
                "v.placement",
            ),
            (
                r#"{"cause":"command","since":1,"command":"c","until":2}"#,
                "v.pid: missing",
            ),
            (
                r#"{"cause":"command","since":1,"command":"c","pid":null,"until":2,"gone":false}"#,
                "v.gone",
            ),
        ],
    );
    fails(
        HeldSlot::decode,
        &[
            (
                r#"{"permits":1,"holders":[{"kind":"gone","permits":1}]}"#,
                "v.holders[0].kind",
            ),
            (
                r#"{"permits":1,"holders":[{"kind":"live","permits":1,"pid":1,"worktreeId":"w","root":null,"since":1}]}"#,
                "v.holders[0].heldMs: missing",
            ),
            (
                r#"{"permits":1,"holders":[{"kind":"stale","permits":1,"pid":1,"worktreeId":"w","since":1,"heldMs":0}]}"#,
                "v.holders[0].root: missing",
            ),
        ],
    );
    fails(
        Outstanding::decode,
        &[
            (
                r#"{"kind":"retry","reason":"load","noResult":false,"runningSince":null}"#,
                "v.elsewhere: missing",
            ),
            (
                r#"{"kind":"retry","reason":"cpu","noResult":false,"runningSince":null,"elsewhere":false}"#,
                "v.reason",
            ),
            (
                r#"{"kind":"retry","reason":"load","noResult":false,"runningSince":null,"elsewhere":false,"waits":{"kind":"running"}}"#,
                "v.waits.since: missing",
            ),
        ],
    );
}

#[test]
fn focused_runs_and_snapshots_are_strict() {
    let focused = r#"{"testFile":{"project":"","path":"a"},"revision":1,"texts":["x"],"startedAt":1,
        "endedAt":null,"end":null,"reason":null,"collected":null,"matched":null,"checks":[],"more":0,
        "applies":true"#;
    let ok = Focused::decode(&parse(&format!("{focused}}}")), "v").unwrap();
    assert_eq!(ok.phase, None);
    let null_phase = Focused::decode(&parse(&format!(r#"{focused},"phase":null}}"#)), "v").unwrap();
    assert_eq!(null_phase.phase, Some(None));
    let cases = [
        (format!(r#"{focused},"phase":"waiting"}}"#), "v.phase"),
        (
            format!(r#"{focused},"outcomes":{{"pass":1,"fail":0}}}}"#),
            "v.outcomes.skip: missing",
        ),
        (
            focused.replace(r#""end":null"#, r#""end":"done""#) + "}",
            "v.end",
        ),
        (focused.replace(r#","more":0"#, "") + "}", "v.more: missing"),
    ];
    for (json, path) in &cases {
        let error = Focused::decode(&parse(json), "v").expect_err(json);
        assert!(error.0.starts_with(path), "{json}: {}", error.0);
    }
    fails(
        WorkSnapshot::decode,
        &[
            (r#"{"revision":1}"#, "v.daemon: missing"),
            (
                r#"{"revision":1,"daemon":{"state":"alive","lastHeartbeatAt":1},"holds":null}"#,
                "v.holds",
            ),
            (
                r#"{"revision":1,"daemon":{"state":"alive","lastHeartbeatAt":1},"checkpoint":{"kind":"full","revision":1,"startedAt":1,"done":0,"total":1}}"#,
                "v.checkpoint.kind",
            ),
            (
                r#"{"revision":1,"daemon":{"state":"alive","lastHeartbeatAt":1},"pendingRetries":{"retries":[],"cpus":8}}"#,
                "v.pendingRetries.loadAverage: missing",
            ),
            (
                r#"{"revision":1,"daemon":{"state":"alive","lastHeartbeatAt":1},"pendingTestFiles":{"running":{"files":[],"omitted":0},"queued":{"files":[],"omitted":0},"onRequest":7}}"#,
                "v.pendingTestFiles.onRequest",
            ),
        ],
    );
}

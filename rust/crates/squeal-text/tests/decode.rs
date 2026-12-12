//! Review Wave 3 N3: every enum text and every literal `true` is checked where a view decodes.
//! A value outside TypeScript's domain fails the decode, with its path; the domain's own values
//! decode.

use squeal_json::Value;
use squeal_text::retry_views::{HoldWait, RecordedFacts, RetryFact};
use squeal_text::views::{
    Activity, DaemonState, GroupTier, HolderKind, SlotHolders, SlowTier, TierHeader,
};

fn json(text: &str) -> Value {
    squeal_json::parse(text).unwrap()
}

fn header(daemon: &str, holder: &str) -> Value {
    json(&format!(
        r#"{{"revision":1,"daemon":{daemon},"slowSlot":{{"permits":1,"holders":[{holder}]}}}}"#
    ))
}

const LIVE: &str = r#"{"kind":"live","permits":1}"#;

#[test]
fn daemon_states_are_alive_or_down() {
    for (state, read) in [("alive", DaemonState::Alive), ("down", DaemonState::Down)] {
        let h = TierHeader::decode(&header(&format!(r#"{{"state":"{state}"}}"#), LIVE), "h");
        assert_eq!(h.unwrap().daemon_state, Some(read));
    }
    for bad in [
        r#"{"state":"bogus"}"#,
        r#"{"state":"Down"}"#,
        r#"{"state":null}"#,
        "{}",
    ] {
        let err = TierHeader::decode(&header(bad, LIVE), "h").unwrap_err();
        assert!(err.0.starts_with("h.daemon.state"), "{bad}: {err}");
    }
}

#[test]
fn holder_kinds_are_the_four_typescript_names() {
    let kinds = [
        ("live", HolderKind::Live),
        ("stale", HolderKind::Stale),
        ("missing", HolderKind::Missing),
        ("unreadable", HolderKind::Unreadable),
    ];
    for (name, kind) in kinds {
        let holders = json(&format!(
            r#"{{"permits":1,"holders":[{{"kind":"{name}","permits":1}}]}}"#
        ));
        assert_eq!(
            SlotHolders::decode(&holders, "s").unwrap().holders[0].kind,
            kind
        );
    }
    for bad in [r#""bogus""#, r#""Live""#, "1", "null"] {
        let holder = format!(r#"{{"kind":{bad},"permits":1}}"#);
        let err = TierHeader::decode(&header(r#"{"state":"alive"}"#, &holder), "h").unwrap_err();
        assert!(
            err.0.starts_with("h.slowSlot.holders[0].kind"),
            "{bad}: {err}"
        );
    }
}

#[test]
fn a_literal_true_refuses_false() {
    let holder = r#"{"kind":"live","permits":1,"self":false}"#;
    let err = TierHeader::decode(&header(r#"{"state":"alive"}"#, holder), "h").unwrap_err();
    assert!(err.0.starts_with("h.slowSlot.holders[0].self"), "{err}");
    let lane =
        r#""testFiles":1,"current":0,"pending":1,"notRun":0,"currentAt":null,"activity":null"#;
    let slow = json(&format!(r#"{{{lane},"pausesOnly":false}}"#));
    assert!(
        SlowTier::decode(&slow, "t")
            .unwrap_err()
            .0
            .starts_with("t.pausesOnly")
    );
    let slow = json(&format!(r#"{{{lane},"pausesOnly":true}}"#));
    assert_eq!(
        SlowTier::decode(&slow, "t").unwrap().pauses_only,
        Some(true)
    );
    let facts = r#""worktreeId":"w","worktreeRoot":null,"revision":1,"loadPerCpu":null"#;
    let bad = json(&format!(r#"{{{facts},"noEarlierPass":false}}"#));
    assert!(
        RecordedFacts::decode(&bad, "f")
            .unwrap_err()
            .0
            .starts_with("f.noEarlierPass")
    );
}

/// A JSON text and whether its decode fails.
type Refusal = (&'static str, fn(&Value) -> bool);

#[test]
fn the_other_enums_refuse_unknown_names() {
    let bad: [Refusal; 5] = [
        (r#"{"kind":"sleeping"}"#, |v| {
            Activity::decode(v, "a").is_err()
        }),
        (r#"{"kind":"waiting","for":"cpu"}"#, |v| {
            Activity::decode(v, "a").is_err()
        }),
        (r#"{"reason":"disk","outcome":"passed"}"#, |v| {
            RetryFact::decode(v, "r").is_err()
        }),
        (r#"{"reason":"load","outcome":"done"}"#, |v| {
            RetryFact::decode(v, "r").is_err()
        }),
        (r#"{"kind":"running","since":1}"#, |v| {
            HoldWait::decode(v, "w").is_err()
        }),
    ];
    for (text, fails) in bad {
        assert!(fails(&json(text)), "{text}");
    }
    let group = r#"{"testFiles":1,"current":0,"pending":1,"notRun":0,"currentAt":null,
        "activity":null,"name":"g","at":"later","after":[],"quietMs":0}"#;
    assert!(
        GroupTier::decode(&json(group), "g")
            .unwrap_err()
            .0
            .starts_with("g.at")
    );
}

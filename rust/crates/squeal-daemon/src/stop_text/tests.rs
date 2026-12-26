use super::*;

#[test]
fn a_lost_or_newer_delivery_keeps_the_decided_header() {
    let block = || Decided {
        revision: 7,
        reason: "hold".into(),
        status: "decided".into(),
    };
    let news = "news".into();
    assert_eq!(block().finish(None), "hold\n\ndecided");
    assert_eq!(block().finish(Some((8, &news))), "hold\n\ndecided");
    assert_eq!(block().finish(Some((7, &news))), "hold\n\nnews");
}

use squeal_hooks::header::Failure;
use squeal_hooks::news::{CheckId, Validity::*};

fn failures() -> Vec<Failure> {
    [Stale, Pending, Current, Unknown]
        .into_iter()
        .enumerate()
        .map(|(i, validity)| Failure {
            check: CheckId::Test {
                project: "app".into(),
                test_path: "a.ts".into(),
                full_name: format!("case {i}").into(),
            },
            validity,
            observed_at: i as f64,
            summary: J::new(),
            location: None,
            frame: None,
            recorded: None,
            recorded_unknown: false,
            unsaved: false,
            changes: None,
        })
        .collect()
}

#[test]
fn current_then_pending_then_earlier_with_exact_observations() {
    let raw = squeal_json::object! {"revision"=>7};
    let header = |fresh| squeal_hooks::header::Header::decode(&raw, fresh).unwrap();
    assert!(known_failures_reason(&header(false), &failures()).is_err());
    assert_eq!(
        known_failures_reason(&header(true), &failures()).unwrap(),
        concat!(
            "Squeal policy stop.blockOnKnownFailures is on and 1 known failure exists at revision 7: [app] a.ts > case 2. ",
            "1 check last failed at an earlier revision and its re-run at revision 7 is pending: [app] a.ts > case 1 (failed at revision 1). ",
            "2 checks last failed at an earlier revision and have no result for the current files: [app] a.ts > case 0 (failed at revision 0), [app] a.ts > case 3 (failed at revision 3)."
        )
    );
    assert!(known_failures_reason(&header(true), &failures()[..2]).is_err());
}

#[test]
fn neither_subjects_nor_commands_are_lossy_or_requoted() {
    let command = J::from("'/space dir/node' '/bin/sq'");
    let mut names = vec![J::from_utf16(vec![0xd800]); 11];
    names[10] = J::from("eleventh");
    let mut list = Names::default();
    for name in names {
        list.add(|| name);
    }
    let text = list.listed();
    assert_eq!(text.units().filter(|&unit| unit == 0xd800).count(), 10);
    assert_eq!(
        text.slice(text.len_utf16() - 11, text.len_utf16()),
        " and 1 more"
    );
    assert_eq!(
        last_hold(&["z", "slow", "a"], &command),
        concat!(
            "This is Stop's last hold this turn: no later Stop in it waits for the z group, the slow tier and the a group, and ",
            "`'/space dir/node' '/bin/sq' run z --wait`, `'/space dir/node' '/bin/sq' run --slow --wait` and ",
            "`'/space dir/node' '/bin/sq' run a --wait` run them and wait for their results."
        )
    );
}

#[test]
fn waited_failure_names_follow_their_owners_and_preserve_utf16() {
    let owners = ["slow", "other", "slow"];
    let required = stop::Required {
        tests: &["other", "slow"],
        untold_tests: &owners,
        ..Default::default()
    };
    let view = stop::View {
        idle: true,
        handoff_ms: Some(0),
        revision: 3,
        ..Default::default()
    };
    let mut slow = stop::Slow::begin(squeal_hooks::Harness::Codex, 0, 0, 0., &required).unwrap();
    let stop::SlowAction::TakeTurn(hold) = slow.poll(0, &view, &required) else {
        panic!()
    };
    let name = J::from_utf16(vec![0xd800]);
    let checks = [
        CheckId::Test {
            project: "project".into(),
            test_path: "a".into(),
            full_name: name.clone(),
        },
        CheckId::Setup {
            project: J::new(),
            test_path: J::new(),
        },
        CheckId::File {
            project: J::new(),
            test_path: "b".into(),
        },
    ];
    let lines = required::failed(&hold, &owners, &checks, &[], None, None).unwrap();
    assert_eq!(lines, [js!["Squeal policy stop.requireSlowSuite is on and the slow tier ran at revision 3: 2 checks fail: [project] a > ",name,", b (file-level)."],
        "Squeal policy checks puts the other group at stop and the other group ran at revision 3: 1 check fails: (global setup).".into()]);
    assert!(required::failed(&hold, &owners, &checks[..2], &[], None, None).is_err());
}

#[test]
fn predecessor_counts_do_not_merge_or_reorder() {
    assert_eq!(
        required::predecessors(&[("z", 2), ("api", 1), ("a", 4)]),
        " They have not started: they run after the z, api and a groups, which have 2, 1 and 4 test files pending."
    );
}

#[test]
fn a_missing_observation_is_not_dated_by_the_decision_and_cannot_turn_stale_into_matched() {
    use crate::stop_facts::{Recorded, RecordedClass, RecordedFailure};
    let mut r = Recorded::default();
    let name = J::from_utf16(vec![0xd800; 310]);
    r.failures.push(RecordedFailure {
        state_index: 0,
        check: CheckId::File {
            project: J::new(),
            test_path: name,
        },
        observed_at: None,
        class: RecordedClass::Stale,
    });
    assert!(recorded::known(7, &r).is_err());
    let name = recorded::subject(&r.failures[0], false);
    assert_eq!(
        name,
        js![
            J::from_utf16(vec![0xd800; 297]),
            "... (observation revision unknown)"
        ]
    );
    r.failures[0].class = RecordedClass::Matched;
    let reason = recorded::known(7, &r).unwrap();
    assert_eq!(reason.units().filter(|&u| u == 0xd800).count(), 310);
}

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
            changes: None,
        })
        .collect()
}

#[test]
fn current_then_pending_then_earlier_with_exact_observations() {
    assert_eq!(
        known(7, &failures()).unwrap(),
        concat!(
            "Squeal policy stop.blockOnKnownFailures is on and 1 known failure exists at revision 7: [app] a.ts > case 2. ",
            "1 check last failed at an earlier revision and its re-run at revision 7 is pending: [app] a.ts > case 1 (failed at revision 1). ",
            "2 checks last failed at an earlier revision and have no result for the current files: [app] a.ts > case 0 (failed at revision 0), [app] a.ts > case 3 (failed at revision 3)."
        )
    );
    assert!(known(7, &failures()[..2]).is_err());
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

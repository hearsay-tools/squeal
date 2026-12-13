use super::policy::{block, delayed};
use super::*;

fn long(active: bool, units: usize) -> Hook {
    let mut hook = delayed(active);
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.command = "x".repeat(units).into();
    hook
}

#[test]
#[ignore = "requires paired Node executables"]
fn policy_overflow_cannot_spend_the_only_hold() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    c.open("main");
    assert_eq!(c.refused(long(true, 4000)), Refusal::TooLarge);
    assert_eq!(c.turn("main").unwrap().0.holds, 0);
    let (text, id) = block(c.request(delayed(true)));
    assert!(text.contains("sq run suite --wait") && text.contains("last hold"));
    assert!(id.is_none());
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn combined_overflow_and_lost_vote_leave_both_news_and_count_owed() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    // Request just x. The still-open y holds while x supplies untold news.
    fs::write(c.f.settings.root.join("y.test.mjs"), "").unwrap();
    let h = c.handle();
    h.evidence(end()).unwrap();
    c.open("main");
    h.request(
        vec![squeal_store::repos::TestFileRef {
            project: "app".into(),
            path: "x.test.mjs".into(),
        }],
        1000,
        end(),
    )
    .unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    assert_eq!(c.refused(long(false, 3000)), Refusal::TooLarge);
    for accepted in [false, true] {
        let (text, id) = block(c.request(delayed(false)));
        assert!(text.contains("y.test.mjs") && text.contains("last hold"));
        assert!(text.contains("red") && text.contains("sq why"));
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
        c.vote("main", id.unwrap(), accepted);
        assert_eq!(c.turn("main").unwrap().0.holds, i64::from(accepted));
    }
    for _ in 0..2 {
        assert!(matches!(
            c.main(false),
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        ));
    }
}

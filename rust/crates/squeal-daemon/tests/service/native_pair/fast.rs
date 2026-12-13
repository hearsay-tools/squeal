use super::*;

#[test]
fn private_fork_departs_without_a_leave_or_a_vote() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let scratch = d.scratch.clone();
    let child = open(&d, &root, start("child", "startup"));
    d.shutdown();
    let hook = event(
        "child",
        None,
        Event::SubagentStop {
            active: false,
            fork: true,
        },
    );
    let client = private(&scratch, &root);
    let (_, Some(stamp)) = client
        .prelude(Operation::Preflight, hook.clone(), &CANCELLED)
        .unwrap()
    else {
        panic!("expected a child")
    };
    assert!(stamp.leave.is_none());
    let answer = private(&scratch, &root)
        .admit(None, Prior::Expected(stamp), hook, &CANCELLED)
        .unwrap();
    assert!(
        matches!(answer.reply(), HookReply::Answer { report: None, answer: Answer::Silent, generation: Some(g) } if g == &child)
    );
    assert!(
        writer::snapshot(&scratch, StoreKind::Main, |tx| key(&root, "child")
            .resolve(tx))
        .unwrap()
        .is_none()
    );
}

use super::*;

#[test]
#[ignore = "requires paired Node executables"]
fn paired_failure_and_renewal_confirm_the_original_seed() {
    let (f, id) = live();
    run(&f, &id, FAIL);
    let h = Harness::ClaudeCode;
    let source = Some("resume".into());
    let g = lifecycle(
        &f,
        h,
        "main",
        Origin::Start {
            source: source.clone(),
        },
    );
    let start = event(h, "main", Some(g), Event::Start { source });
    let tool = event(h, "main", None, Event::PostToolBatch { edited: false });
    for (hook, accepted) in [(&start, false), (&tool, true)] {
        let report = spoken(
            &f,
            &id,
            hook,
            &["Known failures: 1", "current", "FAIL", "works", "sq why"],
        );
        assert_eq!(owed(&f, "main"), Some(false));
        vote(&f, &id, hook, report, accepted);
    }
    assert_eq!(owed(&f, "main"), None);
    for _ in 0..2 {
        assert!(matches!(
            call(&f, &id, tool.clone()),
            Ok(Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            })
        ));
    }
}

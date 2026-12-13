use super::*;

fn live(harness: Harness, wait_ms: u32, test: &str) -> Case {
    let mut f = Fixture::new();
    let s = &mut f.settings;
    s.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    s.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    s.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(&s.node, None).unwrap(),
    );
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let config = format!(
        r#"{{
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}},"lint":{{"enabled":false}},"complexity":{{"enabled":false}},
        "stop":{{"slowWaitMs":{wait_ms}}},"checks":[{{"name":"suite","runner":"nodeTest","at":"stop"}}]
    }}"#
    );
    fs::write(s.root.join("squeal.config.json"), config).unwrap();
    fs::create_dir(s.root.join("node_modules")).unwrap();
    fs::write(s.root.join("x.test.mjs"), test).unwrap();
    let case = Case::new(f, harness);
    case.event(|ctx| {
        let proof = ctx.handle.evidence(end()).unwrap();
        assert!(proof.files[0].required && !proof.files[0].current);
    });
    case
}

const RED: &str = "import test from 'node:test'; test('owed',()=>{throw Error('wrong')});";

#[test]
#[ignore = "requires paired Node executables"]
fn stamped_open_takes_turn_before_antigravity_continue_without_a_run() {
    let c = live(Harness::Antigravity, 0, RED);
    c.handoff(hooks::now().unwrap());
    let Reply::Answer {
        answer: Answer::Continue(text),
        report,
        ..
    } = c.start()
    else {
        panic!("expected continue")
    };
    let text = text.as_str().unwrap();
    assert!(
        text.contains("after 0 s 1 suite test file is still not current at revision"),
        "{text}"
    );
    assert!(text.contains("x.test.mjs. `sq run suite --wait` waits for their results."));
    assert!(text.contains("This is Stop's last hold this turn:"));
    assert!(text.contains("\n\nSQUEAL"), "{text}");
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
    if let Some(report) = report {
        c.vote(report, false);
    }
    silent(c.start());
    c.event(|ctx| assert_eq!(ctx.handle.last().unwrap().notifications, 0));
}

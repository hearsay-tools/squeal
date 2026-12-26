//! The checked-in host and ordered JSON, without TypeScript test fixtures.
use super::fixture::*;
use squeal_engine::outcomes::*;
use squeal_json::{Value, array, object};
use squeal_wire::{HostRunner, Launch, runner::Session};
use std::{path::PathBuf, time::Duration};

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn node_report_through_the_barrier() {
    let mut t = Tree::new("host");
    t.change(
        "test.js",
        r#"require('node:test')('works', () => { throw new Error('broken'); });"#,
    );
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let options = object! { "childEnv"=>object!{}, "process"=>object!{"project"=>object!{
        "name"=>"unit", "node"=>node.to_str().unwrap(), "argv"=>array![], "env"=>object!{}, "include"=>array!["test.js"]
    }}};
    let policy = object! {"observe"=>true,"exclude"=>array![],"excludeProjects"=>array![],"coverage"=>false,"coverageChildren"=>false};
    let root = t.root.canonicalize().unwrap();
    let launch = Launch {
        program: node,
        cwd: root.clone(),
        temp: root.clone(),
        env: Default::default(),
        nice: 0,
        sweeps: false,
        cli: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into(),
    };
    let wait = Duration::from_secs(15);
    let mut host = Session::start(launch, HostRunner::NodeTest, options, policy, wait).unwrap();
    let files = host.test_files(wait).unwrap().wait().unwrap();
    assert_eq!(files.len(), 1);
    t.out
        .start(
            1,
            "wire",
            &t.ledger,
            vec![Selection::new(files[0].clone(), "key", t.inputs())],
        )
        .unwrap();
    let options =
        object! {"runId"=>"wire", "logDir"=>root.join("logs").to_str().unwrap(),"timeoutMs"=>10000};
    let report: Value = host.run(&files, options, wait).unwrap().wait().unwrap();
    let batch = t.finish(1, Completion::Report(&report));
    host.close(wait).unwrap();
    let file = &batch.files[0];
    assert_eq!(file.decision, Decision::Accepted, "{report}");
    assert_eq!(file.transitions[0].kind, Kind::FirstSeenFail, "{report}");
    assert!(
        file.failures[&file.states[0].check]
            .text
            .errors
            .contains("broken")
    );
}

//! The committed CLI, not a reconstruction of host.ts. Rust parity provides Node.
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use squeal_json::{array, object};
use squeal_wire::{BUNDLE_VERSION, Client, Event, HostRunner, Launch, Method, Notice};

const WAIT: Duration = Duration::from_secs(15);

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE: run in Rust parity"]
fn bundled_node_test() {
    let root = std::env::temp_dir().join(format!("wire-host-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let _scratch = Scratch(root.clone());
    let cwd = root.canonicalize().unwrap();
    let temp = cwd.join("my temp");
    fs::create_dir(&temp).unwrap();
    fs::write(
        cwd.join("a.test.mjs"),
        r#"
        import test from 'node:test';
        import assert from 'node:assert/strict';
        import {tmpdir} from 'node:os';
        test('worktree inputs', () => {
            assert.equal(process.cwd(), process.env.EXPECT_ROOT);
            assert.equal(tmpdir(), process.env.EXPECT_TEMP);
            assert.equal(process.env.SQUEAL_NODE, undefined);
        });
    "#,
    )
    .unwrap();
    let program = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let expected = Command::new(&program).arg("--version").output().unwrap();
    let options = object! {
        "childEnv" => object!{},
        "process" => object! {
            "project" => object! {
                "name" => "unit", "node" => program.to_str().unwrap(), "argv" => array![],
                "env" => object!{}, "include" => array!["*.test.mjs"],
            },
            "tempDir" => temp.to_str().unwrap(),
        },
    };
    let launch = Launch {
        program,
        cli: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into(),
        cwd: cwd.clone(),
        temp: temp.clone(),
        env: [
            ("EXPECT_ROOT".into(), cwd.clone().into()),
            ("EXPECT_TEMP".into(), temp.into()),
        ]
        .into(),
    };
    let policy = object! {"observe" => true, "coverage" => false, "coverageChildren" => false, "exclude" => array![], "excludeProjects" => array![], "tierSize" => 1};
    let mut client =
        Client::start(launch, HostRunner::NodeTest, options, policy.clone(), WAIT).unwrap();
    assert_eq!(client.started().version, BUNDLE_VERSION);
    assert_eq!(
        client.started().host.node_version,
        std::str::from_utf8(&expected.stdout).unwrap().trim()
    );
    assert_eq!(client.started().adapter.name, "node-test");
    let files = client
        .request(Method::TestFiles, vec![], WAIT)
        .unwrap()
        .wait()
        .unwrap();
    let file = object! {"project" => "unit", "path" => "a.test.mjs"};
    assert_eq!(
        files,
        array![file],
        "{:?}",
        client.events().try_iter().collect::<Vec<_>>()
    );
    client.notice(Notice::Policy(policy)).unwrap();
    let args = object! {"runId" => "r1", "logDir" => cwd.join("logs").to_str().unwrap(), "timeoutMs" => 10000};
    let run = client
        .request(Method::Run, vec![files, args], WAIT)
        .unwrap();
    let report = run.wait().unwrap();
    let events: Vec<_> = client.events().try_iter().collect();
    assert_eq!(report["end"], "completed", "{report} {events:?}");
    assert!(
        report["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["check"]["fullName"] == "worktree inputs" && r["outcome"] == "pass"),
        "{report} {events:?}"
    );
    assert!(
        events.iter().any(|e| matches!(e, Event::Note { text, .. } if text.as_str().is_some_and(|s| s.contains("a.test.mjs")))),
        "{events:?}"
    );
    client.close(WAIT).unwrap();
}

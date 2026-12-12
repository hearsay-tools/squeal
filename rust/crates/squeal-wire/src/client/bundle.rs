//! The committed CLI, not a reconstruction of host.ts. Rust parity provides Node.
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::{
    BUNDLE_VERSION, Cancel, Client, ClientError, Event, HostRunner, HostStart, Launch, Method,
    Notice, RUNNER_HOST_PROTOCOL,
};
use squeal_json::{array, object};

const WAIT: Duration = Duration::from_secs(15);

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn scratch(name: &str) -> (Scratch, Launch) {
    let root = std::env::temp_dir().join(format!("wire-host-{name}-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root.clone());
    let cwd = root.canonicalize().unwrap();
    let temp = cwd.join("my temp");
    fs::create_dir(&temp).unwrap();
    let program = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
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
            ("TMPDIR".into(), "/wrong".into()),
            ("VITEST_MAX_WORKERS".into(), "3".into()),
        ]
        .into(),
    };
    (scratch, launch)
}

#[test]
#[ignore = "requires SQUEAL_NODE: run in Rust parity"]
fn bundle_refuses_the_wrong_version_or_protocol() {
    for (protocol, version) in [(2, BUNDLE_VERSION), (RUNNER_HOST_PROTOCOL, "0.0.0-wrong")] {
        let (_scratch, launch) = scratch("refusal");
        let handshake = HostStart {
            protocol,
            version: version.into(),
            runner: HostRunner::NodeTest,
            options: object! {},
            policy: object! {},
        };
        let command = launch.command(handshake.runner).unwrap();
        let Err(ClientError::Rejected(e)) = Client::connect(command, handshake, WAIT) else {
            panic!("expected a negative start reply")
        };
        assert_eq!(e.message, format!("runner host of Squeal {BUNDLE_VERSION} (protocol {RUNNER_HOST_PROTOCOL}) refuses a daemon of Squeal {version} (protocol {protocol})").as_str());
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE: run in Rust parity"]
fn bundled_node_test() {
    let (project, launch) = scratch("run");
    let Launch {
        ref cwd,
        ref program,
        ..
    } = launch;
    fs::write(
        cwd.join("a.test.mjs"),
        r#"
        import test from 'node:test';
        import assert from 'node:assert/strict';
        import {tmpdir} from 'node:os';
        test('worktree inputs', async () => {
            if (process.env.WAIT_FOR_STOP) await new Promise(resolve => setTimeout(resolve, 30000));
            assert.equal(process.cwd(), process.env.EXPECT_ROOT);
            assert.equal(tmpdir(), process.env.EXPECT_TEMP);
            assert.equal(process.env.TEMP, process.env.EXPECT_TEMP);
            assert.equal(process.env.TMP, process.env.EXPECT_TEMP);
            assert.equal(process.env.VITEST_MAX_WORKERS, undefined);
            assert.equal(process.env.SQUEAL_VITEST_MAX_WORKERS, '3');
            assert.equal(process.env.SQUEAL_NODE, undefined);
        });
    "#,
    )
    .unwrap();
    let expected = Command::new(program).arg("--version").output().unwrap();
    let options = object! {
        "childEnv" => object!{},
        "process" => object! {
            "project" => object! {
                "name" => "unit", "node" => program.to_str().unwrap(), "argv" => array![],
                "env" => object!{}, "include" => array!["*.test.mjs"],
            },
        },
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
    let args = object! {"runId" => "r1", "logDir" => project.0.join("logs").to_str().unwrap(), "timeoutMs" => 10000};
    let run = client
        .request(Method::Run, vec![files.clone(), args], WAIT)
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
    // Node's adapter finishes an edit-cancelled file. Stop is the stronger
    // signal. Wait for the host to register this run before asking for it.
    let args = object! {
        "runId" => "r2", "logDir" => project.0.join("stop").to_str().unwrap(),
        "timeoutMs" => 10000, "alive" => 20, "childEnv" => object! {"WAIT_FOR_STOP" => "1"},
    };
    let run = client
        .request(Method::Run, vec![files, args], WAIT)
        .unwrap();
    assert_eq!(
        client.events().recv_timeout(WAIT).unwrap(),
        Event::Alive(run.id())
    );
    let cancel = client
        .cancel(run.id(), Cancel::Stop, Some("stop".into()), WAIT)
        .unwrap();
    assert_eq!(cancel.wait().unwrap().as_bool(), Some(true));
    let partial = run.wait().unwrap();
    assert_eq!(partial["end"], "completed", "{partial}");
    assert_eq!(partial["completedFiles"], array![]);
    client.close(WAIT).unwrap();
}

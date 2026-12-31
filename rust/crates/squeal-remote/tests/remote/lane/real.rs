use super::{lifecycle::Here, *};
use squeal_json::{Value, array, object};
use squeal_remote::{
    connect::*, lane::*, provider::*, remote_key::MachineCore, settings::*, summary::LaneState,
};
use squeal_wire::{HostRunner, Method};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn cli() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist/cli/squeal.mjs")
}
pub fn options() -> Value {
    object! {"childEnv"=>object!{},"process"=>object!{"project"=>object!{"name"=>"unit","argv"=>array![],"env"=>object!{},"include"=>array!["*.test.mjs"]},"tempDir"=>"/never/here"}}
}
pub fn policy() -> Value {
    object! {"observe"=>false,"exclude"=>array![],"excludeProjects"=>array![],"coverage"=>false,"coverageChildren"=>false,"tierSize"=>1}
}
pub fn machine() -> MachineCore {
    MachineCore {
        node_version: String::from_utf8(Command::new("node").arg("-v").output().unwrap().stdout)
            .unwrap()
            .trim()
            .into(),
        platform: "different".into(),
        arch: "different".into(),
    }
}
pub fn setup(path: &Path) -> Arc<WorktreeEnv> {
    let d = path.canonicalize().unwrap();
    let home = d.join("there");
    let root = d.join("here");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&root).unwrap();
    crate::script(
        &d.join("ssh"),
        "set -e\ncd \"$HOME\"\nfor cmd; do :; done\nexec sh -c \"$cmd\"",
    );
    let mut path = d.as_os_str().to_os_string();
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap());
    let env = Arc::new(
        WorktreeEnv::new(
            root,
            d.clone(),
            home.clone(),
            "/usr/bin/git".into(),
            None,
            [
                ("PATH".into(), path),
                ("HOME".into(), home.into()),
                ("TMPDIR".into(), d.into()),
            ]
            .into(),
        )
        .unwrap(),
    );
    assert!(
        env.command(env.git())
            .unwrap()
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success()
    );
    fs::write(env.root().join("a.test.mjs"),"import test from 'node:test';import fs from 'node:fs';test('works',()=>fs.writeFileSync('made','ok'));\n").unwrap();
    env
}
pub fn file() -> Value {
    object! {"project"=>"unit","path"=>"a.test.mjs"}
}
pub fn request(env: &WorktreeEnv, id: &str) -> RunRequest {
    RunRequest::new(
        object! {"background"=>true,"timeoutMs"=>15000,"runId"=>id},
        env.temp().join(id),
    )
}
pub fn lane_options(env: &Arc<WorktreeEnv>) -> LaneOptions {
    let launch = Launch::new(
        env.clone(),
        SshTarget {
            destination: "box".into(),
            ssh: Some(env.temp().join("ssh")),
            ..Default::default()
        },
        RemotePlaces {
            node: "node".into(),
            cache: ".cache".into(),
            tree: Some(slot_tree_dir(".cache", "repo", 0)),
        },
        cli(),
        HostRunner::NodeTest,
    );
    let mut config = lane_of(&object! {"target"=>"box"}).unwrap().0;
    config.planning = Planning::Remote;
    config.when_lost = WhenLost::NotRun;
    config.environment_mode = EnvironmentMode::RemoteKey;
    LaneOptions::new(
        env.clone(),
        config,
        machine(),
        Arc::new(Here),
        Arc::new(move |_| {
            Ok(start_remote_host(RemoteHostOptions::new(
                launch.clone(),
                options(),
                policy(),
            ))?)
        }),
    )
}
#[test]
fn a_real_host_proves_a_late_declared_file_once_per_run_and_checks_runtime_files() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = lane_options(&env);
    let asked = Arc::new(AtomicUsize::new(0));
    let n = asked.clone();
    o.hooks.declared_inputs = Arc::new(move |_, id| {
        n.fetch_add(1, SeqCst);
        Some(vec![format!("late-{id}").into()])
    });
    o.hooks.created_by_run = Arc::new(|_| vec!["made".into(), "missing".into()]);
    let verified = Arc::new(AtomicUsize::new(0));
    let v = verified.clone();
    o.verified = Arc::new(move |_| {
        v.fetch_add(1, SeqCst);
    });
    let lane = Lane::new(o);
    let report = lane.first_connect();
    assert_eq!(report.state, LaneState::Ready, "{report:?}");
    assert_eq!(
        lane.plan(Method::TestFiles, vec![]).unwrap(),
        array![file()]
    );
    for id in ["run1", "run2"] {
        let name = format!("late-{id}");
        fs::write(env.root().join(&name), id).unwrap();
        let result = lane.run(&[file()], &request(&env, id)).unwrap();
        assert_eq!(result["remote"], "box", "{result}");
        assert_eq!(result["completedFiles"], array![file()]);
        assert_eq!(
            result["executedCore"]["nodeVersion"].as_str().unwrap(),
            machine().node_version
        );
        assert_eq!(
            result["remoteRuntimeUnmade"],
            array![object! {"testFile"=>file(),"paths"=>array!["missing"]}]
        );
        assert_eq!(
            fs::read_to_string(
                env.home()
                    .join(slot_tree_dir(".cache", "repo", 0))
                    .join("root")
                    .join(name)
            )
            .unwrap(),
            id
        );
    }
    assert_eq!(asked.load(SeqCst), 2);
    assert_eq!(verified.load(SeqCst), 1);
    assert!(lane.report().proven_at.is_some());
    lane.close().unwrap();
}
#[test]
fn ignored_input_runs_here_and_only_the_proven_sibling_carries_remote_provenance() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    fs::write(env.root().join(".gitignore"), "private\n").unwrap();
    fs::write(env.root().join("private"), "secret").unwrap();
    fs::copy(env.root().join("a.test.mjs"), env.root().join("b.test.mjs")).unwrap();
    let mut o = lane_options(&env);
    o.hooks.declared_inputs =
        Arc::new(|f, _| (f["path"] == "b.test.mjs").then(|| vec!["private".into()]));
    let lane = Lane::new(o);
    let b = object! {"project"=>"unit","path"=>"b.test.mjs"};
    let out = lane
        .run(&[file(), b.clone()], &request(&env, "split"))
        .unwrap();
    assert_eq!(out["completedFiles"], array![file(), b.clone()], "{out}");
    assert_eq!(
        out["fileRemotes"],
        array![object! {"testFile"=>file(),"remote"=>"box"}]
    );
    assert_eq!(out["fileCores"].as_array().unwrap().len(), 2);
    fs::write(
        env.root().join("squeal.config.json"),
        r#"{"remote":{"ignoredInputs":"refuse"}}"#,
    )
    .unwrap();
    let out = lane.run(&[b], &request(&env, "refuse")).unwrap();
    assert_eq!(out["notRun"]["kind"], "remote-refused");
    assert!(
        !env.home()
            .join(slot_tree_dir(".cache", "repo", 0))
            .join("root/private")
            .exists()
    );
    lane.close().unwrap();
}
/// 032-551: how the engine's planner counts the run that it sent.
struct Counted {
    queues: bool,
}
impl Permits for Counted {
    fn away(&self) {}
    fn back(&self, _: &RunRequest) -> Option<Option<usize>> {
        assert!(!self.queues, "a run counted as remote started here");
        Some(Some(1))
    }
    fn queues(&self) -> bool {
        self.queues
    }
    fn here(&self) -> bool {
        !self.queues
    }
}
#[test]
fn a_run_counted_as_remote_names_what_it_leaves_for_the_queue() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    fs::write(env.root().join(".gitignore"), "private\n").unwrap();
    fs::write(env.root().join("private"), "secret").unwrap();
    fs::copy(env.root().join("a.test.mjs"), env.root().join("b.test.mjs")).unwrap();
    let mut o = lane_options(&env);
    o.hooks.declared_inputs =
        Arc::new(|f, _| (f["path"] == "b.test.mjs").then(|| vec!["private".into()]));
    let lane = Lane::new(o);
    let b = object! {"project"=>"unit","path"=>"b.test.mjs"};
    let counted = |id: &str, queues| {
        let mut run = request(&env, id);
        run.permits = Some(Arc::new(Counted { queues }));
        run
    };
    // Its proven sibling stays. No failure is told: nothing went wrong.
    let out = lane
        .run(&[file(), b.clone()], &counted("split", true))
        .unwrap();
    assert_eq!(out["completedFiles"], array![file()], "{out}");
    assert_eq!(out["returned"], array![b.clone()], "{out}");
    assert_eq!(out["notRun"]["kind"], "cancelled", "{out}");
    assert_eq!(out["failure"], squeal_json::Value::Null, "{out}");
    // Alone it is not a refusal by the remote machine, whatever `whenLost` is.
    let out = lane
        .run(std::slice::from_ref(&b), &counted("alone", true))
        .unwrap();
    assert_eq!(out["returned"], array![b.clone()], "{out}");
    assert_eq!(out["notRun"]["kind"], "cancelled", "{out}");
    // The planner then starts it here, and the lane does not send it again.
    let out = lane
        .run(&[file(), b.clone()], &counted("here", false))
        .unwrap();
    assert_eq!(out["completedFiles"], array![file(), b], "{out}");
    assert!(
        out.get("remote").is_none() && out.get("fileRemotes").is_none(),
        "{out}"
    );
    lane.close().unwrap();
}
#[test]
fn relists_until_first_listing_and_checks_node_pins_again_after_a_proven_run() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = lane_options(&env);
    fs::write(env.root().join(".node-version"), &o.machine.node_version).unwrap();
    o.machine.node_version = "v19.0.0".into();
    let lane = Lane::new(o);
    lane.first_connect();
    let changed = object! {"path"=>"a.test.mjs","kind"=>"change"};
    assert_eq!(
        lane.invalidate(std::slice::from_ref(&changed)).unwrap()["relist"],
        squeal_json::Value::Bool(true)
    );
    lane.plan(Method::TestFiles, vec![]).unwrap();
    assert!(lane.invalidate(&[changed]).unwrap().get("relist").is_none());
    assert_eq!(
        lane.run(&[file()], &request(&env, "good")).unwrap()["remote"],
        "box"
    );
    fs::write(env.root().join(".node-version"), "999.0.0\n").unwrap();
    let out = lane.run(&[file()], &request(&env, "wrong")).unwrap();
    assert_eq!(out["notRun"]["kind"], "remote-refused", "{out}");
    assert_eq!(lane.report().state, LaneState::Refused);
    lane.close().unwrap();
}

use super::{lifecycle::Here, real::*, *};
use squeal_remote::{
    daemon_lane::*, disk_check::DiskProbe, dormant::is_dormant, exec_host::*, settings::*,
};
use squeal_wire::Method;
use squeal_worktree::WorktreeEnv;
use std::{fs, sync::Mutex};
fn settings(env: &WorktreeEnv, entry: &str, pools: &str) {
    let path = pools_settings_path(env);
    assert!(path.starts_with(env.temp()));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        path,
        format!(
            r#"{{"repositories":{{"{}":{entry}}},"pools":{{{pools}}}}}"#,
            env.root().display()
        ),
    )
    .unwrap();
    assert_eq!(load_remote_settings(env).note(), None);
}
fn daemon(env: &Arc<WorktreeEnv>) -> DaemonOptions {
    let mut o = DaemonOptions::new(env.clone(), env.root().join(".git"), machine(), Some(cli()));
    o.probe = Arc::new(|_| {
        Ok(DiskProbe {
            median_ms: 1.,
            samples_ms: vec![1.],
        })
    });
    o
}
fn spec() -> LaneSpec {
    LaneSpec::new(
        RemoteRunner::NodeTest,
        Arc::new(Here),
        options(),
        Arc::new(policy),
    )
}
const BOX: &str = r#"{"target":"box","runners":"all","planning":"remote","whenLost":"not-run","environmentMode":"remote-key","start":"on-demand"}"#;
#[test]
fn dormant_to_proven_to_released_carries_the_verified_machine() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    settings(&env, BOX, "");
    let records = Arc::new(Mutex::new(
        std::collections::HashMap::<String, String>::new(),
    ));
    let build = || {
        let mut o = daemon(&env);
        let r = records.clone();
        o.get_meta = Arc::new(move |key| r.lock().unwrap().get(key).cloned());
        let w = records.clone();
        o.set_meta = Arc::new(move |key, value| {
            w.lock().unwrap().insert(key, value);
        });
        create_daemon_remote(o).unwrap().unwrap()
    };
    let remote = build();
    let runner = remote.wrap(spec());
    assert!(remote.dormant());
    assert!(remote.summary().contains("dormant:"));
    remote.wake();
    assert!(!remote.dormant());
    assert_eq!(
        runner.plan(Method::TestFiles, vec![]).unwrap(),
        squeal_json::array![file()]
    );
    let out = runner.run(&[file()], &request(&env, "there-run")).unwrap();
    assert_eq!(out["remote"], "box", "{out}");
    assert!(remote.summary().contains("proven"), "{}", remote.summary());
    assert!(
        records
            .lock()
            .unwrap()
            .keys()
            .any(|s| s.starts_with("remote-machine:"))
    );
    remote.begin_exit();
    runner.close().unwrap();
    remote.release().unwrap();
    let next = build();
    assert!(is_dormant(&next.summary()));
    assert!(next.summary().contains(", dormant)"));
    next.release().unwrap();
}
#[test]
fn a_named_pool_dispatches_only_after_binding_and_handles_exec() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    settings(
        &env,
        r#"{"stack":["lab"],"start":"on-demand"}"#,
        &format!(r#""lab":{BOX}"#).replace(",\"start\":\"on-demand\"", ""),
    );
    let remote = create_daemon_remote(daemon(&env)).unwrap().unwrap();
    let runner = remote.wrap(spec());
    assert_eq!(
        runner
            .plan(Method::TestFiles, vec![])
            .unwrap_err()
            .reason
            .unwrap()["kind"],
        "unbound"
    );
    assert_eq!(
        runner.run(&[file()], &request(&env, "before")).unwrap()["notRun"]["call"],
        "run"
    );
    remote.wake();
    assert_eq!(
        runner.plan(Method::TestFiles, vec![]).unwrap(),
        squeal_json::array![file()]
    );
    let begin = remote.exec_begin("token").unwrap();
    assert_eq!(begin.json()["pool"], "lab", "{}", begin.json());
    assert!(!matches!(remote.exec_end("token"), ExecEndOutcome::None(_)));
    runner.close().unwrap();
    remote.release().unwrap();
}

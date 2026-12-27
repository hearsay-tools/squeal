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
#[test]
fn disk_refusal_holds_even_on_reach_now_then_rechecks_and_recovers_once() {
    use std::sync::atomic::AtomicI64;
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    settings(
        &env,
        &BOX.replace(
            "\"target\"",
            r#""diskCheck":{"onSlowDisk":"refuse"},"target""#,
        ),
        "",
    );
    let mut o = daemon(&env);
    let clock = Arc::new(AtomicI64::new(1_800_000_000_000));
    let c = clock.clone();
    o.now = Arc::new(move || c.load(SeqCst));
    let probes = Arc::new(AtomicUsize::new(0));
    let n = probes.clone();
    o.probe = Arc::new(move |_| {
        let ms = if n.fetch_add(1, SeqCst) == 0 { 25. } else { 1. };
        Ok(DiskProbe {
            median_ms: ms,
            samples_ms: vec![ms],
        })
    });
    let recovered = Arc::new(AtomicUsize::new(0));
    let r = recovered.clone();
    o.hooks.recovered = Arc::new(move || {
        r.fetch_add(1, SeqCst);
    });
    let notes = Arc::new(Mutex::new(Vec::new()));
    let out = notes.clone();
    o.note = Arc::new(move |text, topic| {
        out.lock()
            .unwrap()
            .push((text.to_owned(), topic.to_owned()))
    });
    let remote = create_daemon_remote(o).unwrap().unwrap();
    let runner = remote.wrap(spec());
    remote.wake();
    let run = |id| runner.run(&[file()], &request(&env, id)).unwrap();
    assert_eq!(run("slow")["notRun"]["kind"], "remote-refused");
    let next = runner.lane().unwrap().report().next_check_at.unwrap();
    assert!(remote.summary().contains("disk measured again"));
    clock.store(next - 1, SeqCst);
    remote.reach_now();
    assert_eq!(run("held")["notRun"]["kind"], "remote-refused");
    assert_eq!(probes.load(SeqCst), 1);
    clock.store(next, SeqCst);
    assert_eq!(run("recheck")["remote"], "box");
    assert_eq!(recovered.load(SeqCst), 1);
    assert_eq!(probes.load(SeqCst), 2);
    assert!(
        notes
            .lock()
            .unwrap()
            .iter()
            .any(|(s, t)| t == REMOTE_DISK_TOPIC && s.contains("within its limit again"))
    );
    remote.close_with(|| runner.close()).unwrap();
    remote.release().unwrap();
}
#[test]
fn exit_during_start_never_opens_the_second_host() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    settings(&env, &BOX.replace("on-demand", "eager"), "");
    let mut o = daemon(&env);
    let (signal, recv) = std::sync::mpsc::channel();
    let barrier = Arc::new(std::sync::Barrier::new(2));
    let wait = barrier.clone();
    o.start_host = Arc::new(move |opts| {
        signal.send(opts.launch.runner).unwrap();
        wait.wait();
        Err("stopped".into())
    });
    let remote = create_daemon_remote(o).unwrap().unwrap();
    let mut jest = spec();
    jest.runner = RemoteRunner::Jest;
    let first = remote.wrap(jest.clone());
    assert_eq!(
        recv.recv_timeout(Duration::from_secs(5)).unwrap(),
        squeal_wire::HostRunner::Jest
    );
    let second = remote.wrap(jest);
    remote.begin_exit();
    barrier.wait();
    remote.release().unwrap();
    assert!(recv.try_recv().is_err());
    for runner in [first, second] {
        assert_eq!(
            runner
                .plan(Method::TestFiles, vec![])
                .unwrap_err()
                .reason
                .unwrap()["kind"],
            "lane-closed"
        )
    }
}
#[test]
fn remote_key_marks_excluded_tiers_here_and_does_not_open_a_per_pass_lane() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    settings(&env, BOX, "");
    let remote = create_daemon_remote(daemon(&env)).unwrap().unwrap();
    let mut fast = spec();
    fast.runner = RemoteRunner::Vitest;
    for id in ["slow:unit", "group:other", "beside:vitest"] {
        let r = remote.wrap(fast.clone().vitest(Some((id, Arc::new(Here)))));
        assert!(r.lane().is_none());
        let out = r.run(&[file()], &request(&env, id)).unwrap();
        assert_eq!(out["executedCore"]["arch"], "different");
        r.close().unwrap()
    }
    assert!(remote.dormant());
    remote.release().unwrap();
}
#[test]
fn policy_forbids_a_legacy_remote_but_allows_the_local_pool() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    settings(&env, BOX, "");
    fs::write(
        env.root().join("squeal.config.json"),
        r#"{"remote":{"allowed":false}}"#,
    )
    .unwrap();
    assert!(create_daemon_remote(daemon(&env)).unwrap().is_none());
    settings(
        &env,
        r#"{"stack":["lab","here"],"start":"on-demand"}"#,
        r#""lab":{"target":"box"},"here":{"provider":"local"}"#,
    );
    let remote = create_daemon_remote(daemon(&env)).unwrap().unwrap();
    remote.wake();
    assert!(
        remote.summary().contains("forbidden"),
        "{}",
        remote.summary()
    );
    assert!(matches!(
        remote.exec_begin("a").unwrap(),
        ExecBeginOutcome::Local(_)
    ));
    remote.release().unwrap();
}
#[test]
fn a_sleeping_command_machine_reopens_the_host_before_the_next_run() {
    use squeal_remote::machine_share::SleepOutcome;
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    command_machine(&env, "");
    let remote = create_daemon_remote(daemon(&env)).unwrap().unwrap();
    let r = remote.wrap(spec());
    remote.wake();
    let run = |id| {
        let report = r.run(&[file()], &request(&env, id)).unwrap();
        assert_eq!(report["remote"], "cmd:one", "{report}")
    };
    run("one");
    r.plan(Method::TestFiles, vec![]).unwrap();
    let lane = r.lane().unwrap();
    let (listed, generation) = lane.listed_machine().unwrap();
    let machine = listed.upgrade().unwrap();
    assert!(!machine.slept(generation));
    assert!(matches!(
        remote.sleep_remote().unwrap(),
        SleepOutcome::Slept { .. }
    ));
    assert!(remote.summary().contains("sleeping"));
    assert!(lane.asleep_on(&listed) && machine.slept(generation));
    assert!(!machine.slept(generation + 1));
    run("two");
    assert!(!machine.slept(generation));
    remote.close_with(|| r.close()).unwrap();
    let calls = fs::read_to_string(env.home().join("calls")).unwrap();
    assert_eq!(calls.matches("allocated").count(), 1);
    assert_eq!(calls.matches("wake").count(), 1);
}
#[test]
fn a_loss_told_while_another_lane_connects_does_not_end_that_connect() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    settings(&env, BOX, "");
    let mut o = daemon(&env);
    let machine = Arc::new(Mutex::new(
        None::<Arc<squeal_remote::machine_share::SharedMachine>>,
    ));
    let starts = Arc::new(AtomicUsize::new(0));
    let (late, count, start) = (machine.clone(), starts.clone(), o.start_host.clone());
    o.start_host = Arc::new(move |mut opts| {
        count.fetch_add(1, SeqCst);
        if let Some(machine) = late.lock().unwrap().take() {
            let check = opts.disk_check.take().unwrap();
            opts.disk_check = Some(Box::new(move || {
                machine.lost().unwrap();
                check()
            }));
        }
        start(opts)
    });
    let remote = create_daemon_remote(o).unwrap().unwrap();
    let (first, second) = (remote.wrap(spec()), remote.wrap(spec()));
    remote.wake();
    first.plan(Method::TestFiles, vec![]).unwrap();
    let (listed, _) = first.lane().unwrap().listed_machine().unwrap();
    *machine.lock().unwrap() = listed.upgrade();
    let out = second.run(&[file()], &request(&env, "beside")).unwrap();
    assert_eq!(out["remote"], "box", "{out}");
    assert_eq!(starts.load(SeqCst), 3);
    remote
        .close_with(|| first.close().and(second.close()))
        .unwrap();
    remote.release().unwrap();
}
#[test]
fn a_disk_probe_that_fails_costs_no_second_connect() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    settings(&env, BOX, "");
    let mut o = daemon(&env);
    let probes = Arc::new(AtomicUsize::new(0));
    let n = probes.clone();
    o.probe = Arc::new(move |_| {
        n.fetch_add(1, SeqCst);
        Err("no answer in time".into())
    });
    let starts = Arc::new(AtomicUsize::new(0));
    let (count, start) = (starts.clone(), o.start_host.clone());
    o.start_host = Arc::new(move |opts| {
        count.fetch_add(1, SeqCst);
        start(opts)
    });
    let remote = create_daemon_remote(o).unwrap().unwrap();
    let runner = remote.wrap(spec());
    remote.wake();
    let out = runner.run(&[file()], &request(&env, "unmeasured")).unwrap();
    assert_eq!(out["remote"], "box", "{out}");
    assert_eq!((starts.load(SeqCst), probes.load(SeqCst)), (1, 1));
    remote.close_with(|| runner.close()).unwrap();
    remote.release().unwrap();
}

fn command_machine(env: &WorktreeEnv, extra: &str) {
    let command = r#""provider":"command","providerConfig":{
 "acquire":["/bin/sh","-c","echo allocated >> \"$HOME/calls\"; echo '{\"v\":1,\"id\":\"one\",\"destination\":\"box\",\"sleepOnIdle\":true}'"],
 "sleep":["/bin/sh","-c","echo sleep >> \"$HOME/calls\""],
 "wake":["/bin/sh","-c","echo wake >> \"$HOME/calls\""],
 "release":["/bin/sh","-c","echo release >> \"$HOME/calls\""]}"#;
    let command = &format!("{extra}{command}");
    settings(env, &BOX.replace(r#""target":"box""#, command), "");
}

#[test]
fn a_run_sharing_a_listing_lane_still_counts_as_activity() {
    use std::sync::atomic::AtomicI64;
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    command_machine(&env, r#""idleSleepMinutes":0.01,"#);
    let clock = Arc::new(AtomicI64::new(0));
    let c = clock.clone();
    let mut o = daemon(&env);
    o.now = Arc::new(move || c.load(SeqCst));
    let remote = create_daemon_remote(o).unwrap().unwrap();
    let spec = spec();
    let scope = spec.retry.clone();
    let r = remote.wrap(spec);
    remote.wake();
    r.plan(Method::TestFiles, vec![]).unwrap();
    let permit = remote.listing_retry().unwrap();
    scope.set(Some(&permit));
    clock.store(500, SeqCst);
    let report = r.run(&[file()], &request(&env, "overlap")).unwrap();
    assert_eq!(report["remote"], "cmd:one", "{report}");
    clock.store(601, SeqCst);
    drop(permit);
    std::thread::sleep(std::time::Duration::from_millis(800));
    let slept = || {
        fs::read_to_string(env.home().join("calls"))
            .unwrap()
            .contains("sleep")
    };
    assert!(!slept());
    clock.store(1101, SeqCst);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
    while !slept() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    remote.close_with(|| r.close()).unwrap();
}

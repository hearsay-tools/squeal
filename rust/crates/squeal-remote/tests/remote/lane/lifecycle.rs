use super::*;
use squeal_json::{Value, array, object};
use squeal_remote::{
    connect::*, lane::*, machine_share::*, remote_key::MachineCore, settings::*, summary::LaneState,
};
use squeal_wire::Method;
use squeal_worktree::WorktreeEnv;
use std::sync::{OnceLock, Weak, atomic::AtomicI64};

pub struct Here;
impl Adapter for Here {
    fn call(&self, m: Method, _: Vec<Value>) -> Result<Value> {
        match m {
            Method::Environment => Ok(array![]),
            Method::Closure => Ok(object! {"paths"=>array![]}),
            Method::Invalidate => Ok(object! {"recreatedProjects"=>array![]}),
            _ => Err("unexpected local call".into()),
        }
    }
    fn run(&self, files: &[Value], _: &RunRequest) -> Result<Value> {
        Ok(
            object! {"completedFiles"=>files,"end"=>"completed","results"=>array![],"fileErrors"=>array![],"failure"=>Value::Null},
        )
    }
}
pub fn env(d: &std::path::Path) -> Arc<WorktreeEnv> {
    Arc::new(
        WorktreeEnv::new(
            d.into(),
            d.into(),
            d.into(),
            "/usr/bin/git".into(),
            None,
            [
                ("PATH".into(), std::env::var_os("PATH").unwrap()),
                ("HOME".into(), d.into()),
            ]
            .into(),
        )
        .unwrap(),
    )
}
/// 032-1282: they are extra, however many come. A run asks as before.
#[test]
fn tries_for_waits_do_not_move_the_next_one() {
    let d = tempfile::tempdir().unwrap();
    let n = Arc::new(AtomicUsize::new(0));
    let clock = Arc::new(AtomicI64::new(1_000));
    let (count, now) = (n.clone(), clock.clone());
    let mut config = lane_of(&object! {"target"=>"box"}).unwrap().0;
    config.planning = Planning::Remote;
    config.when_lost = WhenLost::NotRun;
    let mut opts = LaneOptions::new(
        env(d.path()),
        config,
        MachineCore::default(),
        Arc::new(Here),
        Arc::new(move |_| {
            count.fetch_add(1, SeqCst);
            Err(Error::Other("offline".into()).into())
        }),
    );
    opts.eager = false;
    opts.now = Arc::new(move || now.load(SeqCst));
    let lane = Lane::new(opts);
    assert_eq!(lane.first_connect().retry_at, Some(31_000));
    for tries in 2..=5 {
        clock.fetch_add(1_000, SeqCst);
        lane.reach_for_wait();
        assert_eq!(lane.first_connect().retry_at, Some(31_000));
        assert_eq!(n.load(SeqCst), tries);
        assert!(!lane.has_prospect());
    }
    clock.store(31_000, SeqCst);
    assert!(lane.has_prospect());
    let _ = lane.plan(Method::TestFiles, vec![]);
    assert_eq!(lane.report().retry_at, Some(91_000));
    lane.reach_now();
    assert_eq!(lane.first_connect().retry_at, Some(151_000));
    assert_eq!(n.load(SeqCst), 7);
    // One that comes when the lane is due stands for its own try.
    clock.store(151_000, SeqCst);
    lane.reach_for_wait();
    assert_eq!(lane.first_connect().retry_at, Some(451_000));
    lane.close().unwrap();
}

/// 032-1323: "unreachable" is told before the thread of that try has ended. Who asks
/// then gets a try, and the end of the first one does not pass for that of the second.
#[test]
fn an_ask_right_after_a_lost_connect_is_a_try() {
    let d = tempfile::tempdir().unwrap();
    let n = Arc::new(AtomicUsize::new(0));
    let (count, asker) = (n.clone(), Arc::new(OnceLock::<Weak<Lane>>::new()));
    let (go, held) = std::sync::mpsc::channel::<()>();
    let held = std::sync::Mutex::new(held);
    let mut opts = LaneOptions::new(
        env(d.path()),
        lane_of(&object! {"target"=>"box"}).unwrap().0,
        MachineCore::default(),
        Arc::new(Here),
        Arc::new(move |_| {
            if count.fetch_add(1, SeqCst) == 1 {
                held.lock().unwrap().recv().unwrap();
            }
            Err(Error::Other("offline".into()).into())
        }),
    );
    opts.eager = false;
    let (said, tries) = (asker.clone(), n.clone());
    opts.log = Arc::new(move |line| {
        if line.contains("offline") && tries.load(SeqCst) == 1 {
            let lane = said.get().unwrap().upgrade().unwrap();
            assert_eq!(lane.report().state, LaneState::Unreachable);
            lane.reach_for_wait();
        }
    });
    let told = Arc::new(AtomicUsize::new(0));
    let note = told.clone();
    opts.note = Arc::new(move |line, _| {
        note.fetch_add(line.contains("unreachable since").into(), SeqCst);
    });
    let lane = Lane::new(opts);
    asker.set(Arc::downgrade(&lane)).unwrap();
    let later = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        go.send(())
    });
    assert_eq!(lane.first_connect().state, LaneState::Unreachable);
    assert_eq!(n.load(SeqCst), 2);
    assert_eq!(told.load(SeqCst), 2, "each try is told");
    later.join().unwrap().unwrap();
    lane.close().unwrap();
}

/// 032-1323: the shared connection is closed before the loss is told. A try that is
/// made on that news would lose its own connection to it.
#[test]
fn a_lost_connect_closes_the_shared_connection_before_it_is_told() {
    // The name of a socket must be short.
    let d = tempfile::tempdir_in("/tmp").unwrap();
    let dir = d.path().canonicalize().unwrap();
    let vars = [(
        "PATH".into(),
        format!("{}:/usr/bin:/bin", dir.display()).into(),
    )];
    let env = Arc::new(
        WorktreeEnv::new(
            dir.clone(),
            dir.clone(),
            dir.clone(),
            "/usr/bin/git".into(),
            None,
            vars.into_iter()
                .chain([("HOME".into(), dir.clone().into())])
                .collect(),
        )
        .unwrap(),
    );
    let closes = r#"cd "$HOME"; : > closing; while [ ! -e go ]; do sleep 0.01; done"#;
    crate::script(&dir.join("ssh"), closes);
    let config = lane_of(&object! {"target"=>"box"}).unwrap().0;
    let share = ShareOptions::new(env.clone(), config.clone(), "repo", "a", "v22");
    let share = share_machine(share).unwrap();
    let args = share.reach_machine().unwrap().ssh.args;
    let socket = args.iter().find_map(|a| a.strip_prefix("ControlPath="));
    std::fs::write(socket.unwrap(), "").unwrap();
    let mut opts = LaneOptions::new(
        env,
        config,
        MachineCore::default(),
        Arc::new(Here),
        Arc::new(move |_| Err(Error::Other("offline".into()).into())),
    );
    opts.eager = false;
    opts.share = Some(share.clone());
    let lane = Lane::new(opts);
    lane.connect_now();
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while !dir.join("closing").exists() {
        assert!(std::time::Instant::now() < end, "{:?}", lane.report().state);
        std::thread::sleep(Duration::from_millis(5));
    }
    let meanwhile = lane.report().state;
    std::fs::write(dir.join("go"), "").unwrap();
    assert_eq!(lane.first_connect().state, LaneState::Unreachable);
    std::fs::remove_file(socket.unwrap()).unwrap();
    lane.close().unwrap();
    share.release().unwrap();
    assert_eq!(meanwhile, LaneState::Connecting);
}

#[test]
fn a_lost_connect_backs_off_until_an_explicit_reach_and_closes_planning() {
    let d = tempfile::tempdir().unwrap();
    let n = Arc::new(AtomicUsize::new(0));
    let count = n.clone();
    let mut config = lane_of(&object! {"target"=>"box"}).unwrap().0;
    config.planning = Planning::Remote;
    config.when_lost = WhenLost::NotRun;
    let mut opts = LaneOptions::new(
        env(d.path()),
        config,
        MachineCore::default(),
        Arc::new(Here),
        Arc::new(move |_| {
            count.fetch_add(1, SeqCst);
            Err(Error::Other("offline".into()).into())
        }),
    );
    opts.eager = false;
    let lane = Lane::new(opts);
    assert_eq!(lane.report().state, LaneState::NotConnected);
    let since = std::time::UNIX_EPOCH;
    let before = since.elapsed().unwrap().as_millis() as i64;
    let lost = lane.first_connect();
    assert_eq!(lost.state, LaneState::Unreachable);
    let pause = lost.retry_at.unwrap() - before;
    assert!((30_000..60_000).contains(&pause), "{pause} ms");
    let file = object! {"path"=>"a","project"=>"p"};
    let run = RunRequest::new(object! {"runId"=>"r","background"=>true}, d.path().into());
    let out = lane.run(&[file], &run).unwrap();
    assert_eq!(out["notRun"]["kind"], "remote-unreachable");
    assert_eq!(n.load(SeqCst), 1);
    lane.reach_now();
    lane.first_connect();
    assert_eq!(n.load(SeqCst), 2);
    assert_eq!(
        lane.plan(Method::TestFiles, vec![])
            .unwrap_err()
            .reason
            .unwrap()["kind"],
        "not-planned"
    );
    lane.close().unwrap();
    assert_eq!(
        lane.plan(Method::TestFiles, vec![])
            .unwrap_err()
            .reason
            .unwrap()["kind"],
        "lane-closed"
    );
}

#[test]
fn recheck_proves_only_a_listed_live_peer_and_never_uses_local_fallback() {
    let d = tempfile::tempdir().unwrap();
    let env = super::real::setup(d.path());
    let mut opts = super::peer::peer(
        &env,
        r#"
 if(m==='recheck'){
   n++;
   if(n===2)return reply({recreatedProjects:['unit']});
   if(n===3)return reply({recreatedProjects:[],relist:true});
   if(n===4)return reply({});
   return reply({recreatedProjects:[]});
 }
 if(m==='environment'&&n===1)return reply([{project:'unit'}]);
 if(m==='environment'&&n===5)process.exit(255);
 "#,
    );
    opts.config.when_lost = WhenLost::Local;
    let lane = Lane::new(opts);
    assert_eq!(lane.first_connect().state, LaneState::Ready);
    assert!(lane.recheck_environment().unwrap().is_none());
    lane.plan(Method::TestFiles, vec![]).unwrap();
    let proof = lane.recheck_environment().unwrap().unwrap();
    let entry = &proof.as_array().unwrap()[0];
    assert_eq!(entry["project"], "unit");
    assert_eq!(entry["core"]["arch"], "arm64");
    for _ in 0..3 {
        assert!(lane.recheck_environment().unwrap().is_none());
    }
    assert!(matches!(
        lane.recheck_environment(),
        Err(Error::Lost { .. })
    ));
    assert_eq!(lane.report().state, LaneState::Unreachable);
    assert!(lane.recheck_environment().unwrap().is_none());
    assert_eq!(lane.plan(Method::Environment, vec![]).unwrap(), array![]);
    lane.close().unwrap();
}

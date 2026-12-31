use super::*;
use squeal_json::{Value, array, object};
use squeal_remote::{
    connect::*, lane::*, remote_key::MachineCore, settings::*, summary::LaneState,
};
use squeal_wire::Method;
use squeal_worktree::WorktreeEnv;
use std::sync::atomic::AtomicI64;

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

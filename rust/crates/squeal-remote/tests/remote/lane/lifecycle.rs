use super::*;
use squeal_json::{Value, array, object};
use squeal_remote::{
    connect::*, lane::*, remote_key::MachineCore, settings::*, summary::LaneState,
};
use squeal_wire::Method;
use squeal_worktree::WorktreeEnv;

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
    assert_eq!(lane.first_connect().state, LaneState::Unreachable);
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

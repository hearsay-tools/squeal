use super::{peer::peer, real::*, *};
use squeal_json::{Value, array, object};
use squeal_remote::{
    connect::Result, lane::*, machine_share::SharedLane, settings::*, summary::LaneState,
};
use squeal_wire::Method;
use std::{fs, sync::mpsc, thread};

struct Local;
impl Adapter for Local {
    fn call(&self, m: Method, _: Vec<Value>) -> Result<Value> {
        match m {
            Method::Closure => Ok(object! {"paths"=>array!["a.test.mjs"]}),
            Method::Environment => Ok(array![
                object! {"project"=>"unit","runnerName"=>"vitest","runnerVersion"=>"1","adapterVersion"=>"1","files"=>array![],"resolvedConfig"=>"hash"}
            ]),
            _ => Err("unexpected call".into()),
        }
    }
    fn run(&self, _: &[Value], _: &RunRequest) -> Result<Value> {
        panic!("unexpected local fallback")
    }
}

#[test]
fn local_planning_keeps_verified_core_asleep_replaces_on_wake_and_clears_on_loss() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        r#"
 if(m==='environment')return reply([{project:'unit',runnerName:'vitest',runnerVersion:'1',adapterVersion:'1',files:[],resolvedConfig:'hash'}]);
 if(m==='coreEnvironment'){
    if(fs.existsSync('lost'))return process.exit(1);
    if(fs.existsSync('wake'))return reply({...core,arch:'other'});
 }
 "#,
    );
    o.config.planning = Planning::Local;
    o.machine.platform = "linux".into();
    o.machine.arch = "x64".into();
    o.local = Arc::new(Local);
    let lane = Lane::new(o);
    let environment = || {
        lane.plan(Method::Environment, vec![])
            .unwrap()
            .as_array()
            .unwrap()[0]
            .clone()
    };
    let report = lane.first_connect();
    assert_eq!(report.state, LaneState::Ready, "{report:?}");
    let ready = environment();
    assert_eq!(ready["core"]["arch"], "arm64");
    assert_eq!(lane.sleep(&mut || Ok(None)).unwrap(), None);
    assert_eq!(environment(), ready);
    assert_eq!(lane.report().state, LaneState::Asleep);
    fs::write(env.home().join("wake"), "").unwrap();
    assert_eq!(
        lane.run(&[file()], &request(&env, "wake")).unwrap()["remote"],
        "box"
    );
    assert_eq!(environment()["core"]["arch"], "other");
    assert_eq!(lane.sleep(&mut || Ok(None)).unwrap(), None);
    fs::write(env.home().join("lost"), "").unwrap();
    lane.run(&[file()], &request(&env, "lost")).unwrap();
    assert_eq!(lane.report().state, LaneState::Unreachable);
    assert!(environment().get("core").is_none());
    lane.close().unwrap();
}

fn while_sleeping(wait: bool, eligible: bool) {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(&env, "if(m==='run')return reject('unexpected wake');");
    o.config.when_lost = WhenLost::Local;
    o.await_connect = wait;
    if !eligible {
        o.config.lanes.clear()
    }
    let lane = Lane::new(o);
    assert_eq!(lane.first_connect().state, LaneState::Ready);
    let run = request(&env, "sleep");
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
        let mut answer = None;
        let busy = lane
            .sleep(&mut || {
                scope.spawn(|| tx.send(lane.run(&[file()], &run)).unwrap());
                if wait && eligible {
                    assert!(matches!(
                        rx.recv_timeout(Duration::from_millis(100)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ));
                    run.cancel.store(true, SeqCst);
                }
                answer = Some(rx.recv_timeout(Duration::from_secs(1)));
                Ok(None)
            })
            .unwrap();
        assert!(busy.is_none());
        let out = answer.unwrap().expect("run blocked behind sleep").unwrap();
        if wait && eligible {
            assert_eq!(out["notRun"]["kind"], "cancelled");
        } else {
            assert_eq!(out["completedFiles"], array![file()]);
            assert!(out.get("remote").is_none());
        }
    });
    assert_eq!(lane.report().state, LaneState::Asleep);
    lane.close().unwrap();
}
#[test]
fn nonwaiting_run_falls_back_while_going_to_sleep() {
    while_sleeping(false, true)
}
#[test]
fn waiting_run_cancels_while_going_to_sleep() {
    while_sleeping(true, true)
}
#[test]
fn excluded_tier_runs_locally_while_going_to_sleep() {
    while_sleeping(true, false)
}

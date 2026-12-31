use super::{peer::peer, real::*, *};
use squeal_json::{Value, array, object};
use squeal_remote::lane::*;
use std::fs;
#[test]
fn concurrent_runs_keep_their_own_compared_core_and_admission() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let lane = Lane::new(peer(
        &env,
        r#"
 if(m==='coreEnvironment')return reply({...core,arch:`machine-${++n}`});
 if(m==='run'){
   if(a[1].runId==='first') {global.first=()=>done(); fs.writeFileSync('running','');return}
   done();global.first();return;
 }
 "#,
    ));
    let first = lane.clone();
    let req = request(&env, "first");
    let handle = std::thread::spawn(move || first.run(&[file()], &req).unwrap());
    wait_for_run(env.home());
    let second = lane.run(&[file()], &request(&env, "second")).unwrap();
    let first = handle.join().unwrap();
    lane.close().unwrap();
    assert_eq!(first["executedCore"]["arch"], "machine-2");
    assert_eq!(second["executedCore"]["arch"], "machine-3");
}
#[test]
fn stop_while_taking_back_permits_keeps_the_proven_sibling_without_a_refusal() {
    struct Stops;
    impl Permits for Stops {
        fn away(&self) {}
        fn back(&self, r: &RunRequest) -> Option<Option<usize>> {
            r.stop.store(true, SeqCst);
            Some(Some(1))
        }
    }
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    fs::write(env.root().join(".gitignore"), "private\n").unwrap();
    fs::write(env.root().join("private"), "local").unwrap();
    let lane = Lane::new(peer(
        &env,
        r#"
 if(m==='run')return done({proof:{...a[1].expected,private:null},observed:[{testFile:a[0][1],paths:['private']}]});
 "#,
    ));
    let mut r = request(&env, "r");
    r.permits = Some(Arc::new(Stops));
    let out = lane
        .run(&[file(), object! {"project"=>"unit","path"=>"other"}], &r)
        .unwrap();
    assert_eq!(out["completedFiles"], array![file()]);
    assert!(out.get("notRun").is_none());
    assert!(r.cancelled());
    lane.close().unwrap();
}
#[test]
fn a_timed_out_host_preserves_duration_and_does_not_reconnect() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let lane = Lane::new(peer(
        &env,
        r#"
 if(m==='run'){fs.appendFileSync('attempts','x');return}
 "#,
    ));
    let req = RunRequest::new(
        object! {"runId"=>"r","background"=>true,"timeoutMs"=>150},
        env.temp().join("r"),
    );
    let out = lane.run(&[file()], &req).unwrap();
    assert_eq!(out["end"], "timed-out");
    assert_eq!(out["notRun"]["kind"], "remote-lost");
    assert_eq!(
        fs::read_to_string(env.home().join("attempts")).unwrap(),
        "x"
    );
    assert_ne!(out["durationMs"], Value::from(0));
    lane.close().unwrap();
}

fn close_during(method: &str) {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let lane = Lane::new(peer(
        &env,
        &format!("if(m==='{method}'){{fs.writeFileSync('blocked','');return}}"),
    ));
    let req = request(&env, "blocked");
    std::thread::scope(|s| {
        let running = (method == "admit").then(|| s.spawn(|| lane.run(&[file()], &req)));
        let until = std::time::Instant::now() + Duration::from_secs(8);
        while !env.home().join("blocked").exists() {
            assert!(std::time::Instant::now() < until);
            std::thread::sleep(Duration::from_millis(10));
        }
        if running.is_none() {
            assert_eq!(
                lane.report().state,
                squeal_remote::summary::LaneState::Connecting
            );
        }
        let start = std::time::Instant::now();
        let result = lane.close();
        let elapsed = start.elapsed();
        assert!(elapsed < Duration::from_secs(2), "{method}: {elapsed:?}");
        result.unwrap();
        if let Some(run) = running {
            assert_eq!(run.join().unwrap().unwrap()["notRun"]["kind"], "cancelled");
        }
    });
    lane.close().unwrap();
    assert_eq!(fs::read_to_string(env.home().join("closed")).unwrap(), "x");
}

#[test]
fn close_interrupts_unpublished_comparison() {
    close_during("coreEnvironment");
}

#[test]
fn close_interrupts_admission() {
    close_during("admit");
}

fn wait_for_run(home: &std::path::Path) {
    let until = std::time::Instant::now() + Duration::from_secs(8);
    while !home.join("running").exists() {
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn signal_and_worker_shutdown_are_not_stop_receipts() {
    for shutdown in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let env = setup(d.path());
        let lane = Lane::new(peer(
            &env,
            r#"
 if (m === 'run') {
   global.held = {id, done};
   fs.writeFileSync('running', '');
   return;
 }
 if (m === 'cancel' && a[0] === global.held.id) {
   fs.appendFileSync('controllers', JSON.stringify(a.slice(1)) + '\n');
   reply(true);
   if (a[1] === 'signal') global.held.done({completedFiles: []});
   return;
 }
 "#,
        ));
        let mut req = request(&env, "held");
        req.delivered = Some(Arc::new(|_| panic!("no per-run Stop was requested")));
        std::thread::scope(|s| {
            let running = s.spawn(|| lane.run(&[file()], &req));
            wait_for_run(env.home());
            if shutdown {
                req.shutdown.store(true, SeqCst);
                assert!(!req.cancelled());
            } else {
                req.cancel.store(true, SeqCst);
            }
            let report = running.join().unwrap().unwrap();
            assert_eq!(report["completedFiles"], array![]);
        });
        lane.close().unwrap();
        let controllers = fs::read_to_string(env.home().join("controllers")).unwrap();
        if shutdown {
            assert_eq!(controllers, "[\"stop\"]\n[\"signal\",\"stop\"]\n");
        } else {
            assert_eq!(controllers, "[\"signal\"]\n");
        }
    }
}

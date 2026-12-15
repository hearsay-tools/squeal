use super::*;
use squeal_remote::{exec_host::*, settings::WhenLost};
use std::{
    collections::HashSet,
    sync::{Barrier, Mutex, MutexGuard},
    thread,
};

struct Share {
    launch: Launch,
    busy: Mutex<Vec<JsString>>,
    start: Mutex<()>,
    refreshed: Mutex<usize>,
    gate: Option<Arc<Barrier>>,
}
impl MachineShare for Share {
    fn reach(&self) -> Result<Reached> {
        assert_eq!(self.exec_tokens().len(), 1);
        if let Some(b) = &self.gate {
            b.wait();
            b.wait();
        }
        Ok(Reached {
            machine_id: "m".into(),
            ssh: self.launch.target.clone(),
            places: self.launch.places.clone(),
            has_git_repository: true,
        })
    }
    fn refresh_git(&self) -> Result<()> {
        *self.refreshed.lock().unwrap() += 1;
        Ok(())
    }
    fn serial(&self) -> Result<MutexGuard<'_, ()>> {
        Ok(self.start.lock().unwrap())
    }
    fn exec_busy(&self, token: &JsString) {
        self.busy.lock().unwrap().push(token.clone());
    }
    fn exec_idle(&self, token: &JsString) {
        self.busy.lock().unwrap().retain(|t| t != token);
    }
    fn exec_tokens(&self) -> Vec<JsString> {
        self.busy.lock().unwrap().clone()
    }
}
fn share(r: &Rig, gate: Option<Arc<Barrier>>) -> Arc<Share> {
    Arc::new(Share {
        launch: r.launch(),
        busy: Default::default(),
        start: Default::default(),
        refreshed: Default::default(),
        gate,
    })
}
fn lanes(s: &Arc<Share>) -> ExecLanes {
    let launch = s.launch.clone();
    ExecLanes::new(
        s.clone(),
        Some("pool".into()),
        || WhenLost::NotRun,
        move |reached| {
            let mut l = launch.clone();
            l.target = reached.ssh.clone();
            l.places = reached.places.clone();
            open_exec_tree(&l)
        },
        Arc::new(|_| {}),
    )
}
fn dirty(r: &Rig) -> bool {
    squeal_json::parse(&fs::read_to_string(r.tree().join("owner.json")).unwrap()).unwrap()["dirty"]
        == Value::Bool(true)
}

#[test]
fn exec_owns_tree_through_sweep_and_recovers_dirty_abandoned_command() {
    let mut r = Rig::new();
    r.ssh.env = Some(r.env.vars().clone());
    r.write("source", "keep me");
    let s = share(&r, None);
    let lanes = lanes(&s);
    let begin = lanes.begin("first").unwrap().json();
    assert_eq!(begin["placement"].as_str(), Some("remote"), "{begin}");
    assert_eq!(begin["treeRoot"].as_str(), r.tree().join("root").to_str());
    assert_eq!(begin["pool"].as_str(), Some("pool"));
    assert!(begin["ssh"].get("env").is_none());
    assert!(begin["envPath"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(dirty(&r));
    let file = r.tree().join("root/made");
    fs::write(&file, "active").unwrap();
    assert!(lanes.begin("first").is_err());
    assert!(matches!(
        lanes.begin("second").unwrap(),
        ExecBeginOutcome::Refused(_)
    ));
    assert!(matches!(lanes.end("second"), ExecEndOutcome::None(_)));
    lanes.reconcile(&HashSet::from([JsString::from("first")]));
    assert_eq!(s.exec_tokens(), [JsString::from("first")]);
    assert!(file.exists() && dirty(&r));
    lanes.reconcile(&HashSet::new());
    assert!(s.exec_tokens().is_empty());
    assert!(file.exists() && dirty(&r));
    assert!(matches!(lanes.end("first"), ExecEndOutcome::None(_)));
    assert!(matches!(
        lanes.begin("next").unwrap(),
        ExecBeginOutcome::Remote(_)
    ));
    assert!(!file.exists() && dirty(&r));
    fs::write(&file, "leftover").unwrap();
    assert_eq!(
        lanes.end("next").json(),
        object! {"kind"=>"swept","deleted"=>1.0}
    );
    assert!(!file.exists() && !dirty(&r));
    assert!(r.tree().join("root/source").exists());
    assert_eq!(*s.refreshed.lock().unwrap(), 2);
    assert!(s.exec_tokens().is_empty());
}
#[test]
fn simultaneous_begin_and_hold_lost_during_reach() {
    let r = Rig::new();
    let gate = Arc::new(Barrier::new(2));
    let s = share(&r, Some(gate.clone()));
    let lanes = lanes(&s);
    thread::scope(|scope| {
        let opening = scope.spawn(|| lanes.begin("one").unwrap());
        gate.wait();
        assert!(matches!(
            lanes.begin("two").unwrap(),
            ExecBeginOutcome::Refused(_)
        ));
        lanes.reconcile(&HashSet::new());
        gate.wait();
        assert!(matches!(
            opening.join().unwrap(),
            ExecBeginOutcome::Refused(_)
        ));
    });
    assert!(s.exec_tokens().is_empty());
}
#[test]
fn when_lost_decides_and_always_unpins_the_machine() {
    let r = Rig::new();
    let s = share(&r, None);
    for (mode, placement) in [(WhenLost::Local, "local"), (WhenLost::NotRun, "refused")] {
        let lanes = ExecLanes::new(
            s.clone(),
            None,
            move || mode,
            |_| Err("offline".into()),
            Arc::new(|_| {}),
        );
        let answer = lanes.begin("token").unwrap().json();
        assert_eq!(answer["placement"].as_str(), Some(placement));
        assert!(answer["reason"].as_str().unwrap().ends_with("offline"));
        assert!(s.exec_tokens().is_empty());
    }
}

#[test]
fn lost_owner_fails_sweep_but_frees_the_machine_and_preserves_new_tree() {
    let r = Rig::new();
    let s = share(&r, None);
    let lanes = lanes(&s);
    assert!(matches!(
        lanes.begin("a").unwrap(),
        ExecBeginOutcome::Remote(_)
    ));
    fs::write(
        r.tree().join("owner.json"),
        r#"{"worktreeId":"next","mark":"different","dirty":true}"#,
    )
    .unwrap();
    let file = r.tree().join("root/next");
    fs::write(&file, "active").unwrap();
    assert!(matches!(lanes.end("a"), ExecEndOutcome::SweepFailed(_)));
    assert!(s.exec_tokens().is_empty());
    assert!(file.exists() && dirty(&r));
}

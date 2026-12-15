#[path = "names.rs"]
mod names;
use squeal_json::{Object, array, object};
use squeal_remote::{
    provider::*,
    prune::*,
    registry::{Registry, with_defaults},
    settings::pools_settings_path,
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

struct User {
    root: tempfile::TempDir,
    env: Arc<WorktreeEnv>,
}
impl User {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let p = root.path();
        let env = Arc::new(
            WorktreeEnv::new(
                p.into(),
                p.into(),
                p.into(),
                p.join("git"),
                None,
                [("XDG_STATE_HOME".into(), p.join("state").into())].into(),
            )
            .unwrap(),
        );
        let path = pools_settings_path(&env);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path,r#"{"repositories":{"/repo":{"provider":"command","providerConfig":{"acquire":["unused"],"release":["first"]},"keep":1,"keepHours":0}}}"#).unwrap();
        Self { root, env }
    }
    fn track(&self, id: &str, gone: bool, shared: bool, last: f64) {
        let root = if gone {
            self.root.path().join("gone")
        } else {
            self.root.path().to_owned()
        };
        let m = with_defaults(&object! {
            "provider" => "command", "id" => id, "worktreeId" => id,
            "worktreeRoot" => root.to_str().unwrap(), "repositoryKey" => "/repo",
            "destination" => "host", "sshArgs" => array![], "places" => object!{},
            "capabilities" => object!{"sleepOnIdle"=>shared}, "status" => "detached",
            "createdAt" => 0, "lastUsedAt" => last, "lease" => None::<i64>,
            "scope" => squeal_remote::presence::machine_scope(),
        })
        .unwrap();
        Registry::new(&registry_path(&self.env)).record(m).unwrap();
    }
    fn ids(&self) -> Vec<String> {
        Registry::new(&registry_path(&self.env))
            .read()
            .machines
            .iter()
            .map(|m| m.id.to_string())
            .collect()
    }
}

type Release = dyn Fn(&str, ReleaseReason, Option<&AtomicBool>) -> MachineResult<()> + Send + Sync;
struct Fake(Arc<Release>);
struct Machine(String, Arc<Release>);
impl RemoteMachineProvider for Fake {
    fn traits(&self) -> &ProviderTraits {
        provider_of("command").unwrap()
    }
    fn acquire(&self, _: &MachineRequest<'_>, _: &Object) -> MachineResult<Box<dyn RemoteMachine>> {
        panic!()
    }
    fn reattach(
        &self,
        m: &MachineRecord,
        config: &Object,
        env: &WorktreeEnv,
    ) -> Box<dyn RemoteMachine> {
        assert_eq!(m.status, MachineStatus::Deleting);
        assert!(Path::new(env.home()).exists());
        assert_eq!(
            config.get("release").unwrap(),
            &array![if m.id == "b" { "second" } else { "first" }]
        );
        Box::new(Machine(m.id.to_string(), self.0.clone()))
    }
}
impl RemoteMachine for Machine {
    fn id(&self) -> &str {
        &self.0
    }
    fn provider(&self) -> &str {
        "command"
    }
    fn ssh(&self) -> &SshTarget {
        panic!()
    }
    fn places(&self) -> &RemotePlaces {
        panic!()
    }
    fn capabilities(&self) -> MachineCapabilities {
        STATIC_CAPABILITIES
    }
    fn wake(&mut self, _: Option<&AtomicBool>) -> MachineResult<Option<SshTarget>> {
        panic!()
    }
    fn sleep(&mut self) -> MachineResult<()> {
        panic!()
    }
    fn release(&mut self, r: ReleaseReason, stop: Option<&AtomicBool>) -> MachineResult<()> {
        (self.1)(&self.0, r, stop)
    }
}
fn resolver(
    f: impl Fn(&str, ReleaseReason, Option<&AtomicBool>) -> MachineResult<()> + Send + Sync + 'static,
) -> impl Fn(&str) -> Option<Arc<dyn RemoteMachineProvider>> {
    let provider = Arc::new(Fake(Arc::new(f)));
    move |kind| {
        assert_eq!(kind, "command");
        Some(provider.clone())
    }
}
#[test]
fn reports_before_next_release_reloads_lane_and_preserves_failed_claim() {
    let u = User::new();
    u.track("a", true, false, 1.);
    u.track("b", true, false, 2.);
    u.track("live", false, false, 3.);
    let mut reports = vec![];
    let out = prune_removed_worktrees(
        u.env.clone(),
        PruneOptions::default(),
        resolver(|id, r, _| {
            assert_eq!(r, ReleaseReason::WorktreeRemoved);
            if id == "b" {
                return Err("pending deletion".into());
            }
            Ok(())
        }),
        |m, _| {
            reports.push(m.id.to_string());
            if m.id == "a" {
                assert_eq!(u.ids(), ["b", "live"]);
                let path = pools_settings_path(&u.env);
                fs::write(
                    &path,
                    fs::read_to_string(&path)
                        .unwrap()
                        .replace("first", "second"),
                )
                .unwrap();
            }
        },
    )
    .unwrap();
    assert_eq!(reports, ["a", "b"]);
    assert_eq!(out.gone, 2);
    assert!(matches!(&out.outcomes[1].1,Outcome::Failed(_,why) if why=="pending deletion"));
    assert_eq!(u.ids(), ["b", "live"]);
}
#[test]
fn keep_cap_evicts_gone_then_oldest_dry_run_changes_nothing() {
    let u = User::new();
    u.track("new", false, true, 5.);
    u.track("old", false, true, 1.5);
    u.track("gone", true, true, 4.);
    for dry_run in [true, false] {
        let out = prune_removed_worktrees(
            u.env.clone(),
            PruneOptions {
                dry_run,
                ..Default::default()
            },
            resolver(move |_, r, _| {
                assert!(!dry_run);
                assert_eq!(r, ReleaseReason::Unused);
                Ok(())
            }),
            |_, _| {},
        )
        .unwrap();
        assert_eq!((out.gone, out.unused, out.evicted), (0, 2, 2));
        assert_eq!(
            out.outcomes
                .iter()
                .map(|(r, _)| r.id.as_str().unwrap())
                .collect::<Vec<_>>(),
            ["gone", "old"]
        );
        assert_eq!(u.ids().len(), if dry_run { 3 } else { 1 });
    }
}
#[test]
fn abort_reaches_pending_provider_no_next_release_or_forget() {
    let u = User::new();
    u.track("a", true, false, 1.);
    u.track("c", true, false, 2.);
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let (began, wait) = mpsc::channel();
    let signal = stop.clone();
    let abort = std::thread::spawn(move || {
        wait.recv_timeout(Duration::from_secs(3)).unwrap();
        signal.store(true, Ordering::Release);
    });
    let result = prune_removed_worktrees(
        u.env.clone(),
        PruneOptions {
            cancelled: Some(stop),
            ..Default::default()
        },
        resolver(move |id, _, s| {
            assert_eq!(id, "a");
            began.send(()).unwrap();
            let start = std::time::Instant::now();
            while !s.unwrap().load(Ordering::Acquire) {
                assert!(start.elapsed() < Duration::from_secs(3));
                std::thread::sleep(Duration::from_millis(5));
            }
            tx.send(()).unwrap();
            Err("release stopped".into())
        }),
        |_, _| panic!(),
    )
    .unwrap();
    abort.join().unwrap();
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(result.aborted && result.outcomes.is_empty());
    assert_eq!(u.ids(), ["a", "c"]);
}

#[test]
fn expired_slot_reports_first_and_can_abort_before_a_machine_release() {
    use squeal_remote::{
        lease::{LeaseClock, Liveness, SlotClaimant},
        prune_unused::PruneCause,
    };
    let u = User::new();
    u.track("a", true, false, 1.);
    let path = registry_path(&u.env);
    let live = |_: &Path| Liveness::Absent;
    let clock = LeaseClock {
        now: 100,
        here: "here",
        daemon_live: &live,
    };
    Registry::new(&path)
        .claim_slot(
            SlotClaimant::new("pool", "/repo", "w", u.env.root()),
            clock,
            || Some(1),
        )
        .unwrap();
    let flag = Arc::new(AtomicBool::new(false));
    let result = prune_removed_worktrees(
        u.env.clone(),
        PruneOptions {
            cancelled: Some(flag.clone()),
            now: Some(1_000_000),
            daemon_live: Some(&live),
            ..Default::default()
        },
        |_| panic!("neither a slot nor an aborted machine reaches a provider"),
        |_, outcome| {
            assert!(matches!(
                outcome,
                Outcome::Released(PruneCause::SlotExpired)
            ));
            flag.store(true, Ordering::Release);
        },
    )
    .unwrap();
    assert_eq!((result.gone, result.slots), (1, 1));
    assert!(result.aborted);
    assert_eq!(u.ids(), ["a"]);
}

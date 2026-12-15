//! Fake provider. All controls and logs are confined to the test's scratch directory.
use super::*;
use squeal_json::Object;
use squeal_remote::{lease::Liveness, provider::*};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
pub struct Cloud;
pub fn managed(dir: &Path, id: &str) -> ShareOptions {
    let mut o = options(dir, id);
    o.lane.provider = "command".into();
    o.lane.disk_check.on_slow_disk = squeal_remote::settings::OnSlowDisk::Refuse;
    o.daemon_live = Some(Arc::new(|_| Liveness::Alive));
    o
}
pub fn start(o: ShareOptions) -> Arc<SharedMachine> {
    SharedMachine::start(o, &Cloud).unwrap()
}
struct Instance {
    root: PathBuf,
    id: String,
    target: SshTarget,
    places: RemotePlaces,
}
impl Instance {
    fn new(env: &WorktreeEnv, id: String) -> Box<Self> {
        Box::new(Self {
            root: env.root().into(),
            id,
            target: SshTarget {
                destination: "old".into(),
                ssh: Some("/bin/false".into()),
                ..Default::default()
            },
            places: RemotePlaces {
                node: "node".into(),
                cache: "cache".into(),
                tree: None,
            },
        })
    }
    fn log(&self, op: &str) {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root.join("calls"))
            .unwrap();
        file.write_all(format!("{op} {}\n", self.id).as_bytes())
            .unwrap()
    }
    fn flag(&self, k: &str) -> bool {
        self.root.join(k).exists()
    }
}
impl RemoteMachineProvider for Cloud {
    fn traits(&self) -> &ProviderTraits {
        squeal_remote::provider::provider_of("command").unwrap()
    }
    fn acquire(&self, r: &MachineRequest<'_>, _: &Object) -> MachineResult<Box<dyn RemoteMachine>> {
        let id = if let Some(claim) = r.claimed {
            let rows = Registry::new(&registry_path(r.env)).read().machines;
            assert!(rows.iter().any(|m| {
                m.id == claim.id
                    && m.lease
                        .as_ref()
                        .is_some_and(|l| l.worktree_id == r.worktree_id)
            }));
            claim.id.to_string()
        } else {
            format!(
                "{}-{}",
                r.worktree_id,
                calls(r.env.root()).matches("acquire").count()
            )
        };
        let mut m = Instance::new(r.env, id);
        m.log(if r.claimed.is_some() {
            "claimed"
        } else {
            "acquire"
        });
        if r.claimed.is_some() && m.flag("gate") {
            m.wake(r.cancelled)?;
        }
        if m.flag("block") {
            until(|| r.cancelled.unwrap().load(Ordering::Acquire));
            return Err("aborted".into());
        }
        Ok(m)
    }
    fn reattach(&self, r: &MachineRecord, _: &Object, env: &WorktreeEnv) -> Box<dyn RemoteMachine> {
        Instance::new(env, r.id.to_string())
    }
}
impl RemoteMachine for Instance {
    fn id(&self) -> &str {
        &self.id
    }
    fn provider(&self) -> &str {
        "command"
    }
    fn ssh(&self) -> &SshTarget {
        &self.target
    }
    fn places(&self) -> &RemotePlaces {
        &self.places
    }
    fn capabilities(&self) -> MachineCapabilities {
        MachineCapabilities {
            sleep_on_idle: true,
            has_git_repository: self.flag("git"),
            ..Default::default()
        }
    }
    fn wake(&mut self, _: Option<&AtomicBool>) -> MachineResult<Option<SshTarget>> {
        self.log("wake");
        if self.flag("gate") {
            until(|| self.flag("resume"));
        }
        if self.flag("gone") {
            return Err(Box::new(MachineGone("deleted".into())));
        }
        if self.flag("down") {
            return Err("unavailable".into());
        }
        Ok(Some(SshTarget {
            destination: "moved".into(),
            args: vec!["-4".into()],
            ..self.target.clone()
        }))
    }
    fn sleep(&mut self) -> MachineResult<()> {
        self.log("sleep");
        Ok(())
    }
    fn git_current(&self) -> Option<bool> {
        self.flag("git").then_some(false)
    }
    fn sync_git(&mut self, ssh: Option<&SshTarget>, _: Option<&AtomicBool>) -> Option<bool> {
        self.log(if ssh.is_some() { "write" } else { "read" });
        self.git_current()
    }
    fn release(&mut self, why: ReleaseReason, _: Option<&AtomicBool>) -> MachineResult<()> {
        self.log(why.as_str());
        if why == ReleaseReason::WorktreeRemoved && self.flag("slow-remove") {
            until(|| self.flag("resume"))
        }
        if why == ReleaseReason::WorktreeRemoved && self.flag("fail") {
            return Err("503".into());
        }
        Ok(())
    }
}
pub fn calls(dir: &Path) -> String {
    fs::read_to_string(dir.join("calls")).unwrap_or_default()
}
pub fn flag(d: &Path, k: &str) {
    fs::write(d.join(k), "").unwrap()
}
pub fn rows(d: &Path) -> Vec<MachineRecord> {
    Registry::new(&registry_path(&env(d))).read().machines
}

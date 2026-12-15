//! Every power operation awaits its task. Waking always rediscovers the
//! address: a DHCP lease may have changed even for an already running VM.
use super::{GuestType, PROXMOX, ProxmoxApi, ProxmoxState, timing::check};
use crate::{
    provider::{
        MachineCapabilities, MachineGone, MachineRecord, MachineResult, ReleaseReason,
        RemoteMachine, RemotePlaces, SshTarget,
    },
    providers::{
        bootstrap::{GitKeeper, SshReadyOptions, git_keeper, git_place, wait_for_ssh},
        config::{recorded_places, recorded_target},
    },
};
use squeal_json::{Value, object};
use squeal_worktree::WorktreeEnv;
use std::sync::atomic::AtomicBool;

pub(super) struct Login {
    pub target: SshTarget,
    pub places: RemotePlaces,
    pub git: Option<GitKeeper>,
    pub log: crate::provider::MachineLog,
}
struct Machine {
    api: ProxmoxApi,
    guest: ProxmoxState,
    id: String,
    state: Value,
    login: Login,
}
impl Login {
    pub(super) fn machine(self, api: ProxmoxApi, guest: ProxmoxState) -> Box<dyn RemoteMachine> {
        Box::new(Machine {
            api,
            id: guest.id(),
            state: guest.value(),
            guest,
            login: self,
        })
    }
}
pub(super) fn reattach(
    api: ProxmoxApi,
    guest: ProxmoxState,
    r: &MachineRecord,
) -> MachineResult<Box<dyn RemoteMachine>> {
    let places = recorded_places(r);
    let env = &api.env;
    let git = if r.capabilities.has_git_repository {
        // A CLI reattach can run outside the recorded worktree.
        let root = r.worktree_root.to_string_lossy();
        let here = WorktreeEnv::new(
            root.as_ref().into(),
            env.temp().into(),
            env.home().into(),
            env.git().into(),
            env.session_node().map(Into::into),
            env.vars().clone(),
        )?;
        Some(git_keeper(
            git_place(&places, &here, api.timing.bootstrap),
            None,
        ))
    } else {
        None
    };
    let login = Login {
        places,
        target: recorded_target(r, Some(env)),
        git,
        log: std::sync::Arc::new(|_| {}),
    };
    Ok(login.machine(api, guest))
}

impl ProxmoxApi {
    pub(super) fn power_task(
        &self,
        g: &ProxmoxState,
        action: &str,
        form: Value,
        cancel: Option<&AtomicBool>,
        attempts: u32,
    ) -> MachineResult<()> {
        self.retry_task(&g.node, attempts, cancel, || {
            self.power(g, action, form.clone()).map(Some)
        })
    }
    pub(super) fn wake_guest(
        &self,
        g: &ProxmoxState,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<(Value, Value)> {
        let before = self.inspect_status(g, cancel)?.ok_or_else(|| g.gone())?;
        let cfg = self.inspect_config(g, cancel)?.ok_or_else(|| g.gone())?;
        let action = if before["status"] == "running" && before["qmpstatus"] == "paused" {
            Some("resume")
        } else if before["status"] == "stopped"
            || before["lock"] == "suspended"
            || cfg["lock"] == "suspended"
            || cfg.get("vmstate").is_some()
        {
            Some("start")
        } else {
            None
        };
        if let Some(action) = action {
            self.power_task(g, action, Value::Null, cancel, self.timing.config_retries)?;
        }
        Ok((before, cfg))
    }
    pub(super) fn reach(
        &self,
        g: &ProxmoxState,
        cfg: Option<&Value>,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<SshTarget> {
        let ip = self.discover_ip(g, cfg, cancel)?;
        let target = self.target(g, &ip)?;
        let (pause_ms, max_pause_ms) = self.timing.ssh_poll_ms;
        wait_for_ssh(
            &self.env,
            &target,
            SshReadyOptions {
                deadline_ms: self.timing.bootstrap.ssh_ms,
                cancelled: cancel,
                pause_ms,
                max_pause_ms,
                ..Default::default()
            },
        )?;
        Ok(target)
    }
    pub(super) fn destroy_guest(
        &self,
        g: &ProxmoxState,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<()> {
        if self.present(g, cancel)? {
            if let Some(status) = self.inspect_status(g, cancel)?
                && (status["status"] == "running" || status["lock"] == "suspended")
            {
                self.power_task(g, "stop", Value::Null, cancel, 2)?;
            }
            check(cancel)?;
            let id = self.destroy(g)?;
            self.wait_task(&g.node, &id, cancel)?;
        }
        g.forget_keys()
    }
}
impl RemoteMachine for Machine {
    fn id(&self) -> &str {
        &self.id
    }
    fn provider(&self) -> &str {
        PROXMOX
    }
    fn ssh(&self) -> &SshTarget {
        &self.login.target
    }
    fn places(&self) -> &RemotePlaces {
        &self.login.places
    }
    fn state(&self) -> Option<&Value> {
        Some(&self.state)
    }
    fn capabilities(&self) -> MachineCapabilities {
        MachineCapabilities {
            has_git_repository: self.login.git.is_some(),
            sleep_on_idle: true,
            ephemeral_host_key: true,
        }
    }
    fn git_current(&self) -> Option<bool> {
        self.login.git.as_ref().map(GitKeeper::current)
    }
    fn sync_git(&mut self, ssh: Option<&SshTarget>, cancel: Option<&AtomicBool>) -> Option<bool> {
        self.login
            .git
            .as_mut()
            .map(|g| g.sync(ssh, cancel, &*self.login.log))
    }
    fn wake(&mut self, cancel: Option<&AtomicBool>) -> MachineResult<Option<SshTarget>> {
        let (_, cfg) = self.api.wake_guest(&self.guest, cancel)?;
        let next = self.api.reach(&self.guest, Some(&cfg), cancel)?;
        self.sync_git(Some(&next), cancel);
        let moved = self.ssh().destination != next.destination || self.ssh().args != next.args;
        self.login.target = next;
        Ok(moved.then(|| self.ssh().clone()))
    }
    fn sleep(&mut self) -> MachineResult<()> {
        let g = &self.guest;
        let status = self.api.inspect_status(g, None)?.ok_or_else(|| g.gone())?;
        let sleep = self.api.settings.sleep.as_str();
        if status["status"] == "stopped" || (sleep == "pause" && status["qmpstatus"] == "paused") {
            return Ok(());
        }
        let (action, form) = match (g.guest_type, sleep) {
            (GuestType::Lxc, "shutdown") => ("shutdown", object! {"timeout"=>30}),
            (GuestType::Qemu, "shutdown") => ("shutdown", object! {"timeout"=>30,"forceStop"=>1}),
            (GuestType::Qemu, "hibernate" | "pause") => {
                ("suspend", object! {"todisk"=>sleep=="hibernate"})
            }
            _ => ("stop", Value::Null),
        };
        self.api
            .power_task(g, action, form, None, self.api.timing.config_retries)
    }
    fn release(&mut self, reason: ReleaseReason, cancel: Option<&AtomicBool>) -> MachineResult<()> {
        match reason {
            ReleaseReason::Unused | ReleaseReason::WorktreeRemoved => {
                self.api.destroy_guest(&self.guest, cancel)
            }
            ReleaseReason::Idle | ReleaseReason::DaemonExit => match self.sleep() {
                Err(e) if e.is::<MachineGone>() => Ok(()),
                r => r,
            },
        }
    }
}

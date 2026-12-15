use super::{Agent37Api, Instance, valid_instance_id};
use crate::{
    provider::{
        MachineCapabilities, MachineGone, MachineRecord, MachineResult, ReleaseReason,
        RemoteMachine, RemotePlaces, SshTarget,
    },
    providers::{
        bootstrap::{GitKeeper, pause},
        config::string,
    },
};
use squeal_json::{Object, Value};
use std::{
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

pub(super) struct State {
    pub id: String,
    pub region: String,
    pub kind: String,
    pub bootstrap: String,
    pub template: Option<String>,
    pub user: Option<String>,
}
impl State {
    pub fn from_record(r: &MachineRecord) -> Option<Self> {
        let c = r.state.as_ref()?.as_object()?;
        let id = string(c, "instanceId").filter(|s| valid_instance_id(s))?;
        let text = |key| string(c, key).filter(|s| !s.is_empty()).map(str::to_owned);
        Some(Self {
            id: id.into(),
            region: text("region").unwrap_or_default(),
            kind: text("type").unwrap_or_default(),
            bootstrap: text("bootstrap").unwrap_or_default(),
            template: text("template"),
            user: text("sshUser"),
        })
    }
    pub fn machine(self, api: Agent37Api, parts: Parts) -> Box<dyn RemoteMachine> {
        let mut state = Object::new();
        let id = format!("agent37:{}:{}:{}", self.region, self.kind, self.id);
        state.insert("instanceId", &self.id);
        state.insert("region", self.region);
        state.insert("type", self.kind);
        state.insert("bootstrap", self.bootstrap);
        if let Some(t) = self.template {
            state.insert("template", t);
        }
        if let Some(u) = self.user {
            state.insert("sshUser", u);
        }
        Box::new(Machine {
            api,
            id,
            instance: self.id,
            state: Value::Object(state),
            parts,
        })
    }
}
fn gone(id: &str) -> MachineGone {
    MachineGone(format!(
        "Agent37 instance {id} is gone (deleted, or not in this workspace)"
    ))
}
// Do not echo arbitrary status text from an inspecting proxy in diagnostics.
pub(super) fn status_name(status: &str) -> &str {
    match status {
        "running" | "sleeping" | "stopped" | "starting" | "stopping" | "creating" | "pending"
        | "error" | "failed" | "restarting" | "sleeping_pending" => status,
        _ => "unknown",
    }
}
pub(super) fn until_running(
    api: &Agent37Api,
    id: &str,
    mut seen: Instance,
    cancel: Option<&AtomicBool>,
) -> MachineResult<()> {
    if seen.asleep() {
        seen = api.start(id, cancel)?;
    }
    let since = Instant::now();
    while seen.status != "running" {
        if since.elapsed() > Duration::from_secs(300) {
            return Err(format!(
                "Agent37 instance {id} is still {} after 300000 ms",
                status_name(&seen.status)
            )
            .into());
        }
        pause(api.retry_ms, cancel)?;
        seen = api.inspect(id, cancel)?.ok_or_else(|| gone(id))?;
        if seen.asleep() {
            seen = api.start(id, cancel)?;
        }
    }
    Ok(())
}
pub(super) struct Parts {
    pub target: SshTarget,
    pub places: RemotePlaces,
    pub git: Option<GitKeeper>,
    pub log: crate::provider::MachineLog,
}
struct Machine {
    api: Agent37Api,
    id: String,
    instance: String,
    state: Value,
    parts: Parts,
}
impl RemoteMachine for Machine {
    fn id(&self) -> &str {
        &self.id
    }
    fn provider(&self) -> &str {
        "agent37"
    }
    fn ssh(&self) -> &SshTarget {
        &self.parts.target
    }
    fn places(&self) -> &RemotePlaces {
        &self.parts.places
    }
    fn capabilities(&self) -> MachineCapabilities {
        MachineCapabilities {
            has_git_repository: self.parts.git.is_some(),
            sleep_on_idle: true,
            ephemeral_host_key: true,
        }
    }
    fn state(&self) -> Option<&Value> {
        Some(&self.state)
    }
    fn git_current(&self) -> Option<bool> {
        self.parts.git.as_ref().map(GitKeeper::current)
    }
    fn sync_git(&mut self, ssh: Option<&SshTarget>, cancel: Option<&AtomicBool>) -> Option<bool> {
        self.parts
            .git
            .as_mut()
            .map(|g| g.sync(ssh, cancel, &*self.parts.log))
    }
    fn wake(&mut self, cancel: Option<&AtomicBool>) -> MachineResult<Option<SshTarget>> {
        let id = &self.instance;
        let found = self.api.inspect(id, cancel)?.ok_or_else(|| gone(id))?;
        until_running(&self.api, id, found, cancel)?;
        if let Some(g) = &mut self.parts.git {
            g.sync(Some(&self.parts.target), cancel, &*self.parts.log);
        }
        Ok(None)
    }
    fn sleep(&mut self) -> MachineResult<()> {
        let id = &self.instance;
        let found = self.api.inspect(id, None)?.ok_or_else(|| gone(id))?;
        if !found.asleep() {
            self.api.sleep(id)?;
        }
        Ok(())
    }
    fn release(&mut self, reason: ReleaseReason, cancel: Option<&AtomicBool>) -> MachineResult<()> {
        match reason {
            ReleaseReason::Unused | ReleaseReason::WorktreeRemoved => {
                self.api.remove(&self.instance, cancel)?;
                Ok(())
            }
            ReleaseReason::Idle | ReleaseReason::DaemonExit => match self.sleep() {
                Err(e) if e.is::<MachineGone>() => Ok(()),
                r => r,
            },
        }
    }
}

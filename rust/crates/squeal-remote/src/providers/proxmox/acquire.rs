//! A claimed guest stays tracked even on failure. Only fresh clones need
//! compensating deletion. Cancellation during cloning first stops the UPID
//! and verifies the random name before deleting a possibly reused VMID.
use super::{
    GuestType, PROXMOX, ProxmoxApi, ProxmoxState, is_retryable_race,
    machine::Login,
    timing::{check, jitter, random, stopped},
};
use crate::{
    connect::{repository_hash, repository_tree_dir},
    provider::{MachineRequest, MachineResult, RemoteMachine, RemotePlaces},
    providers::bootstrap::{
        BootstrapAborted, GitTree, ensure_git_tree, ensure_node, git_keeper, git_place,
    },
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use squeal_json::Value;
use std::sync::atomic::AtomicBool;

fn guest_name(repo: &str) -> MachineResult<String> {
    let suffix = URL_SAFE_NO_PAD
        .encode(random::<6>()?)
        .to_ascii_lowercase()
        .replace(['-', '_'], "0");
    Ok(format!("squeal-{repo}-{}", &suffix[..6]))
}
impl ProxmoxApi {
    fn cancel_clone(&self, g: &ProxmoxState, upid: &str, name: &str) -> MachineResult<()> {
        self.stop_task(&g.node, upid)?;
        if self.present(g, None)?
            && let Some(cfg) = self.inspect_config(g, None)?
            && cfg["name"].as_str().or_else(|| cfg["hostname"].as_str()) == Some(name)
        {
            self.destroy_guest(g, None)?;
        }
        Ok(())
    }
    fn clone_once(
        &self,
        r: &MachineRequest<'_>,
        g: &ProxmoxState,
        template: i64,
        repo: &str,
    ) -> MachineResult<()> {
        let id = g.id();
        let name = guest_name(repo)?;
        check(r.cancelled)?;
        let upid = self.clone_guest(
            template,
            g.vmid,
            &name,
            &format!("squeal-managed: id={id} repo={repo}"),
        )?;
        let result = self.wait_task(&g.node, &upid, r.cancelled);
        if stopped(r.cancelled) {
            match self.cancel_clone(g, &upid, &name) {
                Ok(()) => (r.log)(&format!(
                    "Proxmox clone to {id} cancelled: the daemon's exit began"
                )),
                Err(e) => (r.log)(&format!(
                    "Proxmox clone to {id} may have left guest {name}: {e}"
                )),
            }
            return Err(BootstrapAborted(PROXMOX.into()).into());
        }
        result?;
        let mode = if self.settings.full { "full" } else { "linked" };
        (r.log)(&format!(
            "Proxmox guest {id} cloned from template {template} ({mode})"
        ));
        Ok(())
    }
    fn fresh(&self, r: &MachineRequest<'_>) -> MachineResult<ProxmoxState> {
        let template = self.resolve_template(r.cancelled)?;
        let repo = &repository_hash(r.repository_key)[..8];
        let mut tried = None;
        let mut attempt = 1;
        loop {
            check(r.cancelled)?;
            let vmid = self.next_id(tried, r.cancelled)?;
            let guest = self.guest(vmid)?;
            match self.clone_once(r, &guest, template, repo) {
                Ok(()) => return Ok(guest),
                Err(e) if attempt < self.timing.clone_retries && is_retryable_race(e.as_ref()) => {
                    let message = e.to_string();
                    let why = message.lines().next().unwrap_or_default();
                    (r.log)(&format!(
                        "Proxmox clone to VMID {vmid} raced another ({why}); trying again"
                    ));
                    jitter(self.timing.clone_jitter_ms, r.cancelled)?;
                    tried = Some(vmid);
                    attempt += 1;
                }
                Err(e) => return Err(e),
            }
        }
    }
    fn start(&self, g: &ProxmoxState, cancel: Option<&AtomicBool>) -> MachineResult<()> {
        check(cancel)?;
        let key = if g.guest_type == GuestType::Qemu {
            self.settings.public_key(&self.env)?
        } else {
            None
        };
        self.retry_task(&g.node, self.timing.config_retries, cancel, || {
            self.configure(g, key.as_deref())
        })?;
        if let Some(gb) = self.settings.disk_gb {
            self.grow_disk(g, gb, cancel)?;
        }
        self.power_task(g, "start", Value::Null, cancel, self.timing.config_retries)
    }
    fn bootstrap(
        &self,
        r: &MachineRequest<'_>,
        g: &ProxmoxState,
        cfg: Option<&Value>,
    ) -> MachineResult<Login> {
        check(r.cancelled)?;
        let target = self.reach(g, cfg, r.cancelled)?;
        check(r.cancelled)?;
        let deadlines = self.timing.bootstrap;
        let node = ensure_node(
            r.env,
            &target,
            &self.settings.node,
            r.node_version,
            deadlines.node_ms,
            r.cancelled,
        )?;
        let cache = self.settings.cache.clone();
        let tree = Some(repository_tree_dir(&cache, r.repository_key));
        let places = RemotePlaces { node, cache, tree };
        let git = if self.settings.bootstrap == "git-bundle" {
            let place = git_place(&places, r.env, deadlines);
            let git = ensure_git_tree(r.env, &target, &place.tree, deadlines, r.cancelled)?;
            let id = g.id();
            match &git {
                GitTree::Sent { commit, .. } => {
                    (r.log)(&format!("Proxmox guest {id}: git history sent at {commit}"))
                }
                GitTree::None { why } => {
                    (r.log)(&format!("Proxmox guest {id}: no git history ({why})"))
                }
                _ => (),
            }
            Some(git_keeper(place, git.state()))
        } else {
            None
        };
        check(r.cancelled)?;
        Ok(Login {
            log: r.log.clone(),
            target,
            places,
            git,
        })
    }
    fn reuse(&self, r: &MachineRequest<'_>, g: &ProxmoxState) -> MachineResult<Option<Login>> {
        let id = g.id();
        if !self.present(g, r.cancelled)? {
            (r.log)(&format!(
                "Proxmox guest {id} is gone from pool \"{}\"; cloning another",
                g.pool
            ));
            g.forget_keys()?;
            return Ok(None);
        }
        let (before, cfg) = self.wake_guest(g, r.cancelled)?;
        let login = self.bootstrap(r, g, Some(&cfg))?;
        let was = if before["qmpstatus"] == "paused" {
            "paused"
        } else {
            match before["status"].as_str() {
                Some("running") => "running",
                Some("stopped") => "stopped",
                _ => "unknown",
            }
        };
        (r.log)(&format!("Proxmox guest {id} reused ({was} before)"));
        Ok(Some(login))
    }
    pub(super) fn acquire(self, r: &MachineRequest<'_>) -> MachineResult<Box<dyn RemoteMachine>> {
        if self.settings.insecure {
            (r.log)(&format!(
                "Proxmox API {}: TLS certificate not verified (\"tls.insecure\")",
                self.settings.api_url
            ));
        }
        self.trust()?;
        if let Some(g) = r
            .claimed
            .filter(|rec| rec.provider == PROXMOX)
            .and_then(|rec| rec.state.as_ref())
            .and_then(ProxmoxState::from_value)
            && let Some(login) = self.reuse(r, &g)?
        {
            return Ok(login.machine(self, g));
        }
        let g = self.fresh(r)?;
        match self
            .start(&g, r.cancelled)
            .and_then(|_| self.bootstrap(r, &g, None))
        {
            Ok(login) => Ok(login.machine(self, g)),
            Err(e) => {
                let id = g.id();
                match self.destroy_guest(&g, None) {
                    Err(err) => (r.log)(&format!("Proxmox guest {id} could not be deleted: {err}")),
                    Ok(()) if stopped(r.cancelled) => (r.log)(&format!(
                        "Proxmox guest {id}: the daemon's exit began; deleted"
                    )),
                    _ => (),
                }
                Err(e)
            }
        }
    }
}

//! Agent37 / boat.dev remote provider (row 032-299).
mod api;
mod config;
mod machine;
mod net;
use crate::{
    connect::repository_tree_dir,
    provider::{
        MachineRecord, MachineRequest, MachineResult, ProviderTraits, RemoteMachine,
        RemoteMachineProvider, RemotePlaces, provider_of,
    },
    providers::{
        bootstrap::{BootstrapAborted, GitTree, git_keeper, git_place, unusable},
        config::{recorded_places, recorded_target, string},
    },
};
pub use api::{Agent37Api, Agent37Error, Instance};
pub use config::default_ssh_user;
use config::{BASE, Settings};
use machine::{Parts, State, status_name, until_running};
use squeal_json::Object;
use squeal_worktree::WorktreeEnv;
use std::sync::atomic::Ordering;

// 029 D2: compatibility bindings, one implementation for all SSH bootstraps.
pub mod bootstrap {
    pub use crate::providers::bootstrap::{
        BOOTSTRAP_DEADLINES, BootstrapDeadlines, GitState, GitTree, ensure_git_tree, ensure_node,
        git_state_of, local_git_state,
    };
}
pub mod bundle_cache {
    pub use crate::providers::bootstrap::{
        SINGLE_THREAD_PACK, create_git_bundle, full_bundle_key, shared_full_bundle,
    };
}
pub mod git_index {
    pub use crate::providers::bootstrap::{INDEX_HASH, INDEX_SCRIPT, StagedIndex, staged_index};
}
use bootstrap::{BOOTSTRAP_DEADLINES, ensure_git_tree, ensure_node};

pub const TUNNEL_HOST_TEMPLATE: &str = "{id}-22022.agent37.app";
pub const API_KEY_ENV: &str = "AGENT37_API_KEY";
pub fn valid_instance_id(id: &str) -> bool {
    (1..=63).contains(&id.len())
        && !id.starts_with('-')
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
pub fn tunnel_host(template: &str, id: &str) -> String {
    template.replace("{id}", id)
}

pub struct Agent37Provider;
impl RemoteMachineProvider for Agent37Provider {
    fn traits(&self) -> &ProviderTraits {
        provider_of("agent37").unwrap()
    }
    fn acquire(&self, r: &MachineRequest<'_>, c: &Object) -> MachineResult<Box<dyn RemoteMachine>> {
        (self.traits().validate)(c)?;
        let settings = Settings::new(c);
        if settings.kind == "default" {
            (r.log)(
                r#"Agent37 "default" (gVisor) runs tests 3 to 4 times slower than "vm" and stored false failures in research; prefer "vm""#,
            );
        }
        let api = Agent37Api::new(c, r.env)?;
        check(r)?;
        let result = acquire(r, &settings, &api);
        if result.is_err() {
            check(r)?;
        }
        let (state, parts) = result?;
        Ok(state.machine(api, parts))
    }
    fn reattach(
        &self,
        record: &MachineRecord,
        c: &Object,
        env: &WorktreeEnv,
    ) -> Box<dyn RemoteMachine> {
        let Some(state) = State::from_record(record) else {
            return unusable(
                "agent37",
                record,
                format!("{}: its record names no Agent37 instance", record.id),
            );
        };
        let api = match Agent37Api::new(c, env) {
            Ok(api) => api,
            Err(e) => return unusable("agent37", record, e.to_string()),
        };
        let places = recorded_places(record);
        let git = if record.capabilities.has_git_repository {
            let root = record.worktree_root.to_string_lossy();
            let Ok(here) = WorktreeEnv::new(
                root.as_ref().into(),
                env.temp().into(),
                env.home().into(),
                env.git().into(),
                env.session_node().map(Into::into),
                env.vars().clone(),
            ) else {
                return unusable("agent37", record, "invalid recorded worktree root");
            };
            Some(git_keeper(
                git_place(&places, &here, BOOTSTRAP_DEADLINES),
                None,
            ))
        } else {
            None
        };
        state.machine(
            api,
            Parts {
                log: std::sync::Arc::new(|_| {}),
                target: recorded_target(record, Some(env)),
                places,
                git,
            },
        )
    }
}
fn check(r: &MachineRequest<'_>) -> MachineResult<()> {
    if r.cancelled.is_some_and(|c| c.load(Ordering::Acquire)) {
        return Err(BootstrapAborted("Agent37".into()).into());
    }
    Ok(())
}
fn acquire(
    r: &MachineRequest<'_>,
    s: &Settings<'_>,
    api: &Agent37Api,
) -> MachineResult<(State, Parts)> {
    if let Some(mut tracked) = r
        .claimed
        .filter(|rec| rec.provider == "agent37")
        .and_then(State::from_record)
    {
        let id = &tracked.id;
        let found = api.inspect(id, r.cancelled)?;
        check(r)?;
        if let Some(found) = found {
            let template = tracked.template.as_deref().unwrap_or(BASE);
            let user = s
                .user
                .or(tracked.user.as_deref())
                .unwrap_or_else(|| default_ssh_user(template, found.mount_path.as_deref()));
            if tracked.user.as_deref() != Some(user) {
                tracked.user = Some(user.into());
                tracked.template = Some(template.into());
            }
            let before = status_name(&found.status).to_owned();
            until_running(api, id, found, r.cancelled)?;
            (r.log)(&format!("Agent37 instance {id} reused ({before} before)"));
            let parts = bootstrap(r, s, &tracked)?;
            return Ok((tracked, parts));
        }
        (r.log)(&format!("Agent37 instance {id} is gone; creating another"));
    }
    let body = s.body(r.repository_key)?;
    check(r)?;
    let made = api.create(&body)?;
    if !valid_instance_id(&made.id) {
        return Err("Agent37 created an instance with an unusable id".into());
    }
    let id = made.id.clone();
    let late = check(r).is_err();
    let result = (|| {
        check(r)?;
        let state = State {
            id: id.clone(),
            region: s.region.into(),
            kind: s.kind.into(),
            bootstrap: s.bootstrap.into(),
            template: Some(s.template.into()),
            user: Some(
                s.user
                    .unwrap_or_else(|| default_ssh_user(s.template, made.mount_path.as_deref()))
                    .into(),
            ),
        };
        (r.log)(&format!(
            "Agent37 instance {id} created ({} {}, {})",
            s.region, s.kind, s.template
        ));
        until_running(api, &id, made, r.cancelled)?;
        let parts = bootstrap(r, s, &state)?;
        check(r)?;
        Ok((state, parts))
    })();
    // Only fresh, untracked disks are ours to delete. Never cancel cleanup.
    if result.is_err() {
        match api.remove(&id, None) {
            Err(e) => (r.log)(&format!("Agent37 instance {id}: cleanup failed: {e}")),
            Ok(_) if late => (r.log)(&format!(
                "Agent37 instance {id} created after the daemon's exit began; deleted"
            )),
            Ok(_) if check(r).is_err() => (r.log)(&format!(
                "Agent37 instance {id}: the daemon's exit began; deleted"
            )),
            _ => (),
        }
    }
    result
}
fn bootstrap(r: &MachineRequest<'_>, s: &Settings<'_>, state: &State) -> MachineResult<Parts> {
    check(r)?;
    let id = &state.id;
    let target = s.target(id, state.user.as_deref().unwrap_or("node"), r.env)?;
    let deadlines = BOOTSTRAP_DEADLINES;
    let node = ensure_node(
        r.env,
        &target,
        string(s.config, "node").unwrap_or("node"),
        r.node_version,
        deadlines.node_ms,
        r.cancelled,
    )?;
    let cache = string(s.config, "cache").unwrap_or(".squeal-remote");
    let places = RemotePlaces {
        node,
        cache: cache.into(),
        tree: Some(repository_tree_dir(cache, r.repository_key)),
    };
    let git = if s.bootstrap == "git-bundle" {
        let place = git_place(&places, r.env, deadlines);
        let sent = ensure_git_tree(r.env, &target, &place.tree, deadlines, r.cancelled)?;
        match &sent {
            GitTree::Sent { commit, .. } => (r.log)(&format!(
                "Agent37 instance {id}: git history sent at {commit}"
            )),
            GitTree::None { why } => {
                (r.log)(&format!("Agent37 instance {id}: no git history ({why})"))
            }
            _ => (),
        }
        Some(git_keeper(place, sent.state()))
    } else {
        None
    };
    Ok(Parts {
        log: r.log.clone(),
        target,
        places,
        git,
    })
}
mod tunnel;
pub mod websocket;
pub use tunnel::{Agent37Tunnel, TUNNEL_FAILED, TunnelOptions, open_tunnel, run_tunnel};

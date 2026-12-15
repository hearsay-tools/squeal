//! Manual and automatic prune (026 D12.5/D15.8/D23). The registry owns ordering,
//! revalidation, slots and forgetting. Only the claimed machine reaches a provider.
pub use crate::registry::{Outcome, PruneError, PruneResult};
use crate::{
    lease::{LeaseClock, Liveness, is_slot, recorded_daemon_liveness},
    presence::machine_scope,
    provider::{MachineRecord, RemoteMachine, RemoteMachineProvider},
    prune_unused::UnusedContext,
    registry::{Registry, machines_path},
    settings::load_remote_settings,
};
use squeal_json::JsString;
use squeal_worktree::WorktreeEnv;
use std::{
    ffi::OsStr,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::SystemTime,
};

#[derive(Default)]
pub struct PruneOptions<'a> {
    pub dry_run: bool,
    /// Automatic prunes take only this scope and unscoped records.
    pub scope: Option<&'a str>,
    pub now: Option<i64>,
    pub daemon_live: Option<&'a dyn Fn(&Path) -> Liveness>,
    pub cancelled: Option<Arc<AtomicBool>>,
}

/// The path paired with `PruneResult::problem` for an unreadable registry.
pub fn registry_path(env: &WorktreeEnv) -> PathBuf {
    machines_path(
        env.vars().get(OsStr::new("XDG_STATE_HOME")).map(Path::new),
        env.home(),
    )
}

/// Resolve again for every claim: a pool may have changed during an earlier release.
pub fn reattach(
    record: &MachineRecord,
    env: &WorktreeEnv,
    resolve: impl FnOnce(&str) -> Option<Arc<dyn RemoteMachineProvider>>,
) -> Result<Box<dyn RemoteMachine>, PruneError> {
    let kind = &record.provider;
    let provider = kind
        .as_str()
        .and_then(resolve)
        .ok_or_else(|| PruneError(named("no remote provider \"", kind, "\" in this Squeal")))?;
    if is_slot(record) {
        return Err(PruneError(named(
            "",
            &record.id,
            " is a lease slot, not a machine",
        )));
    }
    let lane = load_remote_settings(env)
        .machine_lane_of(record)
        .ok_or_else(|| {
            PruneError(match &record.pool {
                None => named(
                    &format!("pools.json names no {kind} lane for "),
                    &record.repository_key,
                    "",
                ),
                Some(name) => named(&format!("pools.json names no {kind} pool \""), name, "\""),
            })
        })?;
    Ok(provider.reattach(record, &lane.lane.provider_config, env))
}

fn named(prefix: &str, name: &JsString, suffix: &str) -> JsString {
    let mut message = JsString::from(prefix);
    message.push_js(name);
    message.push_str(suffix);
    message
}

pub fn prune_removed_worktrees(
    env: Arc<WorktreeEnv>,
    options: PruneOptions<'_>,
    mut resolve: impl FnMut(&str) -> Option<Arc<dyn RemoteMachineProvider>> + Send + 'static,
    report: impl FnMut(&MachineRecord, &Outcome),
) -> io::Result<PruneResult> {
    let path = registry_path(&env);
    let db = Registry {
        path: &path,
        cancelled: options.cancelled.as_deref(),
    };
    let now = options.now.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64
    });
    let live = |root: &Path| recorded_daemon_liveness(root, now);
    let ctx = UnusedContext {
        settings: &load_remote_settings(&env),
        automatic: options.scope.is_some(),
        clock: LeaseClock {
            now,
            here: options.scope.unwrap_or(machine_scope()),
            daemon_live: options.daemon_live.unwrap_or(&live),
        },
    };
    let signal = options.cancelled.clone();
    db.prune_reporting(
        ctx,
        options.dry_run,
        move |record, reason| {
            let cancelled = || signal.as_ref().is_some_and(|s| s.load(Ordering::Acquire));
            if cancelled() {
                return Err("release aborted".into());
            }
            let mut machine = reattach(record, &env, &mut resolve)?;
            if cancelled() {
                return Err("release aborted".into());
            }
            machine.release(reason, signal.as_deref())
        },
        report,
    )
}

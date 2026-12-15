//! 026 D7.2, D16. A claimed machine belongs to the new caller's worktree.
//! No hook exit code proves deletion: a failed wake is not MachineGone.
mod answer;
use super::{
    config::{argument_list, env_value, owned_env, recorded_places, recorded_target, string},
    hook::{HookRun, process::AfterSpawn, run_hook_in},
};
use crate::{connect::repository_tree_dir, provider::*};
pub use answer::{Acquired, parse_acquired};
use squeal_json::{Object, Value};
use squeal_worktree::WorktreeEnv;
use std::{collections::BTreeMap, ffi::OsString, sync::atomic::AtomicBool};

pub struct CommandProvider;
struct Context {
    env: WorktreeEnv,
    config: Object,
    vars: BTreeMap<OsString, OsString>,
    repo: String,
}
impl Context {
    fn new(
        env: &WorktreeEnv,
        c: &Object,
        id: &str,
        root: OsString,
        repo: &str,
        node: &str,
    ) -> Self {
        Self {
            env: owned_env(env),
            config: c.clone(),
            repo: repo.into(),
            vars: [
                ("SQUEAL_WORKTREE_ID".into(), id.into()),
                ("SQUEAL_WORKTREE_ROOT".into(), root),
                ("SQUEAL_REPO_KEY".into(), repo.into()),
                ("SQUEAL_NODE_VERSION".into(), node.into()),
            ]
            .into(),
        }
    }
    fn call(
        &self,
        name: &str,
        reason: Option<ReleaseReason>,
        cancelled: Option<&AtomicBool>,
    ) -> MachineResult<String> {
        let Some(value) = self.config.get(name) else {
            return Ok(String::new());
        };
        let argv = argument_list(value, true).ok_or_else(|| format!("invalid {name} hook"))?;
        let default = if matches!(name, "wake" | "acquire") {
            120_000
        } else {
            30_000
        };
        let timeout_ms = self
            .config
            .get("timeoutMs")
            .and_then(crate::settings::number)
            .map_or(default, |n| (n as u64).max(1));
        let mut vars = self.vars.clone();
        if let Some(reason) = reason {
            vars.insert("SQUEAL_RELEASE_REASON".into(), reason.as_str().into());
        }
        // Choose before spawning. A failed hook may already have released the machine.
        let root = self.env.root();
        let cwd = if reason.is_some()
            && (!root.is_dir() || rustix::fs::access(root, rustix::fs::Access::EXEC_OK).is_err())
        {
            self.env.temp()
        } else {
            root
        };
        Ok(run_hook_in(
            HookRun {
                name,
                argv: &argv,
                env: &self.env,
                vars: &vars,
                timeout_ms,
                cancelled,
                stdin: &[],
            },
            cwd,
            // Provisioning may already have allocated a machine. Exit needs
            // its ID to record and release it, still within the hook deadline.
            if name == "acquire" {
                AfterSpawn::DrainAnswer
            } else {
                AfterSpawn::Cancellable
            },
        )?)
    }
    fn machine(mut self, a: Acquired) -> Machine {
        let cache = a
            .cache
            .unwrap_or_else(|| string(&self.config, "cache").unwrap_or_default().into());
        let node = a
            .node
            .unwrap_or_else(|| string(&self.config, "node").unwrap_or_default().into());
        let tree = a
            .capabilities
            .sleep_on_idle
            .then(|| repository_tree_dir(&cache, &self.repo));
        let id = format!("cmd:{}", a.id);
        self.vars.insert("SQUEAL_MACHINE_ID".into(), a.id.into());
        self.vars.insert(
            "SQUEAL_MACHINE_STATE".into(),
            squeal_json::to_string(a.state.as_ref().unwrap_or(&Value::Null)).into(),
        );
        Machine {
            id,
            target: SshTarget {
                destination: a.destination,
                args: a.ssh_args,
                env: Some(self.env.vars().clone()),
                ssh: None,
            },
            places: RemotePlaces { node, cache, tree },
            caps: a.capabilities,
            state: a.state,
            context: self,
        }
    }
    fn recorded(self, r: &MachineRecord) -> Machine {
        let id = r.id.to_string_lossy();
        let places = recorded_places(r);
        let target = recorded_target(r, None);
        self.machine(Acquired {
            id: id.strip_prefix("cmd:").unwrap_or(&id).into(),
            destination: target.destination,
            ssh_args: target.args,
            node: Some(places.node),
            cache: Some(places.cache),
            capabilities: r.capabilities,
            state: r.state.clone(),
        })
    }
}

impl RemoteMachineProvider for CommandProvider {
    fn traits(&self) -> &ProviderTraits {
        provider_of("command").unwrap()
    }
    fn acquire(&self, r: &MachineRequest<'_>, c: &Object) -> MachineResult<Box<dyn RemoteMachine>> {
        (self.traits().validate)(c)?;
        let ctx = Context::new(
            r.env,
            c,
            r.worktree_id,
            r.env.root().into(),
            r.repository_key,
            r.node_version,
        );
        let (machine, verb) = if let Some(record) = r
            .claimed
            .filter(|rec| rec.provider.as_str() == Some("command"))
        {
            let mut m = ctx.recorded(record);
            m.wake(r.cancelled)?;
            (m, "reused")
        } else {
            let a = parse_acquired(&ctx.call("acquire", None, r.cancelled)?)?;
            (ctx.machine(a), "acquired")
        };
        (r.log)(&format!(
            "remote machine {} {verb} at {}",
            machine.id, machine.target.destination
        ));
        Ok(Box::new(machine))
    }
    fn reattach(&self, r: &MachineRecord, c: &Object, env: &WorktreeEnv) -> Box<dyn RemoteMachine> {
        // Unlike the JS daemon, native code has no process.version. Prefer
        // the supplied identity, else probe the registered session Node.
        let node = env_value(env, "SQUEAL_NODE_VERSION")
            .map(str::to_owned)
            .or_else(|| {
                let mut cmd = env.command(env.session_node()?).ok()?;
                let out = super::hook::process::run(cmd.arg("-v"), &[], 5000, None, 1024).ok()?;
                out.status
                    .success()
                    .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            })
            .unwrap_or_default();
        let ctx = Context::new(
            env,
            c,
            &r.worktree_id.to_string_lossy(),
            r.worktree_root.to_string_lossy().as_ref().into(),
            &r.repository_key.to_string_lossy(),
            &node,
        );
        Box::new(ctx.recorded(r))
    }
}
struct Machine {
    id: String,
    target: SshTarget,
    places: RemotePlaces,
    caps: MachineCapabilities,
    state: Option<Value>,
    context: Context,
}
impl RemoteMachine for Machine {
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
        self.caps
    }
    fn state(&self) -> Option<&Value> {
        self.state.as_ref()
    }
    fn wake(&mut self, cancel: Option<&AtomicBool>) -> MachineResult<Option<SshTarget>> {
        self.context.call("wake", None, cancel)?;
        Ok(None)
    }
    fn sleep(&mut self) -> MachineResult<()> {
        self.context.call("sleep", None, None)?;
        Ok(())
    }
    fn release(&mut self, reason: ReleaseReason, cancel: Option<&AtomicBool>) -> MachineResult<()> {
        self.context.call("release", Some(reason), cancel)?;
        Ok(())
    }
}

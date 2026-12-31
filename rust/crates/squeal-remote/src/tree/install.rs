//! Machine setup and per-tree installation. Only this registration sees
//! changes to PATH, including a provisioned manager on a warm install.
use super::{
    host::{HostError, TreeHost},
    lock::locked,
};
use crate::{
    blob_cache::installed_fingerprint,
    package_manager::{ManagerPlace, ManagerTools},
    remote_setup::{SetupAnswer, SetupPlace, run_setup},
    tree_install::{InstallPlace, LOCKFILES, install_tree},
    tree_wire::{HostCore, InstallAnswer},
};
use squeal_json::{JsString, Object};
use squeal_worktree::WorktreeEnv;
use std::{ffi::OsStr, io, path::Path, sync::atomic::AtomicBool};

impl TreeHost {
    pub fn env_path(&self) -> &OsStr {
        self.env
            .vars()
            .get(OsStr::new("PATH"))
            .map(|s| s.as_os_str())
            .unwrap_or_default()
    }
    pub fn install(
        &mut self,
        tools: &ManagerTools,
        output: &mut dyn FnMut(&str),
        cancelled: Option<&AtomicBool>,
    ) -> Result<InstallAnswer, HostError> {
        self.require_held()?;
        let locks = LOCKFILES
            .into_iter()
            .filter_map(|s| self.files.get(&s.into()).map(|e| (s, &e.blob)))
            .collect();
        let keep_modules = self
            .files
            .paths()
            .any(|p| p.as_str().is_some_and(|s| s.starts_with("node_modules/")));
        let _guard = locked(&self.state.join("install.lock"))?;
        self.require_held()?;
        let mut path = None;
        let env = &self.env;
        let answer = install_tree(InstallPlace {
            manager: ManagerPlace {
                env,
                tools,
                managers: &self.state.parent().unwrap().join("pm"),
                output,
                cancelled,
            },
            record: &self.state.join("installed.json"),
            locks: &locks,
            keep_modules,
            on_path: &mut |s| path = Some(s.to_owned()),
        });
        if let Some(path) = path
            && path != self.env_path()
        {
            let mut vars = env.vars().clone();
            vars.insert("PATH".into(), path);
            self.env = WorktreeEnv::new(
                env.root().into(),
                env.temp().into(),
                env.home().into(),
                env.git().into(),
                env.session_node().map(Path::to_owned),
                vars,
            )?;
        }
        answer.map_err(HostError::Error)
    }
    pub fn setup(
        &self,
        path: &str,
        output: &mut dyn FnMut(&str),
        cancelled: Option<&AtomicBool>,
    ) -> Result<SetupAnswer, HostError> {
        self.require_held()?;
        let cache = self
            .state
            .ancestors()
            .nth(2)
            .ok_or_else(|| io::Error::other("no setup directory above trees"))?;
        Ok(run_setup(
            SetupPlace {
                env: &self.env,
                path,
                marks: &cache.join("setup"),
                output,
                cancelled,
                timeout_ms: None,
            },
            locked,
        )?)
    }
    /// Use the identity observed at host start, never a daemon PATH probe.
    pub fn core_environment(
        &self,
        host: &squeal_wire::Host,
        allowlist: &[JsString],
    ) -> io::Result<HostCore> {
        let mut env = Object::new();
        for key in allowlist {
            if let Some(name) = key.as_str()
                && name != "__proto__"
                && let Some(s) = self.env.vars().get(OsStr::new(name))
            {
                env.insert(key, s.to_string_lossy().as_ref());
            }
        }
        Ok(HostCore {
            node_version: host.node_version.clone(),
            platform: host.platform.clone(),
            arch: host.arch.clone(),
            installed_dependencies: installed_fingerprint(self.root())?.into(),
            env,
            git_settings: None, // not known: only `tree-host.ts` is on a machine
        })
    }
}

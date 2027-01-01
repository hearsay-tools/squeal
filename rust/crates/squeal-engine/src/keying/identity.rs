use super::{Observation, invalid};
use squeal_hosts::pytest::environment::Linked;
use squeal_keys::environment::{CoreEnvironment, EnvironmentDescriptor};
use squeal_wire::{BUNDLE_VERSION, HostStarted, RUNNER_HOST_PROTOCOL};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{OsStr, OsString},
    io,
    path::Path,
    sync::Arc,
};

/// The verified machine and the effective launch environment of one project.
#[derive(Clone)]
pub struct Producer {
    pub identity: Identity,
    pub env: Arc<WorktreeEnv>,
}

impl<'a> Observation<'a> {
    pub(super) fn bindings(&self, root: &Path) -> io::Result<BTreeMap<&'a str, &'a Producer>> {
        let mut producers = BTreeMap::new();
        let mut local_js = None;
        for (project, producer) in self.producers {
            if producer.env.root() != root {
                return Err(invalid(format!("foreign producer for {project}")));
            }
            if producers.insert(project.as_str(), producer).is_some() {
                return Err(invalid(format!("duplicate producer for {project}")));
            }
            let identity = &producer.identity;
            if identity.local_js && local_js.replace(identity).is_some_and(|js| js != identity) {
                return Err(invalid("inconsistent JS host identity"));
            }
        }
        Ok(producers)
    }
}

impl Producer {
    pub(super) fn variables(
        &self,
        allowlist: &BTreeSet<&str>,
    ) -> io::Result<Vec<(String, String)>> {
        let mut env = vec![];
        for &name in allowlist {
            if let Some(value) = self.env.vars().get(OsStr::new(name)) {
                let value = value
                    .to_str()
                    .ok_or_else(|| invalid(format!("non-Unicode value of {name}")))?;
                env.push((name.into(), value.into()));
            }
        }
        Ok(env)
    }

    pub(super) fn ci(&self) -> bool {
        ci_mode(self.env.vars())
    }
}

/// The implicit environment input shared by result keys and hook admission.
pub fn ci_mode(vars: &BTreeMap<OsString, OsString>) -> bool {
    let var = |name: &str| vars.get(OsStr::new(name));
    var("CI").is_some_and(|s| !s.is_empty() && s != "false")
        || [
            "GITHUB_ACTIONS",
            "GITLAB_CI",
            "CIRCLECI",
            "BUILDKITE",
            "TF_BUILD",
            "JENKINS_URL",
            "TEAMCITY_VERSION",
            "BITBUCKET_COMMIT",
            "DRONE_BUILD_EVENT",
        ]
        .iter()
        .any(|n| var(n).is_some_and(|s| !s.is_empty()))
}

/// The producer, not the test project's runnerVersion or the daemon's PATH (D14).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
    local_js: bool,
    pub(super) native_install: Option<String>,
    /// A file of the environment behind a link, and its text (032-925).
    pub(super) linked: Option<Linked>,
    version: String,
    platform: String,
    arch: String,
}

impl Identity {
    /// Pass `Session::started()` from this project's live session.
    pub fn host(started: &HostStarted) -> io::Result<Self> {
        let host = &started.host;
        let invalid = || io::Error::other("unverified runner host identity");
        if started.protocol != RUNNER_HOST_PROTOCOL || started.version != BUNDLE_VERSION {
            return Err(invalid());
        }
        let version = host.node_version.as_str().ok_or_else(invalid)?;
        let platform = host.platform.as_str().ok_or_else(invalid)?;
        let arch = host.arch.as_str().ok_or_else(invalid)?;
        if !node_version(version) || platform.is_empty() || arch.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            local_js: true,
            native_install: None,
            linked: None,
            version: version.into(),
            platform: platform.into(),
            arch: arch.into(),
        })
    }

    pub fn native() -> Self {
        Self {
            local_js: false,
            native_install: Some("none".into()),
            linked: None,
            version: "native".into(),
            platform: if cfg!(target_os = "macos") {
                "darwin"
            } else {
                "linux"
            }
            .into(),
            arch: if cfg!(target_arch = "aarch64") {
                "arm64"
            } else {
                "x64"
            }
            .into(),
        }
    }

    /// Capture the admitted Python install, not this root's JS lockfile.
    pub(crate) fn pytest(hash: &str) -> Self {
        Self {
            native_install: Some(hash.into()),
            ..Self::native()
        }
    }

    pub(crate) fn linked(self, linked: Option<Linked>) -> Self {
        Self { linked, ..self }
    }

    pub(crate) fn remote_pytest(hash: &str, platform: &str, arch: &str) -> io::Result<Self> {
        Ok(Self {
            native_install: Some(hash.into()),
            ..Self::container("native", platform, arch)?
        })
    }

    /// Use the inspected machine, or the container key after its exact JS handshake.
    /// A container does not share the worktree's local Node launch.
    pub fn container(version: &str, platform: &str, arch: &str) -> io::Result<Self> {
        if !matches!(platform, "linux" | "darwin")
            || !matches!(arch, "x64" | "arm64")
            || !(version == "native" || node_version(version))
        {
            return Err(io::Error::other("invalid container producer identity"));
        }
        Ok(Self {
            local_js: false,
            native_install: (version == "native").then(|| "container".into()),
            linked: None,
            version: version.into(),
            platform: platform.into(),
            arch: arch.into(),
        })
    }

    pub fn core(&self, installed: &str, env: Vec<(String, String)>) -> CoreEnvironment {
        CoreEnvironment {
            node_version: self.version.clone(),
            platform: self.platform.clone(),
            arch: self.arch.clone(),
            installed_dependencies: installed.into(),
            env,
        }
    }

    /// Whether this is the Node, or the machine, of that key.
    pub(crate) fn is_of(&self, key: &EnvironmentDescriptor) -> bool {
        (&self.version, &self.platform, &self.arch) == (&key.node_version, &key.platform, &key.arch)
    }

    pub(super) fn check(&self, runner: &str) -> io::Result<()> {
        let native = matches!(runner, "pytest" | "process");
        if native != (self.version == "native")
            || (!native
                && !matches!(
                    runner,
                    "node-test" | "node:test" | "vitest" | "jest" | "eslint"
                ))
        {
            return Err(io::Error::other(format!(
                "wrong producer identity for {runner}"
            )));
        }
        Ok(())
    }
}

fn node_version(version: &str) -> bool {
    version
        .strip_prefix('v')
        .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
}

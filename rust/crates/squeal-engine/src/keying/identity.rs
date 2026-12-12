use squeal_keys::environment::CoreEnvironment;
use squeal_wire::{BUNDLE_VERSION, HostStarted, RUNNER_HOST_PROTOCOL};
use std::io;

/// The producer, not the test project's runnerVersion or the daemon's PATH (D14).
#[derive(Clone, Debug)]
pub struct Identity {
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
        if !version
            .strip_prefix('v')
            .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
            || platform.is_empty()
            || arch.is_empty()
        {
            return Err(invalid());
        }
        Ok(Self {
            version: version.into(),
            platform: platform.into(),
            arch: arch.into(),
        })
    }

    pub fn native() -> Self {
        Self {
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

    pub fn core(&self, installed: &str, env: Vec<(String, String)>) -> CoreEnvironment {
        CoreEnvironment {
            node_version: self.version.clone(),
            platform: self.platform.clone(),
            arch: self.arch.clone(),
            installed_dependencies: installed.into(),
            env,
        }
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

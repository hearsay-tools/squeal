//! Native projects re-key once at cutover. No caller or daemon Node probe (032 D14).
use squeal_keys::environment::CoreEnvironment;
use std::env::consts::{ARCH, OS};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeIdentity {
    pub node_version: &'static str,
    pub platform: &'static str,
    pub arch: &'static str,
}

impl NativeIdentity {
    pub fn current() -> Self {
        Self {
            node_version: "native",
            platform: if OS == "macos" { "darwin" } else { OS },
            arch: match ARCH {
                "x86_64" => "x64",
                "aarch64" => "arm64",
                other => other,
            },
        }
    }

    /// For reports that use the wire host shape. The native host is this
    /// process, not a spawned test command or a verified JS handshake.
    pub fn in_process_host(self) -> squeal_wire::Host {
        squeal_wire::Host {
            pid: i64::from(std::process::id()),
            node_version: self.node_version.into(),
            platform: self.platform.into(),
            arch: self.arch.into(),
        }
    }

    /// Supply the project's dependency fingerprint and just its allow-listed variables.
    pub fn core_environment(
        self,
        installed_dependencies: impl Into<String>,
        env: Vec<(String, String)>,
    ) -> CoreEnvironment {
        CoreEnvironment {
            node_version: self.node_version.into(),
            platform: self.platform.into(),
            arch: self.arch.into(),
            installed_dependencies: installed_dependencies.into(),
            env,
        }
    }
}

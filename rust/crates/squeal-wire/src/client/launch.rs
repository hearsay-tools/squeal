use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::{ClientError, HostRunner};

/// Absolute paths. `env` replaces, never extends, the daemon environment.
pub struct Launch {
    pub program: PathBuf,
    pub cli: PathBuf,
    pub cwd: PathBuf,
    pub temp: PathBuf,
    pub env: BTreeMap<OsString, OsString>,
    /// The host lowers itself, its threads and so every test process to this
    /// nice value before it loads a project. Never raised. 0 leaves it alone.
    pub nice: u8,
    /// End what a test leaves running with its run (`leftovers`).
    pub sweeps: bool,
}

impl Launch {
    /// For `Client::start_as`, when more than the launch has to be said.
    pub fn command(mut self, runner: HostRunner) -> Result<Command, ClientError> {
        for path in [&self.program, &self.cli, &self.cwd, &self.temp] {
            if !path.is_absolute() {
                return Err(ClientError::Invalid(format!(
                    "expected absolute path: {}",
                    path.display()
                )));
            }
        }
        // channel.ts: Vitest must not read the user's worker cap itself.
        // The adapter reads the ceiling with the same workersOf parser.
        if let Some(limit) = self.env.remove(OsStr::new("VITEST_MAX_WORKERS")) {
            self.env.insert("SQUEAL_VITEST_MAX_WORKERS".into(), limit);
        }
        let mut cmd = Command::new(self.program);
        cmd.arg("--disable-warning=ExperimentalWarning")
            .arg(self.cli)
            .arg("runner-host")
            .arg(&self.cwd)
            .arg("--runner")
            .arg(runner.as_str());
        if self.nice > 0 {
            cmd.arg("--nice").arg(self.nice.to_string());
        }
        cmd.current_dir(self.cwd)
            .env_clear()
            .envs(self.env)
            .env("TMPDIR", &self.temp)
            .env("TEMP", &self.temp)
            .env("TMP", &self.temp)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Ok(cmd)
    }
}

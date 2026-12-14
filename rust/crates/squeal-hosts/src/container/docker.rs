//! The only Docker transport. Probe logs live in a private worktree temp directory;
//! command logs go through the same pinned append handles as ordinary processes.
use super::{
    Batch, ContainerRunner, Refusal, State,
    consent::{Target, admit},
    guarded,
    preflight::EXECUTABLE,
    read_regular,
};
use crate::process::{
    command::{CommandReport, GenericProcessHost, HostOutcome, ProcessCommand},
    pool::ProcessPoolOptions,
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    hash::{BuildHasher, RandomState},
    io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// Only the consent and guard gates can mint a call.
#[non_exhaustive]
pub struct DockerCall<'a> {
    pub worktree: &'a WorktreeEnv,
    pub command: ProcessCommand,
    pub timeout_ms: u64,
    pub cancel: Option<&'a AtomicBool>,
    pub nice: u8,
}

pub trait DockerCli: Sync {
    fn invoke(&self, call: DockerCall<'_>) -> CommandReport;
}

pub struct RealDocker;
impl DockerCli for RealDocker {
    fn invoke(&self, call: DockerCall<'_>) -> CommandReport {
        let mut host = GenericProcessHost::new(call.worktree);
        host.nice = call.nice;
        host.run(
            &call.command,
            &ProcessPoolOptions {
                timeout_ms: Some(call.timeout_ms),
                cancel: call.cancel,
                kill_grace_ms: 250,
                ..Default::default()
            },
        )
    }
}

pub(super) fn nonce() -> String {
    format!("{:016x}", RandomState::new().hash_one(std::process::id()))
}

// Docker can return the same code and stderr as the payload. Have the shell
// already required by preflight record completion on the shared cache mount,
// never in either payload log. The path is $0; all payload words stay argv.
// Isolate the executable and interpreter probe from the payload's shell state.
fn payload_wrapper() -> String {
    format!(
        concat!(
            r#"if ({}); then (exec "$@"); code=$?; record=$code; "#,
            r#"else printf '%s is not executable inside the container\n' "$1" >&2; "#,
            r#"code=127; record=missing; fi; set -C; printf '%s' "$record" > "$0"; exit "$code""#,
        ),
        EXECUTABLE
    )
}

struct Scratch(PathBuf);
impl Scratch {
    fn new(parent: &Path) -> io::Result<Self> {
        let dir = parent.join(format!("docker-{}", nonce()));
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        Ok(Self(dir))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        // Best effort only on drop. Never remove the parent worktree temp.
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) struct Session<'a, 'env> {
    pub host: &'a ContainerRunner<'env>,
    pub target: &'a Target,
    pub cancel: Option<&'a AtomicBool>,
}

impl Session<'_, '_> {
    pub fn refusal(&self, state: State, message: impl AsRef<str>) -> Refusal {
        Refusal::new(state, &self.host.opts.target, message)
    }

    pub(super) fn authorize(&self) -> Result<(), Refusal> {
        if admit(self.host.env, &self.host.opts)? != *self.target {
            return Err(self.refusal(
                State::Unconsented,
                "its configuration changed; retry with the current target",
            ));
        }
        Ok(())
    }

    pub fn exec(
        &self,
        id: &str,
        options: &[&str],
        payload: &[String],
        batch: &Batch,
    ) -> Result<CommandReport, Refusal> {
        let scratch = Scratch::new(&self.host.opts.cache)
            .map_err(|e| self.refusal(State::StartFailed, format!("docker exec scratch: {e}")))?;
        let status = scratch.0.join("exit");
        let path = status.to_string_lossy();
        let wrapper = payload_wrapper();
        let mut operands = vec![id, "sh", "-c", &wrapper, &path];
        operands.extend(payload.iter().map(String::as_str));
        let args =
            guarded("exec", options, &operands).map_err(|e| self.refusal(State::StartFailed, e))?;
        self.authorize()?;
        self.check_cancel(self.cancel)?;
        let report = self.host.cli.invoke(DockerCall {
            worktree: self.host.env,
            command: ProcessCommand::new("docker", args, &batch.stdout, &batch.stderr),
            timeout_ms: batch.timeout_ms,
            cancel: self.cancel,
            nice: self.host.nice,
        });
        self.confirm_exit(&report, &status)?;
        Ok(report)
    }

    fn confirm_exit(&self, report: &CommandReport, status: &Path) -> Result<(), Refusal> {
        let detail = match &report.outcome {
            HostOutcome::Error(_) => return Ok(()), // Includes cancellation and timeout.
            HostOutcome::Fail(failure) => failure.described.summary.to_string(),
            HostOutcome::Pass => "client exited successfully".into(),
        };
        let unconfirmed = |why: &str| {
            self.refusal(
                State::DockerUnreachable,
                format!("docker exec did not confirm the payload exit ({why}): {detail}"),
            )
        };
        let recorded = read_regular(status, 7).map_err(|e| unconfirmed(&e.to_string()))?;
        let code = report.exit.as_ref().and_then(|exit| exit.code);
        if recorded == "missing" && code == Some(127) {
            return Err(self.refusal(State::CommandMissing, format!("docker exec: {detail}")));
        }
        if !code.is_some_and(|c| recorded == c.to_string()) {
            return Err(unconfirmed("exit status mismatch"));
        }
        Ok(())
    }

    pub fn probe(
        &self,
        command: &str,
        options: &[&str],
        operands: &[&str],
    ) -> Result<String, Refusal> {
        self.authorize()?;
        self.control(command, options, operands, self.cancel)
    }

    // Only teardown of this runner's recorded ID survives revocation. A stale
    // listing (even with our PID) needs live consent for each Docker call.
    pub fn remove(&self, id: &str) -> Result<(), Refusal> {
        let cleanup = |command: &str, options: &[&str], operands: &[&str]| {
            if !self.host.owns(id) {
                self.authorize()?;
            }
            self.control(command, options, operands, self.cancel)
        };
        let opts = [
            "--all",
            "--no-trunc",
            "--filter=label=org.squeal.managed=true",
            &format!("--filter=id={id}"),
            "--format={{.ID}}",
        ];
        let ids = cleanup("ps", &opts, &[])?;
        if ids.lines().any(|line| line.split('\t').next() == Some(id)) {
            cleanup("rm", &["--force"], &["--", id])?;
        }
        Ok(())
    }

    pub fn remove_launch(&self, name: &str) -> Result<(), Refusal> {
        self.authorize()?;
        let ids = self.control(
            "ps",
            &[
                "--all",
                "--no-trunc",
                "--filter=label=org.squeal.managed=true",
                &format!("--filter=label=org.squeal.pid={}", std::process::id()),
                &format!("--filter=name={name}"),
                "--format={{.ID}}\t{{.Names}}",
            ],
            &[],
            None,
        )?;
        for (id, found) in ids.lines().filter_map(|line| line.split_once('\t')) {
            if found == name {
                // The CLI may have been cancelled after Docker created
                // this launch. Its teardown must survive the stop flag.
                Session {
                    host: self.host,
                    target: self.target,
                    cancel: None,
                }
                .remove(id)?;
            }
        }
        Ok(())
    }

    fn check_cancel(&self, cancel: Option<&AtomicBool>) -> Result<(), Refusal> {
        if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Acquire)) {
            return Err(self.refusal(State::Cancelled, "command cancelled"));
        }
        Ok(())
    }
    fn control(
        &self,
        command: &str,
        options: &[&str],
        operands: &[&str],
        cancel: Option<&AtomicBool>,
    ) -> Result<String, Refusal> {
        let failure = |reason: &str| {
            self.refusal(
                State::DockerUnreachable,
                format!("Docker did not answer: docker {command} failed: {reason}"),
            )
        };
        let io_error = |e: io::Error| failure(&e.to_string());
        let args = guarded(command, options, operands).map_err(|e| failure(&e))?;
        let dir = Scratch::new(self.host.env.temp()).map_err(io_error)?;
        let cmd = ProcessCommand::new("docker", args, dir.0.join("out"), dir.0.join("err"));
        self.check_cancel(cancel)?;
        let report = self.host.cli.invoke(DockerCall {
            worktree: self.host.env,
            command: cmd,
            timeout_ms: self.host.probe_timeout_ms,
            cancel,
            nice: self.host.nice,
        });
        if report.cancelled {
            return Err(self.refusal(State::Cancelled, "command cancelled"));
        }
        if report.expired {
            return Err(failure("timed out"));
        }
        let exit = report.exit.ok_or_else(|| failure("not started"))?;
        if let Some(e) = exit.error {
            return Err(failure(&e));
        }
        const LIMIT: u64 = 16 * 1024 * 1024;
        if exit.code == Some(0) {
            return read_regular(&report.stdout, LIMIT).map_err(io_error);
        }
        let stderr = read_regular(&report.stderr, LIMIT).map_err(io_error)?;
        if command == "image inspect" && stderr.to_ascii_lowercase().contains("no such image") {
            let image = operands[1];
            return Err(self.refusal(State::ImageMissing, format!(
                "no local image {image}; Squeal never builds or pulls one, so build it and its tests run"
            )));
        }
        let text = stderr.trim();
        let tail = text
            .char_indices()
            .rev()
            .nth(499)
            .map_or(text, |(i, _)| &text[i..]);
        if tail.is_empty() {
            return Err(failure(&format!(
                "exit {:?}, signal {:?}",
                exit.code, exit.signal
            )));
        }
        Err(failure(tail))
    }
}

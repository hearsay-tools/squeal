//! One command with an optional batch of worktree-relative test file arguments.
use super::{
    ContainerKey, Refusal, State,
    docker::{Cut, Session},
    key::SLOTS,
    shell::Shell,
};
use crate::process::{
    command::{CommandReport, HostOutcome, ProcessCommand},
    group::ProcessExit,
};
use squeal_json::JsString;
use squeal_wire::leftovers::Mark;
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

type BeforeSignal = dyn Fn(&ProcessCommand) + Send + Sync;

pub struct Batch {
    pub command: String,
    pub args: Vec<String>,
    pub files: Vec<PathBuf>,
    /// Per-run isolation variables only. Other env comes from the admitted target.
    pub slots: BTreeMap<String, String>,
    /// Of a run of tests: what they leave running ends with it.
    pub mark: Option<Mark>,
    pub stdout: PathBuf,
    pub stderr: PathBuf,
    pub timeout_ms: u64,
    /// Freeze evidence before stopping the Docker client, not after container cleanup.
    pub before_signal: Option<Box<BeforeSignal>>,
}

impl Batch {
    pub fn new(
        command: impl Into<String>,
        stdout: PathBuf,
        stderr: PathBuf,
        timeout_ms: u64,
    ) -> Self {
        Self {
            command: command.into(),
            args: vec![],
            files: vec![],
            slots: BTreeMap::new(),
            mark: None,
            stdout,
            stderr,
            timeout_ms,
            before_signal: None,
        }
    }
}

#[derive(Debug)]
pub struct ContainerReport {
    pub key: ContainerKey,
    pub remote: String,
    pub failure: Option<JsString>,
    pub outcome: HostOutcome,
    pub exit: Option<ProcessExit>,
    pub expired: bool,
    pub cancelled: bool,
    pub stdout: PathBuf,
    pub stderr: PathBuf,
    pub cleanup_error: Option<Refusal>,
}

impl ContainerReport {
    pub(super) fn from_command(target: &str, key: ContainerKey, report: CommandReport) -> Self {
        let remote = format!("container {target}");
        let failure = match &report.outcome {
            HostOutcome::Pass => None,
            HostOutcome::Error(e) | HostOutcome::Fail(e) => {
                let mut summary = e.described.summary.clone();
                summary.push_str(&format!(" (in {remote})"));
                Some(summary)
            }
        };
        Self {
            key,
            remote,
            failure,
            outcome: report.outcome,
            exit: report.exit,
            expired: report.expired,
            cancelled: report.cancelled,
            stdout: report.stdout,
            stderr: report.stderr,
            cleanup_error: None,
        }
    }
}

impl Session<'_, '_> {
    fn relative<'a>(&self, path: &'a Path) -> Result<&'a str, Refusal> {
        let rel = path.strip_prefix(self.host.env.root()).unwrap_or(path);
        rel.to_str()
            .filter(|s| {
                !s.is_empty()
                    && !rel.is_absolute()
                    && !rel.components().any(|c| c == Component::ParentDir)
            })
            .ok_or_else(|| {
                self.refusal(
                    State::StartFailed,
                    format!("expected a worktree file: {}", path.display()),
                )
            })
    }

    pub fn translate(&self, word: &str) -> Result<String, Refusal> {
        let path = Path::new(word);
        if !path.starts_with(self.host.env.root()) {
            return Ok(word.into());
        }
        let dir = Path::new(&self.target.workdir);
        if path == self.host.env.root() {
            return Ok(self.target.workdir.clone());
        }
        Ok(dir
            .join(self.relative(path)?)
            .to_string_lossy()
            .into_owned())
    }

    /// The command and its arguments, by their names in the container.
    pub fn words(&self, batch: &Batch) -> Result<Vec<String>, Refusal> {
        let mut words = vec![self.translate(&batch.command)?];
        for arg in &batch.args {
            words.push(self.translate(arg)?);
        }
        for file in &batch.files {
            let rel = self.relative(file)?;
            words.push(if rel.starts_with('-') {
                format!("./{rel}")
            } else {
                rel.to_owned()
            });
        }
        Ok(words)
    }

    fn slots(&self, batch: &Batch) -> Result<(), Refusal> {
        match batch.slots.keys().find(|k| !SLOTS.contains(&k.as_str())) {
            Some(k) => Err(self.refusal(
                State::StartFailed,
                format!("not a container slot variable: {k}"),
            )),
            None => Ok(()),
        }
    }

    pub fn execute_in(
        &self,
        shell: Shell,
        id: &str,
        batch: &Batch,
    ) -> Result<(CommandReport, Option<Shell>, Option<Cut>), Refusal> {
        self.slots(batch)?;
        self.exec_in(shell, id, &self.words(batch)?, batch)
    }

    pub fn execute(
        &self,
        id: &str,
        batch: &Batch,
    ) -> Result<(CommandReport, Option<Cut>), Refusal> {
        self.slots(batch)?;
        let mut options = vec![
            "--interactive".to_owned(),
            format!("--workdir={}", self.target.workdir),
        ];
        for (k, v) in &batch.slots {
            options.push(format!("--env={k}={v}"));
        }
        let words = self.words(batch)?;
        let options: Vec<_> = options.iter().map(String::as_str).collect();
        self.exec(id, &options, &words, batch)
    }
}

use super::{BatchExit, BatchReport, Outcome, RunEnd, RunReport, command};
use crate::{
    identity::NativeIdentity,
    process::{group::Signal, pool::UnitExit},
};
use rustix::fs::{Mode, OFlags, open};
use squeal_keys::js::sort_utf16;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::Path,
};

pub(super) fn read_log(path: &Path) -> io::Result<String> {
    let fd = match open(
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(rustix::io::Errno::NOENT) => return Ok(String::new()),
        Err(e) => return Err(io::Error::other(format!("{}: {e}", path.display()))),
    };
    let file = File::from(fd);
    if !file.metadata()?.is_file() {
        return Err(io::Error::other(format!(
            "not a pytest log: {}",
            path.display()
        )));
    }
    read_stream(file)
}

pub(super) fn read_stream(mut file: File) -> io::Result<String> {
    let mut data = vec![];
    file.read_to_end(&mut data)?;
    Ok(String::from_utf8_lossy(&data).into_owned())
}

impl RunReport {
    pub(super) fn new(project: &str) -> Self {
        Self {
            project: project.into(),
            identity: NativeIdentity::current(),
            end: RunEnd::Completed,
            duration_ms: 0,
            cancelled: false,
            moved: false,
            completed: vec![],
            batches: vec![],
            session: vec![],
            failure: None,
            ended_early: false,
            notes: vec![],
        }
    }
    pub(super) fn changed(mut self) -> Self {
        self.moved = true;
        let msg = format!(
            "pytest project {:?}: Python environment changed; discard results and re-key before retrying",
            self.project
        );
        self.refused(msg)
    }
    pub(super) fn refused(mut self, note: String) -> Self {
        self.end = RunEnd::Crashed;
        self.notes.push(note.clone());
        self.failure = Some(note);
        self
    }
    pub(super) fn merge(
        &mut self,
        parsed: BatchReport,
        unit: &UnitExit,
        files: Vec<String>,
        stderr: &Path,
        checks: &BTreeMap<String, Vec<String>>,
    ) -> io::Result<Option<String>> {
        let exit = &unit.exit;
        let index = self.batches.len();
        if !parsed.refused.is_empty() && self.failure.is_none() {
            let flags = parsed
                .refused
                .iter()
                .map(|f| format!("{f} (in pytest's resolved options)"))
                .collect::<Vec<_>>();
            let note = command::refusal(&self.project, &flags);
            self.notes.push(note.clone());
            self.failure = Some(note);
        }
        if exit.code == Some(5) && files.iter().any(|file| !checks.contains_key(file)) {
            self.notes.push(format!(
                "pytest project {:?} collected nothing in {}.",
                self.project,
                files.join(", ")
            ));
        }
        // Local pytest runs without xdist. A second reporter is unexpected.
        if parsed.unmatched_failure || parsed.multiple_reporters {
            self.failure.get_or_insert_with(|| {
                format!(
                    "pytest: conflicting file identities or an unassigned failure in {}",
                    files.join(", ")
                )
            });
        }
        // Exit 1 means tests failed. An apparently complete stream with no
        // failure evidence (e.g. truncated in place) cannot certify a pass.
        let lost_failure = exit.code == Some(1)
            && parsed.completed.len() == files.len()
            && !parsed.completed.iter().any(|file| {
                file.file_error.is_some() || file.results.iter().any(|r| r.outcome == Outcome::Fail)
            });
        // A handler may keep emitting after TERM. Only the default termination
        // preserves proof that the completed items preceded our signal.
        let trusted = !lost_failure
            && parsed.refused.is_empty()
            && !matches!(exit.code, Some(3 | 4))
            && exit.error.is_none()
            && (!unit.signalled || exit.signal == Some(Signal::TERM.as_raw()));
        let missing = files
            .iter()
            .filter(|file| !trusted || !parsed.completed.iter().any(|f| f.path == **file))
            .cloned()
            .collect::<Vec<_>>();
        if trusted {
            self.completed.extend(parsed.completed);
            self.session.extend(parsed.session);
            if !parsed.address_ids.is_empty() {
                let ids = parsed
                    .address_ids
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                self.notes.push(format!("pytest project {:?}: these test ids hold a memory address, so they change every run: {}.",self.project,ids.join(", ")));
            }
        }
        self.batches.push(BatchExit {
            index,
            files,
            exit: exit.clone(),
            signalled: unit.signalled,
            session_finished: parsed.session_finished,
        });
        if missing.is_empty() {
            return Ok(None);
        }
        let mut reason = if lost_failure {
            "exit code 1 without a reported failure".to_owned()
        } else if let Some(e) = &exit.error {
            e.clone()
        } else if let Some(sig) = exit.signal {
            format!("signal {sig}")
        } else {
            format!("exit code {}", exit.code.unwrap_or(-1))
        };
        let log = read_log(stderr)?;
        let mut lines = log.trim().lines().rev().take(3).collect::<Vec<_>>();
        lines.reverse();
        if !lines.is_empty() {
            reason.push_str(": ");
            reason.push_str(&lines.join(" | "));
        }
        Ok(Some(format!("{} ({reason})", missing.join(", "))))
    }
    pub(super) fn finish(
        &mut self,
        cancelled: bool,
        expired: bool,
        limit: Option<u64>,
        total: usize,
        unfinished: Vec<String>,
    ) {
        sort_utf16(&mut self.session);
        self.session.dedup();
        self.cancelled = cancelled;
        self.ended_early =
            self.failure.is_none() && (expired || (!cancelled && !unfinished.is_empty()));
        if expired {
            self.end = RunEnd::TimedOut;
            self.failure.get_or_insert_with(|| {
                format!(
                    "deadline of {} ms passed with {} of {total} test files unfinished",
                    limit.unwrap_or_default(),
                    total - self.completed.len()
                )
            });
        } else if !cancelled && !unfinished.is_empty() {
            if self.completed.is_empty() {
                self.end = RunEnd::Crashed;
            }
            self.failure.get_or_insert_with(|| {
                format!(
                    "pytest ended without a complete report for {}",
                    unfinished.join(", ")
                )
            });
        }
        if self.failure.is_none()
            && total == self.completed.len()
            && self.completed.iter().all(|f| {
                f.file_error.is_none() && f.results.iter().all(|r| r.outcome == Outcome::Skip)
            })
        {
            let skipped = self
                .completed
                .iter()
                .map(|f| f.results.len() + usize::from(f.skipped.is_some()))
                .sum::<usize>();
            if skipped > 0 {
                self.notes.push(format!("pytest project {:?} skipped every collected test ({skipped} skipped); check for a missing setting or service.",self.project));
            }
        }
    }
}

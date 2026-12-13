//! Private owner-to-hook observations. Never serialize these as a service status.
use super::{
    Handle,
    handle::{Command, Response},
    projection,
};
use squeal_engine::{
    assembly::{HookFileView, StatusView},
    outcomes::{Check, Known, Outcome, Provenance},
};
use squeal_scheduler::{Kind, Phase};
use std::{
    io::{self, ErrorKind::FileTooLarge},
    time::{Duration, Instant},
};

/// Equality deliberately excludes clocks, host PIDs and notification counts.
#[derive(Debug, PartialEq, Eq)]
pub struct Evidence {
    pub registration: String,
    pub revision: i64,
    pub withdrawals: u64,
    pub fresh: bool,
    pub ready: bool,
    pub quiet: bool,
    pub refining: bool,
    pub omitted: Option<usize>,
    pub hold_until: Option<u64>,
    pub conflict: bool,
    pub files: Vec<File>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct File {
    pub project: String,
    pub path: String,
    /// Inventory key, including historical or unmade keys. See `keyed`.
    pub key: String,
    pub keyed: bool,
    pub current: bool,
    pub phase: Option<Phase>,
    pub tier: Option<Kind>,
    pub owner: Option<String>,
    pub required: bool,
    pub closure: Closure,
    pub known: Option<Run>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Closure {
    pub dependencies: String,
    pub runtime: String,
    pub view: Option<String>,
    pub unmade: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    pub key: Option<String>,
    pub run: Provenance,
    pub recorded_at: i64,
    pub remote: Option<String>,
    pub checks: Vec<ResultRow>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResultRow {
    pub check: Check,
    pub outcome: Outcome,
}

impl Handle {
    /// One dispatch for all open required test groups. Count queued and running files.
    pub fn request_groups(&self, names: &[&str], deadline: Instant) -> io::Result<usize> {
        let deadline = deadline.min(Instant::now() + Duration::from_secs(2));
        if names.is_empty()
            || names.len() > 1024
            || names
                .iter()
                .try_fold(256 * 1024usize, |n, s| n.checked_sub(s.len()))
                .is_none()
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let names = names.iter().map(|&name| name.to_owned()).collect();
        let Response::Queued(count) = self.send(Command::Groups(names), deadline, false)? else {
            unreachable!()
        };
        Ok(count)
    }
    /// Only after successful end-turn. Do not request a group or change its moment.
    pub fn nudge_pending(&self, deadline: Instant) -> io::Result<()> {
        let deadline = deadline.min(Instant::now() + Duration::from_millis(100));
        self.send(Command::Nudge, deadline, false).map(drop)
    }

    /// Force a full reconciliation, including a final check for shared growth.
    pub fn evidence(&self, deadline: Instant) -> io::Result<Evidence> {
        self.read_evidence(Command::Evidence, deadline)
    }
    /// Inspect pending work during discovery or a long flight. Never a current claim.
    pub fn hook_status(&self, deadline: Instant) -> io::Result<Evidence> {
        self.read_evidence(Command::Inspect, deadline)
    }
    fn read_evidence(&self, command: Command, deadline: Instant) -> io::Result<Evidence> {
        let Response::Evidence(result) = self.send(command, deadline, false)? else {
            unreachable!()
        };
        result
    }
    /// Use the original handle and deadline. Also recheck the outer service/consumer pins.
    pub fn recheck(&self, before: &Evidence, deadline: Instant) -> io::Result<bool> {
        Ok(before.fresh
            && before.registration == self.incarnation()
            && self.evidence(deadline)? == *before)
    }
}

struct Budget {
    bytes: usize,
    checks: usize,
}
impl Budget {
    fn charge(&mut self, n: usize) -> io::Result<()> {
        self.bytes = self.bytes.checked_sub(n).ok_or(FileTooLarge)?;
        Ok(())
    }
    fn admit(&mut self, row: &HookFileView<'_>) -> io::Result<()> {
        let f = &row.file;
        for s in [
            f.project,
            f.path,
            f.key,
            row.owner.unwrap_or_default(),
            row.dependencies,
            row.runtime,
            row.view.unwrap_or_default(),
        ] {
            self.charge(s.len())?;
        }
        if let Some(k) = f.known {
            self.history(k)?;
        }
        Ok(())
    }
    fn history(&mut self, k: &Known) -> io::Result<()> {
        self.checks = self
            .checks
            .checked_sub(k.states.len())
            .ok_or(FileTooLarge)?;
        for s in [
            Some(&k.run.run_id),
            Some(&k.run.worktree),
            k.run.commit.as_ref(),
            k.key.as_ref(),
            k.remote.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            self.charge(s.len())?;
        }
        for state in &k.states {
            if let Check::Test(name) = &state.check {
                // JsString stores ill-formed names as UTF-16, never lossy TEXT.
                self.charge(name.as_str().map_or_else(|| name.len_utf16() * 2, str::len))?;
            }
        }
        Ok(())
    }
}

fn history(k: &Known) -> Run {
    Run {
        key: k.key.clone(),
        run: k.run.clone(),
        recorded_at: k.recorded_at,
        remote: k.remote.clone(),
        checks: k
            .states
            .iter()
            .map(|s| ResultRow {
                check: s.check.clone(),
                outcome: s.outcome,
            })
            .collect(),
    }
}

pub(super) fn capture(view: &StatusView<'_>, refresh: bool) -> io::Result<Evidence> {
    let c = view.control();
    let mut budget = Budget {
        bytes: projection::budget(c.files, c.hosts).map_err(|_| FileTooLarge)?,
        checks: 65_536,
    };
    budget.charge(view.incarnation().len())?;
    let omitted = view.omitted();
    let refining = view.refining();
    let fresh = refresh && c.ready && !c.quiet && !refining && omitted == Some(0);
    // No owned strings until the entire selection fits. No diagnostic copies.
    let mut rows = Vec::with_capacity(c.files);
    for row in view.hook_files() {
        budget.admit(&row)?;
        rows.push(row);
    }
    // Match test_file_keys ORDER BY project, path. FileId order belongs to status only.
    rows.sort_unstable_by_key(|r| (r.file.project, r.file.path));
    let files = rows
        .into_iter()
        .map(|row| {
            let f = row.file;
            File {
                project: f.project.into(),
                path: f.path.into(),
                key: f.key.into(),
                keyed: fresh && row.keyed,
                current: fresh && f.current,
                phase: f.phase,
                tier: row.tier,
                owner: row.owner.map(str::to_owned),
                required: row.required,
                closure: Closure {
                    dependencies: row.dependencies.into(),
                    runtime: row.runtime.into(),
                    view: row.view.map(str::to_owned),
                    unmade: row.unmade,
                },
                known: f.known.map(history),
            }
        })
        .collect();
    Ok(Evidence {
        registration: view.incarnation().into(),
        revision: c.revision,
        withdrawals: view.withdrawals(),
        ready: c.ready,
        quiet: c.quiet,
        refining,
        fresh,
        omitted,
        hold_until: c.hold_until,
        conflict: c.conflict,
        files,
    })
}

#[test]
fn checks_and_all_projected_run_fields_share_the_admission_budget() {
    use squeal_engine::outcomes::State;
    use squeal_json::JsString;
    let known = Known {
        run: Provenance {
            worktree: "w".into(),
            run_id: "run".into(),
            revision: 1,
            commit: Some("sha".into()),
            dirty: false,
        },
        key: Some("key".into()),
        remote: Some("peer".into()),
        recorded_at: 4,
        states: vec![State {
            check: Check::Test(JsString::from_utf16(vec![0xd800])),
            outcome: Outcome::Pass,
            duration_ms: None,
            location: None,
            summary: Some("not projected".into()),
            fingerprint: None,
        }],
    };
    // 1 + 3 + 3 + 3 + 4 + 2; no diagnostic charge or replacement character.
    let mut budget = Budget {
        bytes: 16,
        checks: 1,
    };
    budget.history(&known).unwrap();
    assert_eq!(budget.bytes, 0);
    assert_eq!(history(&known).checks[0].check, known.states[0].check);
    for (bytes, checks) in [(15, 1), (16, 0)] {
        assert_eq!(
            Budget { bytes, checks }.history(&known).unwrap_err().kind(),
            FileTooLarge
        );
    }
}

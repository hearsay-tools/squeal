//! Private owner-to-hook observations. Never serialize these as a service status.
mod budget;
use super::{
    Handle,
    handle::{Command, Response},
};
use squeal_engine::{
    assembly::{FileDetailView, StatusView},
    outcomes::{Check, Known, Outcome, Provenance},
};
use squeal_scheduler::{Kind, Phase};
use squeal_store::repos::TestFileRef;
use std::{
    io,
    time::{Duration, Instant},
};

/// Equality deliberately excludes clocks, host PIDs and notification counts.
#[derive(PartialEq)]
pub struct Evidence {
    policy: std::sync::Arc<squeal_policy::LoadedPolicy>,
    // Comparisons of existing publications bind the ledger before the SQL guard.
    ledger: Option<Ledger>,
    /// A stamp covered by the final journal check. Absent for inspection.
    pub growth: Option<u64>,
    pub worktree: String,
    pub registration: String,
    pub revision: i64,
    pub withdrawals: u64,
    pub fresh: bool,
    pub ready: bool,
    pub quiet: bool,
    pub refining: bool,
    /// `Control::unconfirmed`. Compared by `same`, as a list can open again: a
    /// message that says how many are open has to be of this moment.
    pub unconfirmed: usize,
    /// Which of `files` are such, in order. Compared too.
    pub open: Vec<usize>,
    pub omitted: Option<usize>,
    /// `StatusView::filters_from`.
    pub filters_from: Vec<(String, String)>,
    pub hold_until: Option<u64>,
    pub conflict: bool,
    /// A file with a new failure runs once more (032-904). Its start changes
    /// nothing here, its end does. Not compared.
    pub(crate) looks_again: bool,
    /// The engine knows of no edit since its last publication. Not compared by
    /// `same`: a comparison with the disk says more.
    pub(crate) no_edit: bool,
    /// `StatusView::reached`. Not compared: it says nothing of the files here.
    pub(crate) reached: usize,
    pub files: Vec<File>,
}

#[derive(Clone, Copy, PartialEq)]
struct Ledger {
    running: bool,
    stamp: [u8; 32],
}

impl Evidence {
    /// Snapshot data without any live owner authority. Only the owner can
    /// bind a fresh publication to a Cut or confirm its private ledger stamp.
    pub fn new(
        worktree: &str,
        registration: &str,
        policy: std::sync::Arc<squeal_policy::LoadedPolicy>,
        revision: i64,
    ) -> Self {
        Self {
            worktree: worktree.into(),
            registration: registration.into(),
            policy,
            revision,
            ledger: None,
            growth: None,
            withdrawals: 0,
            ready: false,
            quiet: false,
            refining: false,
            unconfirmed: 0,
            open: vec![],
            fresh: false,
            omitted: None,
            filters_from: vec![],
            hold_until: None,
            conflict: false,
            looks_again: false,
            no_edit: false,
            reached: 0,
            files: vec![],
        }
    }

    pub(super) fn stamp(
        &mut self,
        tx: &rusqlite::Transaction<'_>,
        worktree: &str,
        running: bool,
        pin_idle: bool,
    ) -> rusqlite::Result<()> {
        self.growth = Some(crate::inventory::stamp(tx)?);
        if running || pin_idle || self.files.iter().any(|f| f.phase == Some(Phase::Queued)) {
            let stamp = tx.query_row(
                "SELECT value FROM meta WHERE key='dev.ledger.'||?||'.stamp'",
                [worktree],
                |r| {
                    let stamp = r.get_ref(0)?.as_str()?;
                    // 032-62 scratch cursor: 128-bit nonce, colon, HEAD digest.
                    if stamp.len() != 32 + 1 + 64
                        || !stamp.split_once(':').is_some_and(|(nonce, head)| {
                            nonce.len() == 32
                                && nonce
                                    .bytes()
                                    .chain(head.bytes())
                                    .all(|b| b.is_ascii_hexdigit())
                        })
                    {
                        return Err(rusqlite::Error::InvalidQuery);
                    }
                    Ok(squeal_keys::digest::sha256(&[stamp.as_bytes()]))
                },
            )?;
            self.ledger = Some(Ledger { running, stamp });
        }
        Ok(())
    }

    /// The whole publication, as a later look at the disk found it.
    fn same(&self, mut after: Self, allow_edit_launch: bool) -> bool {
        if self.ledger.is_none() {
            after.ledger = after.ledger.filter(|l| l.running);
        } else if allow_edit_launch
            && self.ledger.as_ref().is_some_and(|l| !l.running)
            && after.ledger.as_ref().is_some_and(|l| l.running)
        {
            // Queued and running both project pending for test news. Accept
            // only the launch of one Edit flight. Keep the nonce, witnesses,
            // keys and all other fields in the ordinary equality comparison.
            let mut launch = None;
            for (a, b) in self.files.iter().zip(&mut after.files) {
                if let Some(Phase::Running(id)) = b.phase {
                    if launch.replace(id).is_some_and(|other| other != id)
                        || a.phase != Some(Phase::Queued)
                        || b.tier != Some(Kind::Edit)
                        || !a.keyed
                        || a.current
                    {
                        return false;
                    }
                    b.phase = Some(Phase::Queued);
                    b.tier = None;
                }
            }
            if launch.is_some()
                && let Some(l) = &mut after.ledger
            {
                l.running = false;
            }
        }
        after.looks_again = self.looks_again;
        after.no_edit = self.no_edit;
        after.reached = self.reached;
        after == *self
    }
    /// For a look that did not pin an idle ledger. A store read after it must
    /// compare the ledger's stamp.
    pub(crate) fn holds(&self, mut after: Self, allow_edit_launch: bool) -> bool {
        if after.ledger.is_none() {
            after.ledger = self.ledger.filter(|l| !l.running);
        }
        self.same(after, allow_edit_launch)
    }

    /// Settled by this engine. For hook decisions only, not a wire field.
    pub(crate) fn loaded(&self) -> &squeal_policy::LoadedPolicy {
        &self.policy
    }
    pub fn policy(&self) -> &squeal_json::Object {
        &self.policy.policy
    }
}

impl std::fmt::Debug for Evidence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Evidence")
            .field("revision", &self.revision)
            .field("growth", &self.growth)
            .field("fresh", &self.fresh)
            .field("files", &self.files.len())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct File {
    pub project: String,
    pub path: String,
    /// Inventory key, including historical or unmade keys. See `keyed`.
    pub key: String,
    pub keyed: bool,
    /// Its result was at this key until another worktree's run extended its
    /// inputs (032-525).
    pub grown: bool,
    /// It ran again and that run has ended: the engine has another result than
    /// the store (032-1057).
    pub ended: bool,
    pub current: bool,
    pub phase: Option<Phase>,
    pub tier: Option<Kind>,
    pub owner: Option<String>,
    pub required: bool,
    pub closure: Closure,
    pub known: Option<Run>,
}

impl File {
    pub fn verified_key(&self) -> Option<&str> {
        self.keyed.then_some(&self.key)
    }

    /// Asked for once more, by force or as a retry, while its result is at its
    /// key. The store keeps that result as current up to the new one, and the
    /// engine calls no open file current (032-1057).
    pub fn runs_again(&self) -> bool {
        let known = self.known.as_ref().and_then(|run| run.key.as_deref());
        matches!(self.phase, Some(Phase::Queued | Phase::Running(_)))
            && known.is_some()
            && known == self.verified_key()
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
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
    pub fingerprint: Option<squeal_json::JsString>,
}

impl Handle {
    /// Only after successful end-turn. Do not request a group or change its moment.
    pub fn nudge_pending(&self, deadline: Instant) -> io::Result<()> {
        let deadline = deadline.min(Instant::now() + Duration::from_millis(100));
        self.send(Command::Nudge, deadline, false).map(drop)
    }
    /// The same after a session went, without an answer to wait for.
    pub(crate) fn look_again(&self) {
        let _ = self.ask(
            Command::Nudge,
            Instant::now() + Duration::from_secs(2),
            false,
        );
    }

    /// Force a full reconciliation, including a final check for shared growth.
    pub fn evidence(&self, deadline: Instant) -> io::Result<Evidence> {
        let mut proof = self.read_evidence(Command::Evidence, deadline)?;
        // Unlike a Fresh comparison, full reconciliation may republish
        // the idle ledger. Keep its original unpinned equality contract.
        proof.ledger = proof.ledger.filter(|l| l.running);
        Ok(proof)
    }
    /// Choose at dispatch, not from an earlier inspection that can race a launch.
    pub(crate) fn fresh(&self, deadline: Instant) -> io::Result<Evidence> {
        let (compare, report) = (true, true);
        self.read_evidence(Command::Fresh { compare, report }, deadline)
    }
    /// The same publication under the same fences, not yet compared with the
    /// disk. Only for a caller whose guard ends with `confirm`.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn uncompared(&self, report: bool, deadline: Instant) -> io::Result<Evidence> {
        let compare = false;
        self.read_evidence(Command::Fresh { compare, report }, deadline)
    }
    #[cfg(test)]
    pub(crate) fn published(&self, deadline: Instant) -> io::Result<Evidence> {
        self.publication(true, deadline)
    }
    /// Reject on the last observation to avoid queueing behind bootstrap or
    /// discovery. Only the owner can prove a publication, never this hint.
    /// Without `compare` its caller's guard must end with `confirm`.
    pub(crate) fn publication(&self, compare: bool, deadline: Instant) -> io::Result<Evidence> {
        let last = self.last()?;
        // The live listing excludes a failed runner's stored files. Only
        // the recorded registration can account for them and say why.
        // Closed hosts are no reason: the owner refuses what it cannot compare.
        if !last.ready || last.failed_runners > 0 {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let pin_idle = true;
        self.read_evidence(Command::Confirm { pin_idle, compare }, deadline)
    }
    /// Inspect pending work during discovery or a long flight. Never a current claim.
    pub fn hook_status(&self, deadline: Instant) -> io::Result<Evidence> {
        self.read_evidence(Command::Inspect, deadline)
    }
    /// Are the results of these files current? The answer has those that the
    /// engine lists, after its comparison with the disk, and says nothing of
    /// any other file (032-715).
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn named(&self, files: Vec<TestFileRef>, deadline: Instant) -> io::Result<Evidence> {
        self.read_evidence(Command::Named(files), deadline)
    }
    fn read_evidence(&self, command: Command, deadline: Instant) -> io::Result<Evidence> {
        let Response::Evidence(result) = self.send(command, deadline, false)? else {
            unreachable!()
        };
        result
    }
    /// Compare only with a prior fresh cut. Drain one step, check disk
    /// even before watch delivery, and force the shared check. An unchanged
    /// inventory is not republished. A changed or busy owner can refuse.
    pub fn confirm(&self, before: &Evidence, deadline: Instant) -> io::Result<bool> {
        self.compare(before, deadline, false)
    }

    pub(crate) fn compare(
        &self,
        before: &Evidence,
        deadline: Instant,
        allow_edit_launch: bool,
    ) -> io::Result<bool> {
        let pin_idle = before.ledger.as_ref().is_some_and(|l| !l.running);
        let after = self.look(before, pin_idle, deadline)?;
        Ok(after.is_some_and(|after| before.same(after, allow_edit_launch)))
    }
    /// The same comparison with the disk, for a caller that judges what moved.
    pub(crate) fn look(
        &self,
        before: &Evidence,
        pin_idle: bool,
        deadline: Instant,
    ) -> io::Result<Option<Evidence>> {
        if !before.fresh || before.registration != self.incarnation() {
            return Ok(None);
        }
        let compare = true;
        self.read_evidence(Command::Confirm { pin_idle, compare }, deadline)
            .map(Some)
    }
    /// Has the engine still the publication that `compare` has just proved? It
    /// is not compared with the disk again (032-1066).
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn stands(&self, proved: &Evidence, deadline: Instant) -> io::Result<bool> {
        let pin_idle = proved.ledger.as_ref().is_some_and(|l| !l.running);
        let compare = false;
        let now = self.read_evidence(Command::Confirm { pin_idle, compare }, deadline)?;
        Ok(proved.same(now, false))
    }
    /// Use the original handle and deadline. Also recheck the outer service/consumer pins.
    pub fn recheck(&self, before: &Evidence, deadline: Instant) -> io::Result<bool> {
        Ok(before.fresh
            && before.registration == self.incarnation()
            && self.evidence(deadline)? == *before)
    }
}

impl From<&Known> for Run {
    fn from(k: &Known) -> Self {
        Self {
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
                    fingerprint: s.fingerprint.clone(),
                })
                .collect(),
        }
    }
}

pub(super) fn capture(view: &StatusView<'_>, refresh: bool) -> io::Result<Evidence> {
    select(view, refresh, |_| true)
}

/// Of these files alone.
pub(super) fn capture_named(view: &StatusView<'_>, files: &[TestFileRef]) -> io::Result<Evidence> {
    select(view, true, |row| {
        let mut files = files.iter();
        files.any(|f| f.project == row.file.project && f.path == row.file.path)
    })
}

fn select(
    view: &StatusView<'_>,
    refresh: bool,
    keep: impl Fn(&FileDetailView<'_>) -> bool,
) -> io::Result<Evidence> {
    let c = view.control();
    let mut budget = budget::Budget::new(c.files, c.hosts, view.incarnation())?;
    let omitted = view.omitted();
    let refining = view.refining();
    let fresh = refresh && c.ready && !c.quiet && !refining && omitted.is_some();
    // No owned strings until the entire selection fits. No diagnostic copies.
    let mut rows = Vec::with_capacity(c.files);
    for row in view.file_details().filter(keep) {
        budget.admit(&row)?;
        rows.push(row);
    }
    // Match test_file_keys ORDER BY project, path. FileId order belongs to status only.
    rows.sort_unstable_by_key(|r| (r.file.project, r.file.path));
    let looks_again = rows.iter().any(|r| r.file.looks_again);
    let open = rows.iter().enumerate().filter(|(_, r)| r.file.unconfirmed);
    let open = open.map(|(i, _)| i).collect();
    let files = rows
        .into_iter()
        .map(|row| {
            let f = row.file;
            let mut file = File {
                project: f.project.into(),
                path: f.path.into(),
                key: f.key.into(),
                keyed: fresh && row.keyed,
                grown: row.grown,
                ended: false,
                current: fresh && f.current,
                phase: f.phase,
                tier: row.tier,
                owner: row.owner.and_then(|g| g.name.as_str()).map(str::to_owned),
                required: row.owner.is_some_and(|g| g.stop_requires),
                closure: Closure {
                    dependencies: row.dependencies.into(),
                    runtime: row.runtime.into(),
                    view: row.view.map(str::to_owned),
                    unmade: row.unmade,
                },
                known: f.known.map(Run::from),
            };
            file.ended = row.ended && file.runs_again();
            file
        })
        .collect();
    Ok(Evidence {
        withdrawals: view.withdrawals(),
        ready: c.ready,
        quiet: c.quiet,
        refining,
        unconfirmed: c.unconfirmed,
        open,
        fresh,
        omitted,
        filters_from: view.filters_from(),
        hold_until: c.hold_until,
        conflict: c.conflict,
        looks_again,
        no_edit: c.no_edit,
        reached: view.reached(),
        files,
        ..Evidence::new(
            view.worktree(),
            view.incarnation(),
            view.policy(),
            c.revision,
        )
    })
}

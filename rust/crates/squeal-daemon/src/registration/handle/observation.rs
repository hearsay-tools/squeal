use squeal_engine::assembly::{Control, Standing};
use squeal_scheduler::Ask;

/// Last observed control data. Readiness is not a verdict or a freshness claim.
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub edit_seq: i64,
    pub withdrawals: u64,
    pub at_ms: u64,
    pub revision: i64,
    pub ready: bool,
    pub awaiting_install: bool,
    /// Not ready, but a hook read can still compare its last publication.
    pub stands: bool,
    /// Neither, but a hook can ask about files that a first part has.
    pub first: bool,
    pub quiet: bool,
    /// At rest, and another worktree has stored a result that is not here.
    pub missed: bool,
    /// The number of this comparison at rest, for its caller (032-1264).
    pub rest: Option<i64>,
    pub running: bool,
    pub executing: bool,
    pub pending: bool,
    pub conflict: bool,
    pub hold_until: Option<u64>,
    pub files: usize,
    pub hosts: usize,
    pub events: u64,
    pub problem: bool,
    pub last_loss: bool,
    pub idle_due: bool,
    pub failed_runners: usize,
    pub look_failed: bool,
    /// The engine is in one step for a second and longer: git hangs, say.
    pub stuck: bool,
    pub retrying: bool,
    /// The first take of CI's results since the start is still open.
    pub taking: bool,
    /// Test files with a walk that this worktree has not made yet (032-1425).
    pub unconfirmed: usize,
    pub walks_taken: u64,
    pub unsatisfiable: Option<Ask>,
    pub analysis: [crate::registration::AnalysisProgress; 2],
    pub coverage: crate::registration::CoverageStats,
    pub notifications: u64,
    /// Last committed (transition id, revision), under this handle's incarnation only.
    pub latest: Option<(i64, i64)>,
}

/// Two equal ones: nothing in between could be news for a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moves(i64, u64, bool, u64);

impl Observation {
    /// `changed`: how many commits for this worktree have changed a row.
    pub fn moves(&self, changed: u64) -> Moves {
        Moves(self.revision, self.events, self.ready, changed)
    }
}

#[derive(Default)]
pub(in crate::registration) struct Counters {
    pub unsatisfiable: Option<Ask>,
    pub analysis: [crate::registration::AnalysisProgress; 2],
    pub coverage: crate::registration::CoverageStats,
    pub notifications: u64,
    pub latest: Option<(i64, i64)>,
    pub taking: bool,
}
impl Counters {
    pub fn observe(&self, c: Control<'_>, at_ms: u64) -> Observation {
        Observation {
            edit_seq: c.edit_seq,
            withdrawals: c.withdrawals,
            at_ms,
            revision: c.revision,
            ready: c.ready,
            awaiting_install: c.awaiting_install,
            stands: c.standing != Standing::No,
            first: c.first != Standing::No && !c.quiet,
            quiet: c.quiet,
            missed: c.missed,
            rest: None,
            running: c.running,
            executing: c.executing,
            pending: c.pending,
            conflict: c.conflict,
            hold_until: c.hold_until,
            files: c.files,
            hosts: c.hosts,
            events: c.events,
            problem: c.problem.is_some(),
            last_loss: c.last_loss.is_some(),
            idle_due: c.idle_due,
            failed_runners: c.failed_runners,
            look_failed: c.look_failed,
            stuck: false,
            retrying: c.retrying,
            taking: self.taking,
            unconfirmed: c.unconfirmed,
            walks_taken: c.walks_taken,
            unsatisfiable: self.unsatisfiable,
            analysis: self.analysis,
            coverage: self.coverage,
            notifications: self.notifications,
            latest: self.latest,
        }
    }
}

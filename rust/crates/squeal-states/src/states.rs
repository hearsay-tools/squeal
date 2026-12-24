//! A worktree's known states counted by SQL (`readWorktreeStates`, `src/core/store/status-reads.ts`;
//! `WorktreeStates`, `src/core/state/file-class.ts`), without a state per check.

use std::collections::HashMap;

use squeal_store::{Snapshot, StoreError};

use crate::model::{KeyRow, Kind, KnownState, Origin, Outcome, Phase, TestFileRef, Validity};
use crate::reads::{CHECK_COLUMNS, known_state, query};

/// Some of a test file's states counted (`StatesTally`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    pub count: i64,
    pub validity: [i64; 4],
    pub outcome: [i64; 4],
    /// Whether a state's pending phase is `running`.
    pub running: bool,
}

impl Tally {
    pub fn has(&self, validity: Validity) -> bool {
        self.validity[validity.index()] > 0
    }
}

/// Pending states by stored phase: queued, running, none (`PhaseCounts`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PhaseCounts {
    pub queued: i64,
    pub running: i64,
    pub none: i64,
}

impl PhaseCounts {
    pub fn total(&self) -> i64 {
        self.queued + self.running + self.none
    }
}

/// A test file's states (`FileStates`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStates {
    pub test_file: TestFileRef,
    /// Every state of the file, a global setup's at its path too.
    pub all: Tally,
    /// Its test and file checks' states.
    pub checks: Tally,
    pub current_at: Option<i64>,
    pub current_up_to: Option<i64>,
    /// Pending states by check kind (`Kind::index`).
    pub pending: [PhaseCounts; 3],
    /// Its stale and unknown states: the group each is in, and how many.
    waiting: Vec<(usize, i64)>,
}

/// States counted alike (`StatesGroup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatesGroup {
    pub kind: Kind,
    pub validity: Validity,
    pub outcome: Outcome,
    /// `None` when not current, or of no known origin.
    pub origin: Option<Origin>,
    pub count: i64,
}

/// A worktree's known states without a state per check (`WorktreeStates`).
#[derive(Debug, Clone, Default)]
pub struct WorktreeStates {
    pub groups: Vec<StatesGroup>,
    /// Each test file with a state, by `testFileId`, in first-read order.
    pub files: Vec<(String, FileStates)>,
    index: HashMap<String, usize>,
    /// The failing, the unknown and every global setup's states, in `knownStates.list` order.
    pub notable: Vec<KnownState>,
}

impl WorktreeStates {
    /// The file's states by `testFileId`.
    pub fn file(&self, id: &str) -> Option<&FileStates> {
        self.index.get(id).map(|&at| &self.files[at].1)
    }

    /// The stale and unknown states of `files`, by `testFileId`, as pending: as the store keeps
    /// those of a queued file.
    pub(crate) fn queue(&mut self, files: &HashMap<String, Phase>) {
        for (id, phase) in files {
            self.queue_file(id, *phase);
        }
        if files.is_empty() {
            return;
        }
        for state in &mut self.notable {
            if matches!(state.validity, Validity::Stale | Validity::Unknown)
                && let Some(phase) = files.get(&state.check.test_file().id())
            {
                state.validity = Validity::Pending;
                state.pending_phase = Some(*phase);
            }
        }
    }

    fn queue_file(&mut self, id: &str, phase: Phase) {
        let Some(&at) = self.index.get(id) else {
            return;
        };
        let file = &mut self.files[at].1;
        for (from, n) in std::mem::take(&mut file.waiting) {
            let StatesGroup {
                kind,
                validity,
                outcome,
                ..
            } = self.groups[from];
            self.groups[from].count -= n;
            let same = |g: &StatesGroup| {
                g.kind == kind && g.outcome == outcome && g.validity == Validity::Pending
            };
            match self.groups.iter_mut().find(|g| same(g)) {
                Some(group) => group.count += n,
                None => self.groups.push(StatesGroup {
                    kind,
                    validity: Validity::Pending,
                    outcome,
                    origin: None,
                    count: n,
                }),
            }
            let own = (kind != Kind::Setup).then_some(&mut file.checks);
            for tally in [Some(&mut file.all), own].into_iter().flatten() {
                tally.validity[validity.index()] -= n;
                tally.validity[Validity::Pending.index()] += n;
                tally.running |= phase == Phase::Running;
            }
            let counts = &mut file.pending[kind.index()];
            match phase {
                Phase::Queued => counts.queued += n,
                Phase::Running => counts.running += n,
            }
        }
    }
}

/// `pending` by phase as status counts a check's (`phasesOf`): running while an open run holds its
/// file, else its stored phase, else its file's (`file_phase`), else queued.
pub fn phases_of(pending: PhaseCounts, held: bool, file_phase: Option<Phase>) -> (i64, i64) {
    if held {
        return (0, pending.total());
    }
    let none = file_phase.unwrap_or(Phase::Queued);
    let queued = pending.queued
        + if none == Phase::Queued {
            pending.none
        } else {
            0
        };
    let running = pending.running
        + if none == Phase::Running {
            pending.none
        } else {
            0
        };
    (queued, running)
}

/// `classOf`: a key row's class from its checks' states counted.
pub fn class_of(row: Option<&KeyRow>, own: Option<&Tally>) -> Validity {
    let none = Tally::default();
    let own = own.unwrap_or(&none);
    let queued = row.is_some_and(|r| r.key.is_some() && r.pending.is_some());
    let unkeyed = row.is_none_or(|r| r.key.is_none());
    if queued || own.has(Validity::Pending) {
        Validity::Pending
    } else if unkeyed || own.count == 0 || own.has(Validity::Unknown) {
        Validity::Unknown
    } else if own.has(Validity::Stale) {
        Validity::Stale
    } else {
        Validity::Current
    }
}

const FROM: &str =
    "FROM known_states s JOIN checks c ON c.id = s.check_id WHERE s.worktree_id = ?1";

/// A states group's identity: kind, validity, outcome and a current state's origin columns.
type GroupKey = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// `readWorktreeStates`: `stateCounts` and `notableStates`, in the caller's read transaction.
pub fn read_worktree_states(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<WorktreeStates, StoreError> {
    let mut states = WorktreeStates::default();
    let mut group_at: HashMap<GroupKey, usize> = HashMap::new();
    let sql = format!(
        "SELECT c.project AS project, c.test_path AS test_path, c.kind AS kind,
           s.validity AS validity, s.outcome AS outcome, s.pending_phase AS pending_phase,
           s.origin_kind AS origin_kind, s.origin_worktree AS origin_worktree,
           s.origin_commit AS origin_commit,
           COUNT(*) AS n, MIN(s.observed_at) AS observed_from, MAX(s.observed_at) AS observed_to
         {FROM} GROUP BY 1, 2, 3, 4, 5, 6, 7, 8, 9"
    );
    query(s, &sql, [worktree_id], |c| {
        let validity_text = c.text("validity")?;
        let current = validity_text == "current";
        let origin_cols = if current {
            (
                c.text_or_null("origin_kind")?,
                c.text_or_null("origin_worktree")?,
                c.text_or_null("origin_commit")?,
            )
        } else {
            (None, None, None)
        };
        let id = (
            c.text("kind")?,
            validity_text,
            c.text("outcome")?,
            origin_cols.0,
            origin_cols.1,
            origin_cols.2,
        );
        let at = match group_at.get(&id) {
            Some(&at) => at,
            None => {
                let group = StatesGroup {
                    kind: c.one_of("kind", Kind::of)?,
                    validity: c.one_of("validity", Validity::of)?,
                    outcome: c.one_of("outcome", Outcome::of)?,
                    origin: if current { c.origin()? } else { None },
                    count: 0,
                };
                states.groups.push(group);
                group_at.insert(id, states.groups.len() - 1);
                states.groups.len() - 1
            }
        };
        let n = c.int("n")?;
        states.groups[at].count += n;
        let group = states.groups[at].clone();
        add_to_file(&mut states, c, (at, &group), n)
    })?;
    states.notable = query(
        s,
        &format!(
            "SELECT s.*, {CHECK_COLUMNS} FROM known_states s JOIN checks c ON c.id = s.check_id
             WHERE s.worktree_id = ?1
               AND (s.outcome = 'fail' OR s.validity = 'unknown' OR c.kind = 'setup')
             ORDER BY c.project, c.test_path, c.kind, c.full_name"
        ),
        [worktree_id],
        known_state,
    )?;
    Ok(states)
}

fn add_to_file(
    states: &mut WorktreeStates,
    c: &crate::reads::Cols<'_, '_, '_>,
    (group_at, group): (usize, &StatesGroup),
    n: i64,
) -> Result<(), StoreError> {
    let test_file = TestFileRef::new(c.text("project")?, c.text("test_path")?);
    let id = test_file.id();
    let at = match states.index.get(&id) {
        Some(&at) => at,
        None => {
            states.files.push((
                id.clone(),
                FileStates {
                    test_file,
                    all: Tally::default(),
                    checks: Tally::default(),
                    current_at: None,
                    current_up_to: None,
                    pending: [PhaseCounts::default(); 3],
                    waiting: Vec::new(),
                },
            ));
            states.index.insert(id, states.files.len() - 1);
            states.files.len() - 1
        }
    };
    let phase = c.one_of_or_null("pending_phase", Phase::of)?;
    let from = c.int_or_null("observed_from")?;
    let to = c.int_or_null("observed_to")?;
    let file = &mut states.files[at].1;
    if group.validity == Validity::Pending {
        let counts = &mut file.pending[group.kind.index()];
        match phase {
            Some(Phase::Queued) => counts.queued += n,
            Some(Phase::Running) => counts.running += n,
            None => counts.none += n,
        }
    }
    if matches!(group.validity, Validity::Stale | Validity::Unknown) {
        file.waiting.push((group_at, n));
    }
    let running = phase == Some(Phase::Running);
    let add = |own: &mut Tally| {
        own.count += n;
        own.validity[group.validity.index()] += n;
        own.outcome[group.outcome.index()] += n;
        own.running |= running;
    };
    add(&mut file.all);
    if group.kind != Kind::Setup {
        add(&mut file.checks);
    }
    if group.validity != Validity::Current {
        return Ok(());
    }
    let (Some(from), Some(to)) = (from, to) else {
        return Ok(());
    };
    file.current_at = Some(file.current_at.map_or(from, |at| at.min(from)));
    file.current_up_to = Some(file.current_up_to.map_or(to, |up| up.max(to)));
    Ok(())
}

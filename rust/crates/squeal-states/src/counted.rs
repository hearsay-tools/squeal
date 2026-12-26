//! `WorktreeStates` from a count per test file. A caller that knows which files a write touched
//! reads those again and keeps the others.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use squeal_store::{Snapshot, StoreError};

use crate::model::{Kind, KnownState, Origin, Outcome, Phase, TestFileRef, Validity};
use crate::reads::{CHECK_COLUMNS, Cols, known_state, query};
use crate::states::{FileStates, PhaseCounts, StatesGroup, Tally, WorktreeStates};

/// The states of a worktree counted, by project and path, in the store's order.
#[derive(Clone, Default)]
pub struct Counts(BTreeMap<(String, String), Arc<File>>);

#[derive(Default)]
struct File {
    rows: Vec<Row>,
    /// Its part of `WorktreeStates::notable`.
    notable: Vec<KnownState>,
}

/// States of one file that are alike.
struct Row {
    kind: Kind,
    validity: Validity,
    outcome: Outcome,
    phase: Option<Phase>,
    /// Of current states only: the stored columns, and what they say.
    stored: [Option<String>; 3],
    origin: Option<Origin>,
    n: i64,
    observed: Option<(i64, i64)>,
}

const FROM: &str =
    "FROM known_states s JOIN checks c ON c.id = s.check_id WHERE s.worktree_id = ?1";
const FILE: &str = "FROM checks c CROSS JOIN known_states s ON s.check_id = c.id
     AND s.worktree_id = ?1 WHERE c.project = ?2 AND c.test_path = ?3";

impl Counts {
    pub fn read(s: &Snapshot<'_>, worktree_id: &str) -> Result<Self, StoreError> {
        let mut files = BTreeMap::new();
        read(s, FROM, [worktree_id], &mut files)?;
        Ok(Self::of(files))
    }

    /// The files as the store has them now. One without a state is left out.
    pub fn reread<'a>(
        &mut self,
        s: &Snapshot<'_>,
        worktree_id: &str,
        files: impl IntoIterator<Item = &'a TestFileRef>,
    ) -> Result<(), StoreError> {
        for file in files {
            let (project, path) = (file.project.to_string(), file.path.to_string());
            let mut read_now = BTreeMap::new();
            read(s, FILE, [worktree_id, &project, &path], &mut read_now)?;
            self.0.remove(&(project, path));
            self.0.extend(Self::of(read_now).0);
        }
        Ok(())
    }

    fn of(files: BTreeMap<(String, String), File>) -> Self {
        Self(files.into_iter().map(|(k, f)| (k, f.into())).collect())
    }

    pub fn files(&self) -> usize {
        self.0.len()
    }

    /// All rows kept, as a measure of the memory.
    pub fn rows(&self) -> usize {
        let one = |f: &Arc<File>| f.rows.len() + f.notable.len();
        self.0.values().map(one).sum()
    }

    pub fn states(&self) -> WorktreeStates {
        let mut states = WorktreeStates::default();
        let mut groups = HashMap::new();
        for ((project, path), file) in &self.0 {
            let test_file = TestFileRef::new(project.as_str(), path.as_str());
            let mut own = FileStates {
                test_file,
                all: Tally::default(),
                checks: Tally::default(),
                current_at: None,
                current_up_to: None,
                pending: [PhaseCounts::default(); 3],
                waiting: Vec::new(),
            };
            for row in &file.rows {
                let id = (
                    row.kind.index(),
                    row.validity.index(),
                    row.outcome.index(),
                    &row.stored,
                );
                let at = *groups.entry(id).or_insert_with(|| {
                    states.groups.push(StatesGroup {
                        kind: row.kind,
                        validity: row.validity,
                        outcome: row.outcome,
                        origin: row.origin.clone(),
                        count: 0,
                    });
                    states.groups.len() - 1
                });
                states.groups[at].count += row.n;
                add(&mut own, at, row);
            }
            let id = own.test_file.id();
            states.index.insert(id.clone(), states.files.len());
            states.files.push((id, own));
            states.notable.extend_from_slice(&file.notable);
        }
        states
    }
}

fn read(
    s: &Snapshot<'_>,
    from: &str,
    params: impl rusqlite::Params + Copy,
    files: &mut BTreeMap<(String, String), File>,
) -> Result<(), StoreError> {
    let sql = format!(
        "SELECT c.project AS project, c.test_path AS test_path, c.kind AS kind,
           s.validity AS validity, s.outcome AS outcome, s.pending_phase AS pending_phase,
           s.origin_kind AS origin_kind, s.origin_worktree AS origin_worktree,
           s.origin_commit AS origin_commit,
           COUNT(*) AS n, MIN(s.observed_at) AS observed_from, MAX(s.observed_at) AS observed_to
         {from} GROUP BY 1, 2, 3, 4, 5, 6, 7, 8, 9"
    );
    query(s, &sql, params, |c| {
        let file = (c.text("project")?, c.text("test_path")?);
        files.entry(file).or_default().rows.push(row(c)?);
        Ok(())
    })?;
    let sql = format!(
        "SELECT s.*, {CHECK_COLUMNS} {from}
           AND (s.outcome = 'fail' OR s.validity = 'unknown' OR c.kind = 'setup')
         ORDER BY c.project, c.test_path, c.kind, c.full_name"
    );
    query(s, &sql, params, |c| {
        let state = known_state(c)?;
        let file = (state.check.project.clone(), state.check.test_path.clone());
        files.entry(file).or_default().notable.push(state);
        Ok(())
    })?;
    Ok(())
}

fn row(c: &Cols<'_, '_, '_>) -> Result<Row, StoreError> {
    let validity = c.one_of("validity", Validity::of)?;
    let current = validity == Validity::Current;
    let stored = |column| {
        if current {
            c.text_or_null(column)
        } else {
            Ok(None)
        }
    };
    let observed = c
        .int_or_null("observed_from")?
        .zip(c.int_or_null("observed_to")?);
    Ok(Row {
        kind: c.one_of("kind", Kind::of)?,
        validity,
        outcome: c.one_of("outcome", Outcome::of)?,
        phase: c.one_of_or_null("pending_phase", Phase::of)?,
        stored: [
            stored("origin_kind")?,
            stored("origin_worktree")?,
            stored("origin_commit")?,
        ],
        origin: if current { c.origin()? } else { None },
        n: c.int("n")?,
        observed,
    })
}

fn add(file: &mut FileStates, group: usize, row: &Row) {
    let n = row.n;
    if row.validity == Validity::Pending {
        let counts = &mut file.pending[row.kind.index()];
        match row.phase {
            Some(Phase::Queued) => counts.queued += n,
            Some(Phase::Running) => counts.running += n,
            None => counts.none += n,
        }
    }
    if matches!(row.validity, Validity::Stale | Validity::Unknown) {
        file.waiting.push((group, n));
    }
    let own = (row.kind != Kind::Setup).then_some(&mut file.checks);
    for tally in [Some(&mut file.all), own].into_iter().flatten() {
        tally.count += n;
        tally.validity[row.validity.index()] += n;
        tally.outcome[row.outcome.index()] += n;
        tally.running |= row.phase == Some(Phase::Running);
    }
    if let (Validity::Current, Some((from, to))) = (row.validity, row.observed) {
        file.current_at = Some(file.current_at.map_or(from, |at| at.min(from)));
        file.current_up_to = Some(file.current_up_to.map_or(to, |up| up.max(to)));
    }
}

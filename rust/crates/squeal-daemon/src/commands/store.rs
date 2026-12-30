//! Independent D5 evidence in a single caller-owned main transaction. Never read shared
//! results by key: another worktree may have replaced them since this run.
use super::Selection;
use crate::registration::evidence::Evidence;
use crate::{
    consumers::{Pin, Slot},
    inventory, results,
};
use rusqlite::{Error, OptionalExtension, Result, Transaction, params, types::ValueRef};
use squeal_engine::outcomes::{Check, Known, Outcome};
use squeal_hooks::before::{self, Inherited, Observed, State};
use squeal_json::JsString;
use squeal_keys::files::worktree_id;
use squeal_store::repos::TestFileRef;
use squeal_text::{check::CheckId, detail::checks::Validity, work::focused_views::SourceLocation};
use std::{collections::HashMap, time::Instant};

#[derive(PartialEq)]
struct Origin {
    id: JsString,
    root: Option<JsString>,
    commit: Option<JsString>,
}
#[derive(PartialEq)]
pub(super) struct Stored {
    check: CheckId,
    outcome: before::Outcome,
    summary: Option<JsString>,
    location: Option<SourceLocation>,
    inherited: Option<Origin>,
}
impl Stored {
    pub fn state(&self) -> State<'_> {
        State {
            result: Observed {
                check: &self.check,
                outcome: self.outcome,
            },
            validity: Validity::Current,
            summary: self.summary.as_ref(),
            location: self.location.as_ref(),
            inherited: self.inherited.as_ref().map(|o| Inherited {
                worktree_id: &o.id,
                root: o.root.as_ref(),
                commit: o.commit.as_ref(),
            }),
        }
    }
}

/// The SQL side of 103's immediate CAS. Generation and absence are also checked by settlement.
pub struct Guard {
    pin: Pin,
    root: String,
    revision: i64,
    growth: Option<u64>,
    files: HashMap<TestFileRef, Option<String>>,
    selected: Vec<TestFileRef>,
    snapshot: Snapshot,
    end: Instant,
}
#[derive(Default, PartialEq)]
struct Snapshot {
    stamp: Option<String>,
    runs: Vec<String>,
    states: Vec<Vec<Stored>>,
}

impl Guard {
    pub(super) fn capture(
        tx: &Transaction<'_>,
        pin: &Pin,
        selection: &Selection<'_>,
        view: &Evidence,
    ) -> Result<Option<Self>> {
        let root = &selection.source.facts.root;
        if worktree_id(root) != pin.key().identity().worktree_id {
            return Ok(None);
        }
        let file = |i: usize| {
            TestFileRef::new(
                selection.files[i].project.as_str().unwrap(),
                selection.files[i].path.as_str().unwrap(),
            )
        };
        let mut guard = Self {
            pin: pin.clone(),
            root: root.clone(),
            revision: view.revision,
            growth: view.growth,
            files: view
                .files
                .iter()
                .enumerate()
                .map(|(i, r)| (file(i), r.verified_key().map(str::to_owned)))
                .collect(),
            selected: selection.selected.iter().map(|&i| file(i)).collect(),
            snapshot: Snapshot::default(),
            end: selection.end,
        };
        let Some(snapshot) = guard.read(tx)? else {
            return Ok(None);
        };
        for (&i, id) in selection.selected.iter().zip(&snapshot.runs) {
            if view.files[i].known.as_ref().map(|k| &k.run.run_id) != Some(id) {
                return Ok(None);
            }
        }
        guard.snapshot = snapshot;
        Ok(Some(guard))
    }
    pub(super) fn states(&self) -> &[Vec<Stored>] {
        &self.snapshot.states
    }
    pub(super) fn key(&self, n: usize) -> Option<&str> {
        self.files[&self.selected[n]].as_deref()
    }

    /// In the submitted main transaction, before any patch. `false` or SQL error refuses spend.
    pub fn check(&self, tx: &Transaction<'_>) -> Result<bool> {
        Ok(self.read(tx)?.as_ref() == Some(&self.snapshot) && Instant::now() < self.end)
    }

    fn read(&self, tx: &Transaction<'_>) -> Result<Option<Snapshot>> {
        let wt = &self.pin.key().identity().worktree_id;
        if Instant::now() >= self.end
            || !self.pin.current(tx)?
            || self
                .pin
                .read(tx, Slot::TestCommandDenied)?
                .stored()
                .is_some()
            || Some(inventory::stamp(tx)?) != self.growth
        {
            return Ok(None);
        }
        let current: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM worktrees WHERE id=?1 AND root=?2)
          AND COALESCE((SELECT max(number) FROM revisions WHERE worktree_id=?1),0)=?3",
            params![wt, self.root, self.revision],
            |r| r.get(0),
        )?;
        if !current || !self.membership(tx, wt)? {
            return Ok(None);
        }
        let stamp = tx
            .query_row(
                "SELECT value FROM meta WHERE key=?",
                [format!("dev.ledger.{wt}.stamp")],
                |r| r.get(0),
            )
            .optional()?;
        let Some(history) = results::load_selected(tx, wt, &self.selected)? else {
            return Ok(None);
        };
        let mut snapshot = Snapshot {
            stamp,
            ..Snapshot::default()
        };
        let mut states = tx.prepare(
            "SELECT c.kind,c.full_name,s.validity,s.pending_phase,
                    s.origin_kind,s.origin_worktree,s.origin_commit,w.root
             FROM checks c CROSS JOIN known_states s ON s.worktree_id=?1 AND s.check_id=c.id
             LEFT JOIN worktrees w ON w.id=s.origin_worktree WHERE c.project=?2 AND c.test_path=?3
             ORDER BY c.kind,c.full_name",
        )?;
        let mut budget = 1024 * 1024usize;
        for (i, k) in history.into_iter().enumerate() {
            let file = &self.selected[i];
            if k.key.is_none() || k.key.as_deref() != self.key(i) {
                return Ok(None);
            }
            snapshot.runs.push(k.run.run_id.clone());
            let mut rows = states.query(params![wt, file.project, file.path])?;
            let Some(known) = ordered(&mut rows, file, k, &mut budget)? else {
                return Ok(None);
            };
            snapshot.states.push(known);
        }
        Ok(Some(snapshot))
    }

    fn membership(&self, tx: &Transaction<'_>, wt: &str) -> Result<bool> {
        let mut stmt =
            tx.prepare("SELECT project,path,key,pending FROM test_file_keys WHERE worktree_id=?")?;
        let mut rows = stmt.query([wt])?;
        let mut count = 0;
        let mut budget = 1024 * 1024usize;
        let selected = self
            .selected
            .iter()
            .collect::<std::collections::HashSet<_>>();
        while let Some(row) = rows.next()? {
            if count >= self.files.len() {
                return Ok(false);
            }
            let (p, s) = (row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?);
            let key = row.get_ref(2)?.as_str_or_null()?;
            budget = budget
                .checked_sub(p.len() + s.len() + key.map_or(0, str::len))
                .ok_or(Error::InvalidQuery)?;
            let file = TestFileRef::new(p, s);
            if self.files.get(&file).map(|k| k.as_deref()) != Some(key)
                || (selected.contains(&file) && row.get_ref(3)? != ValueRef::Null)
            {
                return Ok(false);
            }
            count += 1;
        }
        Ok(count == self.files.len())
    }
}

// Verify the SQL validity and read order separately: neither is report order. The witness
// restores JS code units; the writer indexes those names by their UTF-8 TEXT spelling.
fn ordered(
    rows: &mut rusqlite::Rows<'_>,
    file: &TestFileRef,
    known: Known,
    budget: &mut usize,
) -> Result<Option<Vec<Stored>>> {
    let mut by_name: HashMap<_, _> = known
        .states
        .into_iter()
        .map(|s| {
            let name = match &s.check {
                Check::File | Check::Setup => None,
                Check::Test(name) => Some(name.to_string_lossy().into_owned()),
            };
            (name, s)
        })
        .collect();
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        if r.get_ref(2)?.as_str()? != "current" || r.get_ref(3)? != ValueRef::Null {
            return Ok(None);
        }
        let name = match r.get_ref(0)?.as_str()? {
            "file" => None,
            "test" => Some(r.get::<_, String>(1)?),
            _ => return Ok(None),
        };
        let Some(s) = by_name.remove(&name) else {
            return Ok(None);
        };
        let size = file.project.len()
            + file.path.len()
            + r.get_ref(7)?.as_str_or_null()?.map_or(0, str::len);
        *budget = budget.checked_sub(size).ok_or(Error::InvalidQuery)?;
        let project = file.project.as_str().into();
        let test_path = file.path.as_str().into();
        let check = match s.check {
            Check::Setup => return Ok(None),
            Check::File => CheckId::File { project, test_path },
            Check::Test(full_name) => CheckId::Test {
                project,
                test_path,
                full_name,
            },
        };
        let outcome = match s.outcome {
            Outcome::Pass => before::Outcome::Pass,
            Outcome::Fail => before::Outcome::Fail,
            Outcome::Skip => before::Outcome::Skip,
            Outcome::Unknown => return Ok(None),
        };
        let inherited = if r.get_ref(4)?.as_str_or_null()? == Some("inherited") {
            Some(Origin {
                id: r.get_ref(5)?.as_str()?.into(),
                root: r.get_ref(7)?.as_str_or_null()?.map(Into::into),
                commit: r.get_ref(6)?.as_str_or_null()?.map(Into::into),
            })
        } else {
            None
        };
        let location = s.location.map(|l| SourceLocation {
            path: l.path,
            line: l.line as f64,
            column: l.column as f64,
        });
        out.push(Stored {
            check,
            outcome,
            inherited,
            location,
            summary: s.summary,
        });
    }
    Ok(by_name.is_empty().then_some(out))
}

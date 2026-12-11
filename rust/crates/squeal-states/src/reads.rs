//! Store reads of the states sections, each as TypeScript's repository reads it
//! (`src/core/store/repos/`), through the snapshot's connection. A column of another storage
//! class than the codec expects is a decode error naming it, where `codec.ts` throws.

use rusqlite::types::ValueRef;
use squeal_json::Value;
use squeal_store::{Snapshot, StoreError};

use crate::model::{
    CheckId, Checkpoint, KeyRow, Kind, KnownState, Location, Origin, Outcome, Phase, RunRecord,
    TestFileRef, Validity,
};

/// `worktreeMetaKey(row, worktreeId)`: the row's prefix and the worktree id.
pub fn meta_key(prefix: &str, worktree_id: &str) -> String {
    format!("{prefix}{worktree_id}")
}

pub(crate) fn bad(s: &Snapshot<'_>, column: &str, reason: impl Into<String>) -> StoreError {
    StoreError::Decode {
        store: s.store().to_owned(),
        column: column.to_owned(),
        reason: reason.into(),
    }
}

/// A row read by column name, decoding as `codec.ts` does.
pub(crate) struct Cols<'r, 's, 'c> {
    pub row: &'r rusqlite::Row<'r>,
    pub s: &'s Snapshot<'c>,
}

impl Cols<'_, '_, '_> {
    fn get(&self, column: &str) -> Result<ValueRef<'_>, StoreError> {
        self.row.get_ref(column).map_err(|e| self.s.error(e))
    }

    /// `str`: TEXT.
    pub fn text(&self, column: &str) -> Result<String, StoreError> {
        match self.get(column)? {
            ValueRef::Text(bytes) => Ok(String::from_utf8_lossy(bytes).into_owned()),
            _ => Err(bad(self.s, column, "is not text")),
        }
    }

    /// `strOrNull`.
    pub fn text_or_null(&self, column: &str) -> Result<Option<String>, StoreError> {
        match self.get(column)? {
            ValueRef::Null => Ok(None),
            _ => self.text(column).map(Some),
        }
    }

    /// `num`: a number; a whole REAL reads as its integer.
    pub fn int(&self, column: &str) -> Result<i64, StoreError> {
        match self.get(column)? {
            ValueRef::Integer(n) => Ok(n),
            ValueRef::Real(x) if x.fract() == 0.0 => Ok(x as i64),
            _ => Err(bad(self.s, column, "is not an integer")),
        }
    }

    /// `numOrNull`.
    pub fn int_or_null(&self, column: &str) -> Result<Option<i64>, StoreError> {
        match self.get(column)? {
            ValueRef::Null => Ok(None),
            _ => self.int(column).map(Some),
        }
    }

    /// `oneOf`: TEXT that `of` knows.
    pub fn one_of<T>(&self, column: &str, of: impl Fn(&str) -> Option<T>) -> Result<T, StoreError> {
        let text = self.text(column)?;
        of(&text).ok_or_else(|| bad(self.s, column, format!("has unexpected value {text}")))
    }

    /// `oneOfOrNull`.
    pub fn one_of_or_null<T>(
        &self,
        column: &str,
        of: impl Fn(&str) -> Option<T>,
    ) -> Result<Option<T>, StoreError> {
        match self.text_or_null(column)? {
            None => Ok(None),
            Some(_) => self.one_of(column, of).map(Some),
        }
    }

    /// `json`: TEXT parsed as JSON.
    pub fn json(&self, column: &str) -> Result<Value, StoreError> {
        let text = self.text(column)?;
        squeal_json::parse(&text).map_err(|e| bad(self.s, column, e.to_string()))
    }

    /// `location`: `null` without a path.
    pub fn location(&self, prefix: &str) -> Result<Option<Location>, StoreError> {
        let Some(path) = self.text_or_null(&format!("{prefix}path"))? else {
            return Ok(None);
        };
        Ok(Some(Location {
            path,
            line: self.int(&format!("{prefix}line"))?,
            column: self.int(&format!("{prefix}column"))?,
        }))
    }

    /// `checkFrom`: the check the `CHECK_COLUMNS` select.
    pub fn check(&self) -> Result<CheckId, StoreError> {
        let project = self.text("check_project")?;
        let test_path = self.text("check_test_path")?;
        let kind = self.one_of("check_kind", Kind::of)?;
        let full_name = match kind {
            Kind::Test => Some(self.text("check_full_name")?),
            _ => None,
        };
        Ok(CheckId {
            kind,
            project,
            test_path,
            full_name,
        })
    }

    /// `toOrigin` and `originOf`: a kind a later release stores reads as no known origin, and no
    /// kind with an import's mark as its worktree as that import's.
    pub fn origin(&self) -> Result<Option<Origin>, StoreError> {
        let stored = self.text_or_null("origin_kind")?;
        match stored.as_deref() {
            Some("own") => Ok(Some(Origin::Own)),
            Some("inherited") => Ok(Some(Origin::Inherited {
                worktree_id: self.text("origin_worktree")?,
                commit: self.text_or_null("origin_commit")?,
            })),
            Some(_) => Ok(None),
            None => {
                let marked = self.text_or_null("origin_worktree")?;
                let Some(import_id) = marked.as_deref().and_then(|m| m.strip_prefix("import:"))
                else {
                    return Ok(None);
                };
                Ok(Some(Origin::Imported {
                    import_id: import_id.to_owned(),
                    commit: self.text_or_null("origin_commit")?,
                }))
            }
        }
    }
}

/// Runs `sql` with `params` and maps each row through `f`.
pub(crate) fn query<T>(
    s: &Snapshot<'_>,
    sql: &str,
    params: impl rusqlite::Params,
    mut f: impl FnMut(&Cols<'_, '_, '_>) -> Result<T, StoreError>,
) -> Result<Vec<T>, StoreError> {
    let conn = s.connection();
    let mut statement = conn.prepare(sql).map_err(|e| s.error(e))?;
    let mut rows = statement.query(params).map_err(|e| s.error(e))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| s.error(e))? {
        out.push(f(&Cols { row, s })?);
    }
    Ok(out)
}

/// `CHECK_COLUMNS`.
pub(crate) const CHECK_COLUMNS: &str = "c.project AS check_project, c.test_path AS check_test_path, \
     c.kind AS check_kind, c.full_name AS check_full_name";

/// `toKnownState` of a `SELECT_STATES` row.
pub(crate) fn known_state(c: &Cols<'_, '_, '_>) -> Result<KnownState, StoreError> {
    Ok(KnownState {
        check: c.check()?,
        outcome: c.one_of("outcome", Outcome::of)?,
        validity: c.one_of("validity", Validity::of)?,
        pending_phase: c.one_of_or_null("pending_phase", Phase::of)?,
        observed_at: c.int_or_null("observed_at")?,
        commit: c.text_or_null("commit_sha")?,
        origin: c.origin()?,
        duration_ms: c.int_or_null("duration_ms").ok().flatten(),
        location: c.location("location_")?,
        summary: c.text_or_null("summary")?,
        fingerprint: c.text_or_null("fingerprint")?,
    })
}

/// `testFileKeys.list(worktreeId)`.
pub fn key_rows(s: &Snapshot<'_>, worktree_id: &str) -> Result<Vec<KeyRow>, StoreError> {
    query(
        s,
        "SELECT project, path, key, revision, pending FROM test_file_keys
         WHERE worktree_id = ?1 ORDER BY project, path",
        [worktree_id],
        |c| {
            Ok(KeyRow {
                test_file: TestFileRef::new(c.text("project")?, c.text("path")?),
                key: c.text_or_null("key")?,
                revision: c.int("revision")?,
                pending: c.one_of_or_null("pending", Phase::of)?,
            })
        },
    )
}

/// `runs.inFlight(worktreeId, startedSince)`.
pub fn runs_in_flight(
    s: &Snapshot<'_>,
    worktree_id: &str,
    started_since: i64,
) -> Result<Vec<RunRecord>, StoreError> {
    query(
        s,
        "SELECT id, revision, test_files, started_at FROM runs
         WHERE worktree_id = ?1 AND end_state IS NULL AND started_at >= ?2
         ORDER BY started_at, rowid",
        (worktree_id, started_since),
        |c| {
            let files = c.json("test_files")?;
            Ok(RunRecord {
                id: c.text("id")?,
                revision: c.int("revision")?,
                test_files: files
                    .as_array()
                    .map(|items| items.iter().filter_map(TestFileRef::from_json).collect())
                    .unwrap_or_default(),
                started_at: c.int("started_at")?,
            })
        },
    )
}

const CHECKPOINT_COLUMNS: &str = "id, revision, completed_at, end_state";

fn checkpoint(c: &Cols<'_, '_, '_>) -> Result<Checkpoint, StoreError> {
    Ok(Checkpoint {
        id: c.text("id")?,
        revision: c.int("revision")?,
        completed_at: c.int_or_null("completed_at")?,
        end: c.text_or_null("end_state")?,
        lane: None,
    })
}

/// The worktree's one-lane checkpoints by id (`readLanes`): `fast` or `slow`.
fn checkpoint_lanes(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Vec<(String, String)>, StoreError> {
    let Some(raw) = s.meta(&meta_key("checkpoint-lanes.", worktree_id))? else {
        return Ok(Vec::new());
    };
    let Ok(Value::Object(lanes)) = squeal_json::parse(&raw) else {
        return Ok(Vec::new());
    };
    Ok(lanes
        .iter()
        .filter_map(|(id, lane)| {
            let lane = lane.as_str().filter(|l| *l == "fast" || *l == "slow")?;
            Some((id.as_str()?.to_owned(), lane.to_owned()))
        })
        .collect())
}

fn with_lane(
    s: &Snapshot<'_>,
    worktree_id: &str,
    mut record: Checkpoint,
) -> Result<Checkpoint, StoreError> {
    record.lane = checkpoint_lanes(s, worktree_id)?
        .into_iter()
        .find(|(id, _)| *id == record.id)
        .map(|(_, lane)| lane);
    Ok(record)
}

/// `checkpoints.get(id)`, with its lane.
pub fn checkpoint_by_id(
    s: &Snapshot<'_>,
    id: &str,
) -> Result<Option<(Checkpoint, String)>, StoreError> {
    let sql = format!("SELECT {CHECKPOINT_COLUMNS}, worktree_id FROM checkpoints WHERE id = ?1");
    let found = query(s, &sql, [id], |c| {
        Ok((checkpoint(c)?, c.text("worktree_id")?))
    })?;
    match found.into_iter().next() {
        None => Ok(None),
        Some((record, worktree)) => Ok(Some((with_lane(s, &worktree, record)?, worktree))),
    }
}

/// `checkpoints.lastCompleted(worktreeId)`, with its lane.
pub fn last_completed(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Option<Checkpoint>, StoreError> {
    let sql = format!(
        "SELECT {CHECKPOINT_COLUMNS} FROM checkpoints WHERE worktree_id = ?1
         AND end_state = 'completed' ORDER BY completed_at DESC, rowid DESC LIMIT 1"
    );
    let found = query(s, &sql, [worktree_id], checkpoint)?;
    found
        .into_iter()
        .next()
        .map(|record| with_lane(s, worktree_id, record))
        .transpose()
}

/// `checkpoints.lastCompletedFull(worktreeId)`: no one-lane checkpoint, and no lane.
pub fn last_completed_full(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Option<Checkpoint>, StoreError> {
    let one_lane: Vec<Value> = checkpoint_lanes(s, worktree_id)?
        .into_iter()
        .map(|(id, _)| Value::from(id))
        .collect();
    let ids = squeal_json::to_string(&Value::Array(one_lane));
    let sql = format!(
        "SELECT {CHECKPOINT_COLUMNS} FROM checkpoints WHERE worktree_id = ?1
         AND end_state = 'completed' AND id NOT IN (SELECT value FROM json_each(?2))
         ORDER BY completed_at DESC, rowid DESC LIMIT 1"
    );
    Ok(query(s, &sql, (worktree_id, ids), checkpoint)?
        .into_iter()
        .next())
}

/// `revisions.lastAtOtherHead(worktreeId, head)`.
pub fn last_at_other_head(
    s: &Snapshot<'_>,
    worktree_id: &str,
    head: &str,
) -> Result<Option<i64>, StoreError> {
    let found = query(
        s,
        "SELECT number FROM revisions WHERE worktree_id = ?1 AND head IS NOT ?2
         ORDER BY number DESC LIMIT 1",
        (worktree_id, head),
        |c| c.int("number"),
    )?;
    Ok(found.into_iter().next())
}

/// A `meta` value parsed as JSON; `None` when there is none or it does not parse.
pub fn meta_json(s: &Snapshot<'_>, key: &str) -> Result<Option<Value>, StoreError> {
    Ok(s.meta(key)?.and_then(|raw| squeal_json::parse(&raw).ok()))
}

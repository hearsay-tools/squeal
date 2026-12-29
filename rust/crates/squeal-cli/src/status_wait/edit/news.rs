//! Compare outcomes, not currentness: withdrawing a key is not a recovery.
//! Keep the compact check ids of the start view. Read it again only when
//! the states marker moves, and resolve names only for actual transitions.
use super::*;
use squeal_hooks::news::{Observation, Outcome, TempRoots, transition};
use std::collections::HashMap;

type States = HashMap<i64, Observation>;

fn states(db: &Snapshot<'_>, id: &str) -> rusqlite::Result<States> {
    let mut read = db
        .connection()
        .prepare("SELECT check_id,outcome,fingerprint FROM known_states WHERE worktree_id=?")?;
    read.query_map([id], |r| {
        let outcome = match r.get_ref(1)?.as_str()? {
            "pass" => Outcome::Pass,
            "fail" => Outcome::Fail,
            "skip" => Outcome::Skip,
            "unknown" => Outcome::Unknown,
            _ => return Err(rusqlite::Error::InvalidQuery),
        };
        let fingerprint = r.get::<_, Option<String>>(2)?.map(Into::into);
        Ok((
            r.get(0)?,
            Observation {
                outcome,
                fingerprint,
            },
        ))
    })?
    .collect()
}

pub(super) struct Start {
    initial: States,
    marker: Option<String>,
    changes: Vec<TestFileRef>,
}
impl Start {
    pub(super) fn read(db: &Snapshot<'_>, store: &Store) -> Result<Self, StoreError> {
        Ok(Self {
            initial: states(db, &store.id).map_err(|e| db.error(e))?,
            marker: store.marker(db)?,
            changes: vec![],
        })
    }
    pub(super) fn changes(
        &mut self,
        store: &Store,
        selection: &Selection,
    ) -> Option<&[TestFileRef]> {
        if self.marker.is_none() || self.marker != selection.marker {
            let changes = squeal_store::read(&store.paths.store, StoreKind::Main, |db| {
                if store.marker(db)? != selection.marker {
                    return Ok(None);
                }
                self.compare(db, &store.id)
                    .map(Some)
                    .map_err(|e| db.error(e))
            })
            .ok()??;
            self.changes = changes;
            self.marker.clone_from(&selection.marker);
        }
        Some(&self.changes)
    }
    fn compare(&self, db: &Snapshot<'_>, id: &str) -> rusqlite::Result<Vec<TestFileRef>> {
        let tmp = std::env::temp_dir();
        let real = tmp.canonicalize().unwrap_or_else(|_| tmp.clone());
        let roots = TempRoots::new(&[
            tmp.to_string_lossy().into_owned(),
            real.to_string_lossy().into_owned(),
            "/tmp".into(),
        ]);
        let now = states(db, id)?;
        let changed = now
            .iter()
            .filter_map(|(k, to)| transition(&roots, self.initial.get(k), to).map(|_| k));
        let retired = self
            .initial
            .iter()
            .filter_map(|(k, v)| (v.outcome == Outcome::Fail && !now.contains_key(k)).then_some(k));
        let mut check = db
            .connection()
            .prepare("SELECT project,test_path FROM checks WHERE id=?")?;
        changed
            .chain(retired)
            .map(|k| {
                check.query_row([k], |r| {
                    Ok(TestFileRef {
                        project: r.get(0)?,
                        path: r.get(1)?,
                    })
                })
            })
            .collect()
    }
}

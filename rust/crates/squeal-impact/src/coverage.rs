//! Prefer a current record. Otherwise rank result keys by the code store's
//! recorded time, exact owner before unique path, before fetching any blobs.
use crate::{
    called::{State, classify},
    items,
    model::{Id, Model, Paths},
    record::{Records, VERSION},
};
use squeal_policy::Kind;
use squeal_store::{Snapshot, StoreError, StoreKind, repos::TestFileKey};
use std::{collections::HashMap, path::Path};

type CoverageRead = Option<(View, Option<i64>)>;

pub struct View {
    pub record: bool,
    pub fresh: bool,
    pub states: HashMap<Id, State>,
    pub missing: State,
}
impl Default for View {
    fn default() -> Self {
        Self {
            record: false,
            fresh: false,
            states: HashMap::new(),
            missing: State::Unknown,
        }
    }
}

/// The two stores have independent snapshots. Transfer the owner index,
/// not an open main-store transaction, across the optional store's busy wait.
#[derive(Default)]
pub struct Requests {
    keys: Vec<Option<String>>,
    owners: HashMap<String, Vec<(usize, bool)>>,
}
impl Requests {
    pub fn new(
        db: &Snapshot,
        code: &Path,
        rows: &[TestFileKey],
        m: &mut Model,
    ) -> Result<Self, StoreError> {
        let mut exact = HashMap::new();
        let mut unique = HashMap::new();
        let mut requests = Self::default();
        for (i, t) in m.tests.iter_mut().enumerate() {
            unique
                .entry(t.path)
                .and_modify(|p| *p = None)
                .or_insert(Some(i));
            let records = t.runner != Kind::Pytest;
            if records {
                exact.insert((rows[i].test_file.project.as_str(), t.path), i);
            }
            let current = records && m.policy.coverage.enabled && m.policy.complexity.enabled;
            if current {
                t.coverage.missing = State::Missing;
            }
            requests
                .keys
                .push(if current { rows[i].key.clone() } else { None });
        }
        if !code.exists() || exact.is_empty() {
            return Ok(requests);
        }
        let mut stmt = db
            .connection()
            .prepare(
                "SELECT c.project,c.test_path,r.key FROM checks c
             JOIN results r ON r.check_id=c.id WHERE c.kind='file'",
            )
            .map_err(|e| db.error(e))?;
        let mut cursor = stmt.query([]).map_err(|e| db.error(e))?;
        while let Some(row) = cursor.next().map_err(|e| db.error(e))? {
            let get = |i: usize| row.get::<_, String>(i).map_err(|e| db.error(e));
            let Some(p) = m.paths.lookup(&get(1)?.into()) else {
                continue;
            };
            let owner = exact.get(&(get(0)?.as_str(), p)).copied();
            if let Some(i) = owner.or_else(|| unique.get(&p).copied().flatten())
                && m.tests[i].runner != Kind::Pytest
            {
                requests
                    .owners
                    .entry(get(2)?)
                    .or_default()
                    .push((i, owner.is_some()));
            }
        }
        Ok(requests)
    }
    pub fn apply(&self, code: &Path, id: &str, m: &mut Model) {
        if !code.exists() || self.keys.is_empty() {
            return;
        }
        let read = squeal_store::read(code, StoreKind::Code, |s| {
            self.views(s, id, &mut m.paths).map_err(|e| s.error(e))
        });
        // Missing, unreadable and pre-migration code stores supply no evidence.
        if let Ok(views) = read {
            for (test, view) in m.tests.iter_mut().zip(views) {
                if let Some((view, stale)) = view {
                    test.coverage = view;
                    if let Some(time) = stale {
                        m.stale.coverage.push(time);
                    }
                }
            }
        }
    }
    fn views(
        &self,
        db: &Snapshot,
        id: &str,
        paths: &mut Paths,
    ) -> rusqlite::Result<Vec<CoverageRead>> {
        let mut records = Records::default();
        let mut views = vec![];
        for key in &self.keys {
            let current = match key {
                Some(key) => view(&mut records, db, id, paths, key, true)?.map(|v| (v, None)),
                None => None,
            };
            views.push(current);
        }
        if views.iter().all(Option::is_some) || self.owners.is_empty() {
            return Ok(views);
        }
        let mut winners = vec![None; views.len()];
        let mut stmt = db.connection().prepare(
            "SELECT result_key,recorded_at FROM coverage WHERE provider_version=?
             ORDER BY recorded_at DESC,result_key DESC",
        )?;
        let mut cursor = stmt.query([VERSION])?;
        while let Some(row) = cursor.next()? {
            let key = row.get::<_, String>(0)?;
            for &(i, exact) in self.owners.get(&key).into_iter().flatten() {
                if views[i].is_some() {
                    continue;
                }
                if winners[i].is_none() || (exact && matches!(winners[i], Some((_, _, false)))) {
                    winners[i] = Some((key.clone(), row.get::<_, i64>(1)?, exact));
                }
            }
        }
        for (i, winner) in winners.into_iter().enumerate() {
            if let Some((key, time, _)) = winner {
                views[i] = view(&mut records, db, id, paths, &key, false)?.map(|v| (v, Some(time)));
            }
        }
        Ok(views)
    }
}

fn view(
    records: &mut Records,
    db: &Snapshot,
    id: &str,
    paths: &mut Paths,
    key: &str,
    fresh: bool,
) -> rusqlite::Result<Option<View>> {
    let Some(record) = records.get(db, key)? else {
        return Ok(None);
    };
    if record["sources"].as_array().is_none() || record["unread"].as_array().is_none() {
        return Ok(None);
    }
    let mut states: HashMap<_, _> = paths
        .list(&record["unread"])
        .into_iter()
        .map(|p| (p, State::Unknown))
        .collect();
    for source in items(&record["sources"]) {
        let Some(path) = source["path"].as_js_str() else {
            continue;
        };
        let state = classify(source, || {
            if fresh {
                records.first_line(db, id, &path.to_string_lossy())
            } else {
                None
            }
        });
        let entry = states.entry(paths.intern(path)).or_insert(State::Unknown);
        *entry = (*entry).min(state);
    }
    Ok(Some(View {
        record: true,
        fresh,
        states,
        ..View::default()
    }))
}

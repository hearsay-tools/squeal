//! Resolve names at this worktree's keys, not another checkout's last walk.
use super::*;
use squeal_states::{
    model::{KeyRow, Outcome, Validity},
    states::{class_of, read_worktree_states},
};
use squeal_store::{
    Snapshot, StoreError, StoreKind,
    layout::{self, StorePaths},
    repos::test_file_keys,
};
use std::collections::{HashMap, HashSet};

pub(super) struct File {
    pub row: KeyRow,
    pub state: Validity,
    pub verdict: Option<&'static str>,
    pub named: bool,
}
pub(super) struct Selection {
    pub files: Vec<File>,
    pub focus: Option<Value>,
    pub paths: Vec<Value>,
    pub unmatched: Vec<String>,
    marker: Option<String>,
    listed: usize,
}

impl Selection {
    // While inventory is tentative a checkpoint can report every file as
    // unknown at the old revision. That is not proof of an old stored pass.
    pub fn agrees(&self, p: &Value) -> bool {
        let current = self.files.iter().filter(|f| f.state == Validity::Current);
        let failed = current
            .clone()
            .filter(|f| f.verdict == Some("fail"))
            .count() as i64;
        let passed = current.count() as i64 - failed;
        n(&p["total"]) == self.listed as i64
            && n(&p["failed"]) >= failed
            && n(&p["passed"]) >= passed
    }
}

pub(super) struct Store {
    pub paths: StorePaths,
    pub id: String,
    pub names: Vec<(String, bool)>,
    checks: Vec<String>,
}
impl Store {
    pub fn new(root: &Path, cwd: &Path, opts: &Options) -> Option<Self> {
        let paths = StorePaths::of(&layout::resolve_common_dir(root).ok()??);
        let id = layout::worktree_id_for(root).ok()?;
        let names = opts
            .paths
            .iter()
            .map(|path| {
                let abs = layout::normalize(&cwd.join(path));
                match abs.strip_prefix(root) {
                    Ok(rel) if rel.as_os_str().is_empty() => (".".into(), true),
                    Ok(rel) => (rel.to_string_lossy().into_owned(), abs.is_dir()),
                    Err(_) => (path.clone(), false),
                }
            })
            .collect();
        Some(Self {
            paths,
            id,
            names,
            checks: opts.checks.clone(),
        })
    }
    fn marker(&self, db: &Snapshot<'_>) -> Result<Option<String>, StoreError> {
        db.meta(&format!("states-marker.{}", self.id))
    }
    pub fn unchanged(&self, selection: &Selection) -> bool {
        squeal_store::read(&self.paths.store, StoreKind::Main, |db| self.marker(db))
            .is_ok_and(|m| m == selection.marker)
    }
    // Pin each live source query to the same revision. The checkpoint's tests
    // are paths, not project/path pairs, so prefer the exact stored pairs.
    pub fn live_readers(&self, live: &Live, obs: &Value, end: Instant) -> HashMap<String, Value> {
        let mut readers = HashMap::new();
        for (p, dir) in &self.names {
            if *dir || readers.contains_key(p) || Instant::now() >= end {
                continue;
            }
            let q = Checkpoint {
                files: [p.clone()].into(),
                selection: true,
                ..Default::default()
            };
            if let Ok(answer) = live.checkpoint(q, end)
                && answer["revision"] == obs["revision"]
                && list(&answer["tests"]).len() as i64 == n(&answer["total"])
            {
                readers.insert(p.clone(), answer);
            }
        }
        readers
    }
    pub fn read(
        &self,
        live: &HashMap<String, Value>,
        asks: &mut ask::Wait,
    ) -> Result<Selection, StoreError> {
        squeal_store::read(&self.paths.store, StoreKind::Main, |db| {
            asks.observe(db)?;
            self.select(db, live)
        })
    }
    fn select(
        &self,
        db: &Snapshot<'_>,
        live: &HashMap<String, Value>,
    ) -> Result<Selection, StoreError> {
        let rows = test_file_keys(db, &self.id)?;
        let states = read_worktree_states(db, &self.id)?;
        let listed = rows
            .iter()
            .map(|k| k.test_file.path.as_str())
            .collect::<HashSet<_>>();
        // The socket names paths, not project/path pairs. When a path
        // belongs to several projects, consult the stored walks to disambiguate.
        // Otherwise avoid inflating the entire import graph on every poll.
        let unique = listed.len() == rows.len();
        let sources = self
            .names
            .iter()
            .filter(|(p, d)| {
                !*d && !listed.contains(p.as_str()) && (!unique || !live.contains_key(p))
            })
            .map(|(p, _)| p.as_str())
            .collect();
        let reads = walks::readers(db, &self.id, &rows, &sources)?;
        let mut files = vec![];
        let mut paths = vec![];
        let mut unmatched = vec![];
        let mut seen = HashSet::new();
        for (path, dir) in &self.names {
            let own = listed.contains(path.as_str());
            let mut count = 0;
            for (i, row) in rows.iter().enumerate() {
                let p = &row.test_file.path;
                let hit = if *dir {
                    path == "." || p.strip_prefix(path).is_some_and(|s| s.starts_with('/'))
                } else if own {
                    p == path
                } else {
                    reads.get(path).is_some_and(|hits| hits.contains(&i))
                        || live.get(path).is_some_and(|reply| {
                            list(&reply["tests"]).iter().any(|v| *v == p.as_str())
                                && !reads.get(path).is_some_and(|hits| {
                                    hits.iter().any(|&j| rows[j].test_file.path == *p)
                                })
                        })
                };
                if !hit {
                    continue;
                }
                count += 1;
                if !seen.insert(i) {
                    continue;
                }
                let checks = states.file(&row.id()).map(|s| &s.checks);
                let state = class_of(Some(row), checks);
                let verdict = checks
                    .filter(|_| matches!(state, Validity::Current | Validity::Stale))
                    .and_then(|c| {
                        [Outcome::Fail, Outcome::Pass, Outcome::Skip]
                            .into_iter()
                            .find(|o| c.outcome[o.index()] > 0)
                    })
                    .map(Outcome::as_str);
                files.push(File {
                    row: row.clone(),
                    state,
                    verdict,
                    named: self.names.iter().any(|(n, d)| !*d && n == p),
                });
            }
            if count == 0 {
                unmatched.push(path.clone());
            }
            let kind = if *dir {
                "directory"
            } else if own {
                "test-file"
            } else if count > 0 {
                "source"
            } else {
                "unmatched"
            };
            paths.push(object! {"path"=>path,"kind"=>kind,"selects"=>count as i64});
        }
        Ok(Selection {
            focus: focus::project(db, &self.id, &files, &self.checks)?,
            files,
            paths,
            unmatched,
            listed: rows.len(),
            marker: self.marker(db)?,
        })
    }
}

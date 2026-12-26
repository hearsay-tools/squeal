//! The sink names the result it applied, independently of transitions or the
//! current inventory. Each meta family ages by its own last change.
use super::*;
use squeal_json::{JsString, Object, object};

const KEPT: usize = 1024;

pub(super) struct Recent {
    name: String,
    entries: HashMap<JsString, (usize, Value)>,
    next: usize,
    changed: bool,
}

impl Recent {
    pub fn read(tx: &Transaction<'_>, name: String, valid: fn(&Value) -> bool) -> Result<Self> {
        let mut entries = HashMap::new();
        if let Some(Value::Object(map)) = remote::read(tx, &name)? {
            for (id, value) in map.iter().filter(|(_, v)| valid(v)) {
                entries.insert(id.clone(), (entries.len(), value.clone()));
            }
        }
        Ok(Self {
            name,
            next: entries.len(),
            entries,
            changed: false,
        })
    }

    fn get(&self, id: &JsString) -> Option<&Value> {
        self.entries.get(id).map(|(_, v)| v)
    }

    pub fn set(&mut self, id: JsString, value: Option<Value>) {
        if self.get(&id) == value.as_ref() {
            return;
        }
        self.changed = true;
        if let Some(value) = value {
            self.entries.insert(id, (self.next, value));
            self.next += 1;
        } else {
            self.entries.remove(&id);
        }
    }

    pub fn save(self, tx: &Transaction<'_>) -> Result<()> {
        if self.changed {
            let mut rows: Vec<_> = self.entries.into_iter().collect();
            rows.sort_unstable_by_key(|(_, (position, _))| *position);
            let skip = rows.len().saturating_sub(KEPT);
            let newest: Object = rows
                .into_iter()
                .skip(skip)
                .map(|(id, (_, v))| (id, v))
                .collect();
            remote::put(tx, &self.name, newest.into())?;
        }
        Ok(())
    }
}

pub(super) fn number(v: &Value) -> bool {
    matches!(v, Value::Real(_) | Value::Int(_))
}

pub(super) fn identity(file: &TestFileRef, check: &Check) -> JsString {
    let kind = if *check == Check::File {
        "file"
    } else {
        "test"
    };
    let mut id = JsString::from(format!("{kind}\0{}\0{}\0", file.project, file.path));
    if let Check::Test(name) = check {
        id.push_js(name);
    }
    id
}

pub(super) struct Failures {
    keys: Recent,
    producers: Recent,
}

impl Failures {
    pub fn read(tx: &Transaction<'_>, wt: &str) -> Result<Self> {
        Ok(Self {
            keys: Recent::read(tx, format!("failure-keys:{wt}"), |v| {
                v.as_js_str().is_some()
            })?,
            producers: Recent::read(tx, format!("failure-producers:{wt}"), |v| {
                v["runId"].as_js_str().is_some() && number(&v["recordedAt"])
            })?,
        })
    }

    // TS has already recorded these bounded maps. A retained entry must
    // agree with a legacy failure. Do not refresh its age or undo eviction.
    pub fn agrees(&self, file: &TestFileRef, check: &Check, key: &str, run: &str, at: i64) -> bool {
        let id = identity(file, check);
        self.keys.get(&id).is_none_or(|v| v.as_str() == Some(key))
            && self.producers.get(&id).is_none_or(|v| {
                v["runId"].as_str() == Some(run) && v["recordedAt"].as_i64() == Some(at)
            })
    }

    pub fn applied(&mut self, file: &TestFileRef, states: &[State], key: &str, run: &str, at: i64) {
        for s in states {
            if s.outcome == Outcome::Unknown {
                continue;
            }
            let id = identity(file, &s.check);
            let failed = s.outcome == Outcome::Fail;
            self.keys.set(id.clone(), failed.then(|| key.into()));
            self.producers
                .set(id, failed.then(|| object! {"runId"=>run, "recordedAt"=>at}));
        }
    }

    pub fn save(self, tx: &Transaction<'_>) -> Result<()> {
        self.keys.save(tx)?;
        self.producers.save(tx)
    }
}

// A peer may have learned more startup paths since the inventory was keyed.
// Compare against the walk belonging to this worktree, not the peer's walk.
fn unresolved(tx: &Transaction<'_>, wt: &str, project: &str) -> Result<bool> {
    use rusqlite::OptionalExtension;
    use std::collections::HashSet;
    let Some(Value::Array(paths)) = remote::read(tx, &format!("observedStartup.{project}"))? else {
        return Ok(false);
    };
    let raw: Option<String> = tx
        .query_row(
            "SELECT w.files FROM worktree_environment_hashes h JOIN environment_walks w
         ON w.project=h.project AND w.environment=h.hash WHERE h.worktree_id=? AND h.project=?",
            [wt, project],
            |r| r.get(0),
        )
        .optional()?;
    let walk = raw.and_then(|v| squeal_json::parse(&v).ok());
    let keyed: HashSet<_> = walk
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_js_str)
        .collect();
    Ok(paths
        .iter()
        .filter_map(Value::as_js_str)
        .any(|p| !keyed.contains(p)))
}

fn note(v: &Value) -> bool {
    let outcome = |k: &str| matches!(v[k].as_str(), Some("pass" | "fail"));
    ["key", "fromWorktreeId", "toWorktreeId"]
        .iter()
        .all(|&k| v[k].as_js_str().is_some())
        && outcome("from")
        && outcome("to")
        && number(&v["at"])
        && v.get("failure").is_none_or(|f| f.as_js_str().is_some())
}

/// The comparison is shared, unlike a transition. Read before any replacement,
/// including rows stored under an actual machine's key without changing state.
pub(super) fn flips(tx: &Transaction<'_>, b: &Captured) -> Result<()> {
    let mut notes = None;
    let mut blocked = HashMap::new();
    let mut prior = tx.prepare(
        "SELECT c.kind,c.full_name,r.outcome,r.worktree_id,f.summary
         FROM results r JOIN checks c ON c.id=r.check_id LEFT JOIN failure_texts f ON f.id=r.failure_id
         WHERE r.key=? AND c.project=? AND c.test_path=? AND c.kind IN ('test','file')
         AND r.outcome IN ('pass','fail')",
    )?;
    for c in &b.changes {
        let file = &c.file;
        let (key, states) = match (&c.key, &c.other) {
            (Some(key), _) => (key, &c.states),
            (_, Some((key, states))) => (key, states),
            _ => continue,
        };
        if !blocked.contains_key(&file.project) {
            blocked.insert(
                &file.project,
                unresolved(tx, &b.run.worktree, &file.project)?,
            );
        }
        if blocked[&file.project] {
            continue;
        }
        let mut before = HashMap::new();
        let mut rows = prior.query([key, &file.project, &file.path])?;
        while let Some(row) = rows.next()? {
            let check = if row.get_ref(0)?.as_str()? == "file" {
                Check::File
            } else {
                Check::Test(row.get::<_, String>(1)?.into())
            };
            before.insert(
                check,
                (
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ),
            );
        }
        for state in states {
            let Some((from, wt, summary)) = before.remove(&state.check) else {
                continue;
            };
            let to = write::outcome(state.outcome);
            if !matches!((from.as_str(), to), ("pass", "fail") | ("fail", "pass")) {
                continue;
            }
            if notes.is_none() {
                notes = Some(Recent::read(tx, "flaky-checks".into(), note)?);
            }
            let notes = notes.as_mut().unwrap();
            let id = identity(file, &state.check);
            let mut flip = object! {"key"=>key, "from"=>from, "to"=>to,
            "fromWorktreeId"=>wt, "toWorktreeId"=>&b.run.worktree, "at"=>b.at};
            if to == "pass"
                && let Value::Object(o) = &mut flip
            {
                if let Some(summary) = summary {
                    o.insert("failure", summary);
                }
                if !notes.get(&id).is_some_and(|v| v["key"] == key.as_str()) {
                    o.insert("noEarlierPass", true);
                }
            }
            notes.set(id, Some(flip));
        }
    }
    if let Some(notes) = notes {
        notes.save(tx)?;
    }
    Ok(())
}

pub(super) fn failed_load(tx: &Transaction<'_>, b: &Captured) -> Result<()> {
    if let Some(load) = b.tier_load
        && b.changes
            .iter()
            .any(|c| c.key.is_some() && c.states.iter().any(|s| s.outcome == Outcome::Fail))
    {
        let mut loads = Recent::read(tx, "failed-run-loads".into(), number)?;
        loads.set((&b.run.run_id).into(), Some(load.into()));
        loads.save(tx)?;
    }
    Ok(())
}

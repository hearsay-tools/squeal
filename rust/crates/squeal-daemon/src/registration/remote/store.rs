//! All callbacks return owned data. No provider, filesystem probe or SSH wait in a transaction.
use super::*;
use crate::{
    journal::queue::Request,
    writer::{self, Job, Priority},
};
use rusqlite::{OptionalExtension, Transaction};
use squeal_json::{parse, to_string};
use squeal_remote::{
    daemon_lane::DaemonOptions,
    summary::{REMOTE_POOL_TOPIC, REMOTE_SUMMARY_TOPIC},
};
use squeal_store::{StoreKind, repos::TestFileRef};

#[derive(Clone)]
pub(super) struct Store {
    scratch: Scratch,
    writer: Writer,
    id: String,
}
fn read(tx: &Transaction<'_>, key: &str) -> rusqlite::Result<Option<String>> {
    tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()
}
fn set(tx: &Transaction<'_>, key: &str, value: &str) -> rusqlite::Result<()> {
    if value.is_empty() {
        tx.execute("DELETE FROM meta WHERE key=?", [key])?;
    } else {
        tx.execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
            [key, value],
        )?;
    }
    Ok(())
}
fn list(raw: Option<String>) -> Vec<Value> {
    match raw.and_then(|s| parse(&s).ok()) {
        Some(Value::Array(rows)) => rows,
        _ => vec![],
    }
}
fn report(r: io::Result<()>) {
    if let Err(e) = r {
        eprintln!("remote metadata: {e}")
    }
}
impl Store {
    pub fn new(o: &Owner) -> Self {
        Self {
            scratch: o.pool.scratch.clone(),
            writer: o.pool.writer.clone(),
            id: o.id.clone(),
        }
    }
    fn write<T: Send + 'static>(
        &self,
        f: impl Fn(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> io::Result<T> {
        Request::new(Job::new(self.id.clone(), Priority::Ledger, f)).wait(&self.writer)
    }
    fn get(&self, key: &str) -> io::Result<Option<String>> {
        writer::snapshot(&self.scratch, StoreKind::Main, |tx| read(tx, key))
    }
    fn lookup(&self, key: &str) -> Option<String> {
        self.get(key).unwrap_or_else(|e| {
            report(Err(e));
            None
        })
    }
    fn key(&self, topic: &str) -> Option<String> {
        let prefix = match topic {
            REMOTE_SUMMARY_TOPIC => "remote-summary",
            REMOTE_POOL_TOPIC => "remote-pool",
            _ => return None,
        };
        Some(format!("{prefix}:{}", self.id))
    }
    fn last(&self, topic: &str) -> Option<String> {
        if let Some(key) = self.key(topic) {
            return self.lookup(&key);
        }
        list(self.lookup(&format!("notes.{}", self.id)))
            .iter()
            .rev()
            .find(|r| r["topic"] == topic)?["text"]
            .as_str()
            .map(str::to_owned)
    }
    pub fn note(
        &self,
        text: &str,
        topic: &str,
        revision: Option<i64>,
        reason: Option<Value>,
    ) -> io::Result<()> {
        let text = text.to_owned();
        if let Some(key) = self.key(topic) {
            return self.write(move |tx| set(tx, &key, &text));
        }
        let key = format!("notes.{}", self.id);
        let mut note = squeal_json::Object::new();
        note.insert("at", epoch()?);
        let id = self.id.clone();
        note.insert("topic", topic);
        note.insert(
            "text",
            squeal_keys::volatile::strip_vt_control(
                &text.into(),
                squeal_keys::volatile::VtPattern::Node24_21,
            ),
        );
        if let Some(reason) = reason {
            note.insert("notRun", reason);
        }
        self.write(move |tx| {
            let mut rows = list(read(tx, &key)?);
            let mut note = note.clone();
            // Asynchronous lane callbacks have no owner borrow. Snapshot the latest
            // committed revision in the same writer turn as the note.
            let revision = match revision {
                Some(n) => n,
                None => tx.query_row(
                    "SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?",
                    [&id],
                    |r| r.get(0),
                )?,
            };
            note.insert("revision", revision);
            let note = Value::Object(note);
            let mut drop = rows
                .iter()
                .filter(|v| v["topic"] == note["topic"])
                .count()
                .saturating_sub(2);
            rows.retain(|v| {
                if drop > 0 && v["topic"] == note["topic"] {
                    drop -= 1;
                    false
                } else {
                    true
                }
            });
            rows.push(note);
            rows.drain(..rows.len().saturating_sub(20));
            set(tx, &key, &to_string(&Value::Array(rows)))
        })
    }
    pub fn outages(&self) -> io::Result<Vec<TestFileRef>> {
        let rows = list(self.get("unknown-runs")?);
        Ok(rows
            .iter()
            .filter(|v| v["worktreeId"] == self.id.as_str())
            .filter_map(|v| {
                let reason =
                    squeal_store::stored_not_run(v.get("notRun"), v["reason"].as_js_str()?)?;
                if !squeal_engine::assembly::heals(&reason) {
                    return None;
                }
                TestFileRef::from_json(&v["testFile"])
            })
            .collect())
    }
    pub fn attach(&self, o: &mut DaemonOptions, outage: bool) {
        let s = self.clone();
        o.note = Arc::new(move |text, topic| report(s.note(text, topic, None, None)));
        let s = self.clone();
        o.last_note = Arc::new(move |topic| s.last(topic));
        let s = self.clone();
        o.get_meta = Arc::new(move |key| s.lookup(key));
        let s = self.clone();
        o.set_meta = Arc::new(move |key, value| report(s.write(move |tx| set(tx, &key, &value))));
        o.log = Arc::new(|text| eprintln!("remote: {text}"));
        let once = std::sync::atomic::AtomicBool::new(outage);
        o.hooks.outage_before =
            Arc::new(move || once.swap(false, std::sync::atomic::Ordering::AcqRel));
    }
    pub fn holds(&self) -> io::Result<HashMap<JsString, i64>> {
        let key = format!("command-hold:{}", self.id);
        let mut rows = entries(self.get(&key)?);
        if rows.is_empty() {
            return Ok(HashMap::new());
        }
        let now = epoch()?;
        let ns = squeal_presence::host::pid_namespace();
        // Observe processes outside the writer. Compare the entire entry in
        // the transaction: a wrapper may since have recorded its SSH child.
        let stale: Vec<_> = rows
            .iter()
            .filter(|e| {
                e["until"].as_i64().is_some_and(|t| t <= now) || holder_gone(e, ns.as_deref())
            })
            .cloned()
            .collect();
        if !stale.is_empty() {
            rows = self.write(move |tx| {
                let mut current = entries(read(tx, &key)?);
                let n = current.len();
                current.retain(|e| !stale.contains(e));
                if current.len() != n {
                    let value = if current.is_empty() {
                        String::new()
                    } else {
                        to_string(&object! {"v"=>1, "entries"=>current.clone()})
                    };
                    set(tx, &key, &value)?;
                }
                Ok(current)
            })?;
        }
        Ok(rows
            .iter()
            .filter_map(|e| {
                let until = live_until(e, now)?;
                Some((e["token"].as_js_str()?.clone(), until))
            })
            .collect())
    }
    pub fn place(&self, token: JsString, machine: JsString) -> io::Result<bool> {
        let key = format!("command-hold:{}", self.id);
        self.write(move |tx| {
            let now = epoch().map_err(|_| rusqlite::Error::InvalidQuery)?;
            let mut rows = entries(read(tx, &key)?);
            let Some(Value::Object(entry)) = rows
                .iter_mut()
                .find(|v| v["token"].as_js_str() == Some(&token) && live_until(v, now).is_some())
            else {
                return Ok(false);
            };
            entry.insert("placement", "remote");
            entry.insert("remoteMachineId", &machine);
            set(tx, &key, &to_string(&object! {"v"=>1,"entries"=>rows}))?;
            Ok(true)
        })
    }
}
fn entries(raw: Option<String>) -> Vec<Value> {
    let Some(row) = raw.and_then(|s| parse(&s).ok()).filter(|v| v["v"] == 1) else {
        return vec![];
    };
    row["entries"].as_array().cloned().unwrap_or_default()
}
fn live_until(e: &Value, now: i64) -> Option<i64> {
    e["since"].as_i64()?;
    e["command"].as_str()?;
    for key in ["wrapper", "child"] {
        let p = e.get(key)?;
        if !p.is_null()
            && (p["pid"].as_i64().is_none()
                || p["startTime"].as_i64().is_none()
                || p["pidNamespace"].as_str().is_none())
        {
            return None;
        }
    }
    e["until"].as_i64().filter(|&t| t > now)
}
impl Store {
    pub fn walks(&self, files: &[TestFileRef]) -> io::Result<HashMap<TestFileRef, Vec<String>>> {
        writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
            let mut known = HashMap::new();
            let mut stmt =
                tx.prepare("SELECT closure_paths FROM test_files WHERE project=? AND path=?")?;
            for f in files {
                let raw: Option<String> = stmt
                    .query_row([&f.project, &f.path], |r| r.get(0))
                    .optional()?;
                if let Some(Value::Array(paths)) = raw.as_deref().and_then(|s| parse(s).ok())
                    && let Some(paths) = paths
                        .iter()
                        .map(|p| p.as_str().map(str::to_owned))
                        .collect::<Option<Vec<_>>>()
                    && paths.contains(&f.path)
                {
                    known.insert(f.clone(), paths);
                }
            }
            Ok(known)
        })
    }
}

fn holder_gone(entry: &Value, ns: Option<&str>) -> bool {
    use squeal_presence::host::{HarnessProcess, harness_gone};
    let mut recorded = false;
    for key in ["wrapper", "child"] {
        let record = &entry[key];
        if let Some(pid) = record["pid"].as_i64() {
            recorded = true;
            if !harness_gone(
                &HarnessProcess {
                    pid,
                    record: record.clone(),
                },
                ns,
            ) {
                return false;
            }
        }
    }
    recorded
}

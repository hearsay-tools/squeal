//! Registration only. The TypeScript status path has different frame and flip rules.
use super::*;
use crate::reads::{Cols, bad};
use crate::results::{result_row, select_results};
use crate::retries::record_file;
use rusqlite::{Row, Statement, types::ValueRef};
use squeal_keys::failure::{SourceLocation, failure_text};

/// The exact local file witness already verified in this snapshot by the daemon.
pub struct Witness<'a> {
    pub key: &'a str,
    pub run: &'a str,
    pub at: i64,
    pub remote: Option<&'a str>,
}

type Index = HashMap<String, Value>;

/// One indexed lookup per failure. Never search a check's result history or
/// infer the failure key from the current inventory, even on a unique hit.
pub struct ScratchFailures<'a> {
    s: &'a Snapshot<'a>,
    wt: &'a str,
    rules: &'a FingerprintRules,
    exact: Statement<'a>,
    keys: Index,
    producers: Index,
    loads: Index,
    notes: Index,
    remotes: HashMap<String, Index>,
    retries: HashMap<(String, String), (Value, usize)>,
    remaining: usize,
    /// The indexes are too large to read: whose failure it is stays unknown.
    unread: bool,
}

/// Bytes of one read, of the indexes and of the rows of its failures. Above it
/// the source of a failure is unknown, which never refuses the start of a
/// session (032-665).
const BUDGET: usize = 8 * 1024 * 1024;

/// False once the budget is spent.
fn spend(left: &mut usize, bytes: usize) -> bool {
    let after = left.checked_sub(bytes);
    *left = after.unwrap_or(0);
    after.is_some()
}

fn charge(s: &Snapshot<'_>, left: &mut usize, row: &Row<'_>) -> Result<bool, StoreError> {
    let mut size = 0;
    for i in 0..row.as_ref().column_count() {
        if let ValueRef::Text(bytes) | ValueRef::Blob(bytes) =
            row.get_ref(i).map_err(|e| s.error(e))?
        {
            size += bytes.len();
        }
    }
    Ok(spend(left, size))
}

impl<'a> ScratchFailures<'a> {
    pub fn new(
        s: &'a Snapshot<'a>,
        wt: &'a str,
        rules: &'a FingerprintRules,
    ) -> Result<Self, StoreError> {
        let (mut remaining, mut unread) = (BUDGET, false);
        let keys = meta_key("failure-keys:", wt);
        let producers = meta_key("failure-producers:", wt);
        let mut stmt = s
            .connection()
            .prepare("SELECT value FROM meta WHERE key IN (?,?,?,?,?,?)")
            .map_err(|e| s.error(e))?;
        let mut rows = stmt
            .query([
                keys.as_str(),
                &producers,
                "failed-run-loads",
                "failed-run-remotes",
                "retries",
                "flaky-checks",
            ])
            .map_err(|e| s.error(e))?;
        while let Some(row) = rows.next().map_err(|e| s.error(e))? {
            unread |= !charge(s, &mut remaining, row)?;
        }
        let map = |name| match unread {
            true => Ok(Vec::new()),
            false => meta_map(s, name),
        };
        let index = |name| map(name).map(|pairs| pairs.into_iter().collect());
        let mut remotes = HashMap::new();
        for (run, files) in map("failed-run-remotes")? {
            if let Value::Object(files) = files {
                let mut index = Index::new();
                for (file, remote) in files.iter() {
                    if let Some(file) = file.as_str()
                        && remote.as_js_str().is_some()
                    {
                        index.insert(file.to_owned(), remote.clone());
                    }
                }
                remotes.insert(run, index);
            }
        }
        let mut retries = HashMap::new();
        let records = match unread {
            true => Vec::new(),
            false => read_retries(s)?,
        };
        for record in records {
            if let Some(file) = record_file(&record)
                && let Some(key) = record["key"].as_str()
                && let Some(fact) = retry_fact(&[&record])
            {
                let bytes = squeal_json::to_string(&fact).len();
                retries.insert((file, key.to_owned()), (fact, bytes));
            }
        }
        let sql = select_results(
            "f.id AS text_id, f.summary AS text_summary, w.root, ",
            "LEFT JOIN worktrees w ON w.id=r.worktree_id WHERE r.check_id=? AND r.key=?",
        );
        Ok(Self {
            s,
            wt,
            rules,
            remaining,
            unread,
            exact: s.connection().prepare(&sql).map_err(|e| s.error(e))?,
            keys: index(&keys)?,
            producers: index(&producers)?,
            loads: index("failed-run-loads")?,
            notes: index("flaky-checks")?,
            remotes,
            retries,
        })
    }

    /// Add either `recorded` or `recordedUnknown`. A setup has neither.
    pub fn attribute(
        &mut self,
        id: i64,
        state: &KnownState,
        witness: Option<Witness<'_>>,
        out: &mut Object,
    ) -> Result<(), StoreError> {
        if state.check.kind == Kind::Setup {
            return Ok(());
        }
        if !self.attach(id, state, witness, out)? {
            out.insert("recordedUnknown", true);
        }
        Ok(())
    }

    fn attach(
        &mut self,
        id: i64,
        state: &KnownState,
        witness: Option<Witness<'_>>,
        out: &mut Object,
    ) -> Result<bool, StoreError> {
        if self.unread {
            return Ok(false);
        }
        let identity = state.check.identity();
        let saved_key = self.keys.get(&identity);
        let saved_producer = self.producers.get(&identity);
        let (key, run, at, remote) = match (&state.origin, witness) {
            (Some(Origin::Own), Some(w)) if !w.key.is_empty() => {
                if saved_key.is_some_and(|k| k.as_str() != Some(w.key))
                    || saved_producer.is_some_and(|p| producer(p) != Some((w.run, w.at)))
                {
                    return Err(bad(self.s, "producer", "conflicting producer evidence"));
                }
                (w.key, w.run, w.at, w.remote)
            }
            (Some(Origin::Inherited { .. } | Origin::Imported { .. }), None) => {
                let Some(key) = saved_key.and_then(Value::as_str).filter(|k| !k.is_empty()) else {
                    return Ok(false);
                };
                let Some((run, at)) = saved_producer.and_then(producer) else {
                    return Ok(false);
                };
                (key, run, at, None)
            }
            _ => return Ok(false),
        };
        let s = self.s;
        let mut rows = self.exact.query((id, key)).map_err(|e| s.error(e))?;
        let Some(row) = rows.next().map_err(|e| s.error(e))? else {
            return Ok(false);
        };
        if !charge(s, &mut self.remaining, row)? {
            return Ok(false);
        }
        let cols = Cols { row, s };
        let r = result_row(&cols)?;
        if r.check != state.check
            || r.key != key
            || r.run_id != run
            || r.recorded_at != at
            || at.unsigned_abs() > squeal_json::MAX_SAFE_INTEGER as u64
            || state.outcome != Outcome::Fail
        {
            return Ok(false);
        }
        // Never derive a fingerprint or copy a caller from damaged text.
        let summary = out.get("summary").and_then(Value::as_js_str);
        let intact = if let Some(text) = failure_text(summary, &r.errors) {
            cols.text_or_null("text_id")?.as_deref() == Some(&text.id)
                && cols.text_or_null("errors")?.as_deref() == Some(&text.errors)
                && cols.text_or_null("text_summary")? == state.summary
        } else {
            false
        };
        if (!intact && r.fingerprint.is_none()) || !matches_state(self.wt, state, &r, self.rules) {
            return Ok(false);
        }
        let file = state.check.test_file().id();
        let load = self.loads.get(run).filter(|v| is_number(Some(v)));
        // Charge shared metadata again before each copy into a failure.
        let kept = self.remotes.get(run).and_then(|files| files.get(&file));
        if let Some(name) = remote {
            if kept.is_some_and(|v| v.as_str() != Some(name)) {
                return Err(bad(s, "remote", "conflicting producer evidence"));
            }
            if !spend(&mut self.remaining, name.len()) {
                return Ok(false);
            }
        } else if let Some(name) = kept.and_then(Value::as_js_str) {
            let bytes = name.as_str().map_or_else(|| name.len_utf16() * 2, str::len);
            if !spend(&mut self.remaining, bytes) {
                return Ok(false);
            }
        }
        let retry = self.retries.get(&(file, key.to_owned()));
        if let Some((_, bytes)) = retry
            && !spend(&mut self.remaining, *bytes)
        {
            return Ok(false);
        }
        let mut facts = recorded(
            &r,
            cols.text_or_null("root")?,
            load,
            remote.map(Value::from).as_ref().or(kept),
            retry.map(|(fact, _)| fact.clone()),
        );
        // A legacy witness alone predates flip recording. It still proves the
        // run and time, but cannot support advice about missing passes.
        if saved_key.is_some()
            && saved_producer.is_some()
            && !self
                .notes
                .get(&identity)
                .is_some_and(|n| is_note(n) && n["key"] == key)
        {
            facts.insert("noEarlierPass", true);
        }
        out.insert("recorded", facts);
        if intact
            && let Some(loc) = out.get("location").and_then(SourceLocation::from_json)
            && r.errors
                .first()
                .and_then(|e| SourceLocation::from_json(&e["location"]))
                == Some(loc)
            && let Some(frame) = test_file_frame(&state.check, &r.errors)
        {
            out.insert("testFileFrame", frame);
        }
        Ok(true)
    }
}

fn producer(value: &Value) -> Option<(&str, i64)> {
    Some((
        value["runId"].as_str()?,
        crate::model::number(&value["recordedAt"])?,
    ))
}

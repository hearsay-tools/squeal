//! Registration only. The TypeScript status path has different frame and flip rules.
use super::*;
use crate::reads::{Cols, bad};
use crate::results::{result_row, select_results};
use crate::retries::record_file;
use rusqlite::{Row, Statement, types::ValueRef};
use squeal_keys::failure::failure_text;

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
    remotes: HashMap<(String, String), Value>,
    retries: HashMap<(String, String), Value>,
    remaining: usize,
}

fn charge(s: &Snapshot<'_>, left: &mut usize, row: &Row<'_>) -> Result<(), StoreError> {
    for i in 0..row.as_ref().column_count() {
        if let ValueRef::Text(bytes) | ValueRef::Blob(bytes) =
            row.get_ref(i).map_err(|e| s.error(e))?
        {
            *left = left
                .checked_sub(bytes.len())
                .ok_or_else(|| bad(s, "failure", "registration evidence too large"))?;
        }
    }
    Ok(())
}

impl<'a> ScratchFailures<'a> {
    pub fn new(
        s: &'a Snapshot<'a>,
        wt: &'a str,
        rules: &'a FingerprintRules,
    ) -> Result<Self, StoreError> {
        let mut remaining = 8 * 1024 * 1024;
        let keys = meta_key("failure-keys:", wt);
        let producers = meta_key("failure-producers:", wt);
        let mut stmt = s
            .connection()
            .prepare("SELECT value FROM meta WHERE key IN (?,?,?,?,?)")
            .map_err(|e| s.error(e))?;
        let mut rows = stmt
            .query([
                keys.as_str(),
                &producers,
                "failed-run-loads",
                "failed-run-remotes",
                "retries",
            ])
            .map_err(|e| s.error(e))?;
        while let Some(row) = rows.next().map_err(|e| s.error(e))? {
            charge(s, &mut remaining, row)?;
        }
        let index = |name| meta_map(s, name).map(|pairs| pairs.into_iter().collect());
        let mut remotes = HashMap::new();
        for (run, files) in meta_map(s, "failed-run-remotes")? {
            if let Value::Object(files) = files {
                for (file, remote) in files.iter() {
                    if let Some(file) = file.as_str()
                        && remote.as_js_str().is_some()
                    {
                        remotes.insert((run.clone(), file.to_owned()), remote.clone());
                    }
                }
            }
        }
        let mut retries = HashMap::new();
        for record in read_retries(s)? {
            if let Some(file) = record_file(&record)
                && let Some(key) = record["key"].as_str()
                && let Some(fact) = retry_fact(&[&record])
            {
                retries.insert((file, key.to_owned()), fact);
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
            exact: s.connection().prepare(&sql).map_err(|e| s.error(e))?,
            keys: index(&keys)?,
            producers: index(&producers)?,
            loads: index("failed-run-loads")?,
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
        let identity = state.check.identity();
        let (key, producer, remote) = match (&state.origin, &witness) {
            (Some(Origin::Own), Some(w)) if !w.key.is_empty() => (
                w.key.to_owned(),
                squeal_json::object! {"runId" => w.run, "recordedAt" => w.at},
                w.remote.map(Value::from),
            ),
            (Some(Origin::Inherited { .. } | Origin::Imported { .. }), None) => {
                let Some(key) = self
                    .keys
                    .get(&identity)
                    .and_then(Value::as_str)
                    .filter(|k| !k.is_empty())
                else {
                    return Ok(false);
                };
                let Some(p) = self.producers.get(&identity).filter(|p| is_producer(p)) else {
                    return Ok(false);
                };
                (key.to_owned(), p.clone(), None)
            }
            _ => return Ok(false),
        };
        let s = self.s;
        let mut rows = self.exact.query((id, &key)).map_err(|e| s.error(e))?;
        let Some(row) = rows.next().map_err(|e| s.error(e))? else {
            return Ok(false);
        };
        charge(s, &mut self.remaining, row)?;
        let cols = Cols { row, s };
        let r = result_row(&cols)?;
        if r.check != state.check
            || witness.as_ref().is_some_and(|w| r.recorded_at != w.at)
            || producing(
                self.wt,
                state,
                Some(&producer),
                Some(&key),
                std::slice::from_ref(&r),
                self.rules,
            )
            .is_none()
        {
            return Ok(false);
        }
        let file = state.check.test_file().id();
        let load = self.loads.get(&r.run_id).filter(|v| is_number(Some(v)));
        let kept = self.remotes.get(&(r.run_id.clone(), file.clone()));
        if remote.is_some() && kept.is_some() && remote.as_ref() != kept {
            return Err(bad(s, "remote", "conflicting producer evidence"));
        }
        let retry = self.retries.get(&(file, key)).cloned();
        // Scratch has no flip writer. No note does not prove no earlier pass.
        out.insert(
            "recorded",
            recorded(
                &r,
                cols.text_or_null("root")?,
                load,
                remote.as_ref().or(kept),
                retry,
            ),
        );
        let summary = out.get("summary").and_then(Value::as_js_str);
        if let Some(loc) = &state.location
            && r.errors
                .first()
                .and_then(|e| Location::from_json(&e["location"]))
                .as_ref()
                == Some(loc)
            && let Some(text) = failure_text(summary, &r.errors)
            && cols.text_or_null("text_id")?.as_deref() == Some(&text.id)
            && cols.text_or_null("errors")?.as_deref() == Some(&text.errors)
            && cols.text_or_null("text_summary")? == state.summary
            && let Some(frame) = test_file_frame(&state.check, &r.errors)
        {
            out.insert("testFileFrame", frame);
        }
        Ok(true)
    }
}

//! Resolve check-scoped facts at their recorded keys. Never use a peer's
//! current runner or infer a baseline from a transition's age.
use super::{Budget, Collected, attribution, changes, rows::js};
use crate::consumers::Pin;
use rusqlite::{Error, Result, Row, Transaction, params};
use squeal_hooks::news::{self, Flaky, PassedRetry, RetryReason, State};
use squeal_json::{JsString, Value};
use squeal_states::model;
use std::collections::HashMap;

pub(super) struct Context<'a> {
    wt: &'a str,
    registration: Option<changes::Registration>,
    runners: HashMap<String, String>,
    baseline: HashMap<String, JsString>,
    failure_keys: Value,
    flaky: Value,
    retries: Value,
}

impl<'a> Context<'a> {
    pub fn load(
        tx: &Transaction<'_>,
        pin: &'a Pin,
        mut read: Option<&mut Collected>,
        b: &mut Budget,
    ) -> Result<Self> {
        let wt = pin.key().identity().worktree_id.as_str();
        let registration = changes::registration(tx, pin, read.as_deref_mut(), b)?;
        let installed = changes::installed(tx, wt, b)?;
        if let Some(read) = read {
            read.installed = installed;
        }
        let mut runners = HashMap::new();
        let records = b.meta(tx, &format!("runners:{wt}"))?;
        for r in records.as_array().into_iter().flatten() {
            if let (Some(p), Some(name)) = (r["project"].as_str(), r["runner"].as_str()) {
                runners.insert(p.into(), name.into());
            }
        }
        let mut baseline = HashMap::new();
        let findings = b.meta(tx, &format!("state.baseline-findings.{wt}"))?;
        for entry in findings["entries"].as_array().into_iter().flatten() {
            let item = entry.as_js_str().ok_or(Error::InvalidQuery)?;
            let end = item
                .units()
                .enumerate()
                .filter(|(_, u)| *u == 0)
                .map(|(i, _)| i)
                .last()
                .ok_or(Error::InvalidQuery)?;
            let key = item.slice(0, end);
            let key = key.as_str().ok_or(Error::InvalidQuery)?;
            if baseline
                .insert(key.into(), item.slice(end + 1, item.len_utf16()))
                .is_some()
            {
                return Err(Error::InvalidQuery);
            }
        }
        Ok(Self {
            wt,
            registration,
            runners,
            baseline,
            failure_keys: b.meta(tx, &format!("failure-keys:{wt}"))?,
            flaky: b.meta(tx, "flaky-checks")?,
            retries: b.meta(tx, "retries")?,
        })
    }

    pub fn fill(
        &self,
        tx: &Transaction<'_>,
        r: &Row<'_>,
        check: &model::CheckId,
        failed: bool,
        mut state: Option<&mut State>,
        b: &mut Budget,
    ) -> Result<()> {
        let id: i64 = r.get(0)?;
        let present = state.is_some();
        let mut discarded = news::Evidence::default();
        let e = state
            .as_deref_mut()
            .map_or(&mut discarded, |s| &mut s.evidence);
        b.charge(self.wt.len())?;
        if present {
            e.worktree = self.wt.into();
        }
        e.origin = attribution::origin(tx, r, b)?;
        if let Some(path) = js(r, 11)? {
            e.location = Some(news::SourceLocation {
                path,
                line: r.get(12)?,
                column: r.get(13)?,
            });
        }
        if let Some(name) = self.runners.get(&check.project) {
            b.charge(name.len())?;
            if present {
                e.runner = Some(name.clone());
            }
        }
        if !failed && self.flaky.as_object().is_none_or(|o| o.is_empty()) {
            return Ok(());
        }
        let identity = check.identity();
        e.flaky = self.flaky.get(&identity).and_then(flaky);
        if let Some(note) = &e.flaky {
            let mut q = tx.prepare(
                "SELECT run_id,outcome FROM results WHERE check_id=? AND key=? AND worktree_id=?",
            )?;
            if let Some(row) = q.query(params![id, note.key, self.wt])?.next()? {
                b.row(row)?;
                let run = row.get_ref(0)?.as_str()?;
                e.current_run = Some(run.into());
                if row.get_ref(1)?.as_str()? == "pass" {
                    e.retry = passed_retry(&self.retries, check, &note.key, run);
                }
            }
        }
        if failed {
            if let Some(reg) = &self.registration {
                e.before = Some(attribution::before(tx, reg, check, id, b)?);
                e.closure = attribution::closure(tx, self.wt, check, b)?;
            }
            e.recent = attribution::recent(tx, id, b)?;
            // Own scratch frames require the exact verified run in proof::verify.
            // A key-only lookup would also charge a second copy of its errors.
            if !matches!(e.origin, news::Origin::Own)
                && let Some(key) = self.failure_keys.get(&identity).and_then(Value::as_str)
            {
                e.frame = attribution::frame(tx, id, check, key, None, b)?;
            }
            if let Some(s) = state {
                s.baseline = self.baseline.get(&identity).cloned();
            }
        }
        Ok(())
    }
}

fn flaky(note: &Value) -> Option<Flaky> {
    let recovered = match (note["from"].as_str()?, note["to"].as_str()?) {
        ("fail", "pass") => true,
        ("pass", "fail") => false,
        _ => return None,
    };
    note["fromWorktreeId"].as_js_str()?;
    note["toWorktreeId"].as_js_str()?;
    if !matches!(note["at"], Value::Real(_) | Value::Int(_))
        || note.get("failure").is_some_and(|v| v.as_js_str().is_none())
    {
        return None;
    }
    Some(Flaky {
        key: note["key"].as_str()?.into(),
        recovered,
        no_earlier_pass: note["noEarlierPass"].as_bool() == Some(true),
    })
}

fn passed_retry(
    records: &Value,
    check: &model::CheckId,
    key: &str,
    run: &str,
) -> Option<PassedRetry> {
    records.as_array()?.iter().rev().find_map(|r| {
        let file = &r["testFile"];
        if file["project"] != check.project.as_str()
            || file["path"] != check.test_path.as_str()
            || r["key"] != key
            || r["end"]["outcome"] != "passed"
            || r["end"]["runId"] != run
            || r["noResult"].as_bool() == Some(true)
            || !matches!(r["askedAt"], Value::Int(_) | Value::Real(_))
            || !matches!(
                r.get("claim"),
                Some(Value::Object(_) | Value::Array(_) | Value::Null)
            )
        {
            return None;
        }
        for field in ["session", "id", "askedIn"] {
            r[field].as_js_str()?;
        }
        Some(PassedRetry {
            key: key.into(),
            run: run.into(),
            reason: RetryReason::decode(&r["reason"], "reason").ok()?,
        })
    })
}

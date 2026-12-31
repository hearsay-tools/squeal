//! Delivery attribution (src/core/delivery/attribution.ts). Results are
//! shared. Registration, failure and retry lookups have different keys.
use super::{Budget, asks::Asks, budget::Rows, changes::Registration, rows::js};
use rusqlite::{Error, Result, Row, params};
use squeal_engine::outcomes::{Check, Provenance};
use squeal_hooks::news::{
    BeforeEdits, Closure, Frame, Origin, RecentResult, SourceLocation, TestFileFrame,
};
use squeal_json::{JsString, Value, parse};
use squeal_states::model::{CheckId, Kind, TestFileRef};
use squeal_text::js;
use std::{cell::RefCell, collections::HashMap};

fn json(r: &Row<'_>, i: usize) -> Result<Value> {
    parse(r.get_ref(i)?.as_str()?).map_err(|_| Error::InvalidQuery)
}

/// The root of a peer or the label of an import, read once and charged to each
/// fact that names it: 45,000 of them on a large store.
#[derive(Default)]
pub(super) struct Origins(RefCell<HashMap<String, (Option<JsString>, Rows)>>);

impl Origins {
    fn text(
        &self,
        id: &str,
        b: &mut Budget,
        read: impl FnOnce(&mut Budget) -> Result<Option<JsString>>,
    ) -> Result<Option<JsString>> {
        let mut known = self.0.borrow_mut();
        if let Some((text, rows)) = known.get(id) {
            rows.replay(b)?;
            return Ok(text.clone());
        }
        let (text, rows) = b.record(read)?;
        known.insert(id.into(), (text.clone(), rows));
        Ok(text)
    }
}

pub(super) fn origin(
    asks: &mut Asks<'_>,
    origins: &Origins,
    r: &super::records::Fact,
    b: &mut Budget,
) -> Result<Origin> {
    let wt = r.source.clone();
    let commit = r.commit.clone();
    match r.origin.as_deref() {
        Some("inherited") => {
            let wt = wt.ok_or(Error::InvalidQuery)?;
            let root = origins.text(&wt, b, |b| {
                let q = asks.ask("SELECT root FROM worktrees WHERE id=?")?;
                let mut rows = q.query([&wt])?;
                let Some(row) = rows.next()? else {
                    return Ok(None);
                };
                b.row(row)?;
                js(row, 0)
            })?;
            Ok(Origin::Inherited {
                worktree: wt.into(),
                root,
                commit,
            })
        }
        None if let Some(import) = wt.as_deref().filter(|w| w.starts_with("import:")) => {
            let id = &import["import:".len()..];
            let source = origins.text(import, b, |b| {
                let q = asks.ask("SELECT header FROM imports WHERE id=?")?;
                let mut rows = q.query([id])?;
                let Some(row) = rows.next()? else {
                    return Ok(None);
                };
                b.row(row)?;
                Ok(Some(label(&json(row, 0)?)))
            })?;
            Ok(Origin::Imported {
                id: id.into(),
                source,
                commit,
            })
        }
        _ => Ok(Origin::Own),
    }
}

fn label(header: &Value) -> JsString {
    let at = header["commit"]
        .as_js_str()
        .map_or_else(|| "an unborn commit".into(), |s| s.slice(0, 8));
    let source = &header["source"];
    if source["kind"] == "local" {
        return js!["local export at ", at];
    }
    let field = |key: &str, fallback: &str| match &source[key] {
        Value::Null => JsString::from(fallback),
        v => v
            .as_js_str()
            .cloned()
            .unwrap_or_else(|| squeal_json::to_string(v).into()),
    };
    js![
        "CI run ",
        field("runId", "?"),
        " on ",
        field("repository", "an unnamed repository"),
        " at ",
        at
    ]
}

pub(super) fn before(
    asks: &mut Asks<'_>,
    reg: &Registration,
    check: &CheckId,
    id: i64,
    b: &mut Budget,
) -> Result<BeforeEdits> {
    if let Some(key) = reg
        .keys
        .get(&check.test_file().id())
        .and_then(Value::as_str)
    {
        let q = asks.ask(
            "SELECT r.outcome,r.worktree_id,w.root,r.commit_sha FROM results r
            LEFT JOIN worktrees w ON w.id=r.worktree_id WHERE r.check_id=? AND r.key=?",
        )?;
        if let Some(r) = q.query(params![id, key])?.next()? {
            b.row(r)?;
            match r.get_ref(0)?.as_str()? {
                "pass" => return Ok(BeforeEdits::Passed),
                "fail" => {
                    return Ok(BeforeEdits::Failed {
                        worktree: r.get_ref(1)?.as_str()?.into(),
                        root: js(r, 2)?,
                        commit: js(r, 3)?,
                    });
                }
                _ => (),
            }
        }
    }
    if let Some(c) = &reg.commit {
        b.charge(c.len_utf16() * 2)?;
    }
    Ok(BeforeEdits::Missing {
        commit: reg.commit.clone(),
    })
}

pub(super) fn closure(
    asks: &mut Asks<'_>,
    wt: &str,
    check: &CheckId,
    b: &mut Budget,
) -> Result<Option<Closure>> {
    let q = asks.ask(
        "SELECT t.closure_paths,t.updated_by,k.key FROM test_files t
        LEFT JOIN main.test_file_keys k ON k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path
        WHERE t.project=? AND t.path=?",
    )?;
    let mut rows = q.query(params![check.project, check.test_path])?;
    let Some(r) = rows.next()? else {
        return Ok(None);
    };
    b.walk(r)?;
    let peer_key = if r.get_ref(1)?.as_str()? == wt {
        None
    } else {
        Some(r.get(2)?)
    };
    let paths = json(r, 0)?
        .as_array()
        .ok_or(Error::InvalidQuery)?
        .iter()
        .map(|p| p.as_js_str().cloned().ok_or(Error::InvalidQuery))
        .collect::<Result<_>>()?;
    Ok(Some(Closure { paths, peer_key }))
}

pub(super) fn recent(asks: &mut Asks<'_>, id: i64, b: &mut Budget) -> Result<Vec<RecentResult>> {
    let q = asks.ask(
        "SELECT r.worktree_id,r.outcome,f.errors FROM results r
        LEFT JOIN failure_texts f ON f.id=r.failure_id WHERE r.check_id=?
        ORDER BY r.recorded_at DESC,r.rowid DESC LIMIT 50",
    )?;
    let mut rows = q.query([id])?;
    let mut results = vec![];
    while let Some(r) = rows.next()? {
        b.row(r)?;
        let load = if matches!(r.get_ref(2)?, rusqlite::types::ValueRef::Null) {
            None
        } else {
            json(r, 2)?
                .as_array()
                .ok_or(Error::InvalidQuery)?
                .iter()
                .find_map(|e| match e["loadAverage"] {
                    Value::Int(n) => Some(n as f64),
                    Value::Real(n) => Some(n),
                    _ => None,
                })
        };
        results.push(RecentResult {
            worktree: r.get_ref(0)?.as_str()?.into(),
            failed: r.get_ref(1)?.as_str()? == "fail",
            load,
        });
    }
    Ok(results)
}

pub(super) fn witnessed_frame(
    asks: &mut Asks<'_>,
    id: i64,
    file: &TestFileRef,
    check: &Check,
    key: &str,
    producer: &Provenance,
    b: &mut Budget,
) -> Result<Option<Frame>> {
    let (kind, full_name) = match check {
        Check::Setup => return Err(Error::InvalidQuery),
        Check::File => (Kind::File, None),
        Check::Test(n) => (
            Kind::Test,
            Some(n.as_str().ok_or(Error::InvalidQuery)?.into()),
        ),
    };
    let check = CheckId {
        kind,
        full_name,
        project: file.project.clone(),
        test_path: file.path.clone(),
    };
    frame(asks, id, &check, key, Some(producer), b)
}

pub(super) fn frame(
    asks: &mut Asks<'_>,
    id: i64,
    check: &CheckId,
    key: &str,
    producer: Option<&Provenance>,
    b: &mut Budget,
) -> Result<Option<Frame>> {
    let q = asks.ask(
        "SELECT f.errors,r.worktree_id,r.run_id FROM results r JOIN failure_texts f ON f.id=r.failure_id
        WHERE r.check_id=? AND r.key=? AND r.outcome='fail'",
    )?;
    let mut rows = q.query(params![id, key])?;
    let Some(r) = rows.next()? else {
        return Ok(None);
    };
    b.row(r)?;
    if let Some(run) = producer
        && (r.get_ref(1)?.as_str()? != run.worktree || r.get_ref(2)?.as_str()? != run.run_id)
    {
        return Ok(None);
    }
    let errors = json(r, 0)?;
    let Some(frame) =
        squeal_states::test_file_frame(check, errors.as_array().ok_or(Error::InvalidQuery)?)
    else {
        return Ok(None);
    };
    let thrown = SourceLocation::decode(&errors[0]["location"], "location")
        .map_err(|_| Error::InvalidQuery)?;
    let caller = TestFileFrame::decode(&frame, "caller").map_err(|_| Error::InvalidQuery)?;
    Ok(Some(Frame { thrown, caller }))
}

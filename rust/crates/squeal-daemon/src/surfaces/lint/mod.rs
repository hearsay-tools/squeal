//! Spec 017 D8. Transition ids, not hook clocks, delimit the held report.
mod changes;
mod facts;
pub(super) mod stop;

use super::{
    Boundary, Budget, Patch, Read, RegistrationLine, Seed, Side, Target, list,
    patch::{Record, View},
    plural,
};
use crate::{
    scratch::Scratch,
    writer::{Job, Priority, snapshot},
};
use facts::Facts;
use rusqlite::{Connection, Error, Result};
use squeal_json::{JsString, Value, array, object, parse, to_string};
use std::{collections::BTreeMap, io};

#[derive(Default)]
pub struct Lint {
    pub lines: Vec<JsString>,
    /// Additional title words when no lint change is counted.
    pub side_notes: Vec<JsString>,
    pub changes: usize,
    /// All untold failures in delivery order, including beyond the five displayed.
    pub untold: Vec<LintCheck>,
    /// Independent of the told view. Only current failures in own revisions.
    pub blocking: Vec<LintCheck>,
    pub patch: Option<Patch>,
}

#[derive(Clone)]
pub struct LintCheck {
    pub path: String,
    pub tool: String,
    pub findings: Option<usize>,
    pub revision: i64,
}

#[derive(Default, Clone, PartialEq, Eq)]
struct Mark {
    transition: i64,
    keying: i64,
    deferred: BTreeMap<JsString, i64>,
    failures: i64,
    offs: i64,
}
fn name(path: &str, tool: &str) -> JsString {
    if tool == "eslint" {
        path.into()
    } else {
        format!("{path}\0{tool}").into()
    }
}
impl Mark {
    fn decode(raw: &str) -> Result<Self> {
        let v = parse(raw).map_err(|_| Error::InvalidQuery)?;
        let mut deferred = BTreeMap::new();
        for pair in v["deferred"].as_array().ok_or(Error::InvalidQuery)? {
            let path = pair[0].as_str().ok_or(Error::InvalidQuery)?;
            deferred.insert(
                name(path, pair[2].as_str().unwrap_or("eslint")),
                pair[1].as_i64().ok_or(Error::InvalidQuery)?,
            );
        }
        Ok(Self {
            transition: v["transition"].as_i64().ok_or(Error::InvalidQuery)?,
            keying: v["keying"].as_i64().ok_or(Error::InvalidQuery)?,
            deferred,
            failures: v["failures"].as_i64().unwrap_or(0),
            offs: v["offs"].as_i64().unwrap_or(0),
        })
    }
    fn encode(&self) -> String {
        let deferred = self
            .deferred
            .iter()
            .map(|(key, &id)| {
                let s = key.as_str().expect("SQLite text");
                match s.split_once('\0') {
                    Some((p, t)) => array![p, id, t],
                    None => array![s, id],
                }
            })
            .collect::<Vec<_>>();
        to_string(&object! {
            "transition" => self.transition,
            "keying" => self.keying,
            "deferred" => deferred,
            "failures" => self.failures,
            "offs" => self.offs,
        })
    }
}

fn failures(db: &Connection, wt: &str, at: i64, budget: &mut Budget) -> Result<Record> {
    let mut record = Record::default();
    let mut stmt = db.prepare(
        "SELECT check_id,judged_fingerprint FROM states
         WHERE worktree_id=? AND judged_outcome='fail' ORDER BY check_id",
    )?;
    let mut rows = stmt.query([wt])?;
    while let Some(row) = rows.next()? {
        budget.row(row)?;
        record.views.insert(
            (row.get(0)?, String::new()),
            View {
                threshold: None,
                fingerprint: row.get(1)?,
                told: "count".into(),
                at,
            },
        );
    }
    Ok(record)
}

pub fn seed_lint(target: Target, at: i64, command: String) -> Job<String> {
    seed_lint_with(target, at, move |line| line.render(&command))
}

pub(crate) fn seed_lint_with<T>(
    target: Target,
    at: i64,
    finish: impl Fn(RegistrationLine) -> T + Send + 'static,
) -> Job<T> {
    Job::new(
        target.consumer.worktree_id.clone(),
        Priority::Edit,
        move |db| {
            let (seed, _) = plan(
                db,
                &target.consumer.worktree_id,
                at,
                &mut Budget::ordinary(),
            )?;
            seed.apply(db, Side::Lint, &target)?;
            Ok(finish(seed.line))
        },
    )
}

pub(super) fn plan(db: &Connection, wt: &str, at: i64, budget: &mut Budget) -> Result<(Seed, i64)> {
    let f = Facts::read(db, wt, at, None, budget)?;
    let mut record = failures(db, wt, at, budget)?;
    record.marks.insert("lint-told", f.mark.encode());
    Ok((
        Seed {
            record,
            line: f.registration(),
            awaited: false,
        },
        f.cut,
    ))
}

pub(crate) fn open_files(
    scratch: &Scratch,
    wt: &str,
    visit: impl FnMut(&str, &str) -> Result<()>,
) -> io::Result<()> {
    snapshot(scratch, Side::Lint.store(), |db| {
        stop::open(db, wt, &mut Budget::ordinary(), visit)
    })
}

pub fn prepare_lint(scratch: &Scratch, read: Read<'_>) -> io::Result<Lint> {
    if matches!(read.boundary, Boundary::Waiter) {
        return Ok(Lint::default());
    }
    snapshot(scratch, Side::Lint.store(), |db| step(db, read))
}

fn step(db: &Connection, read: Read<'_>) -> Result<Lint> {
    let wt = &read.target.consumer.worktree_id;
    let mut patch = Patch::read(db, Side::Lint, read.target)?;
    let old = Mark::decode(patch.prior_mark())?;
    let mut f = Facts::read(db, wt, read.at, Some(old.keying), &mut Budget::ordinary())?;
    let mut out = Lint {
        blocking: stop::blocking(db, read, f.cut)?,
        ..Lint::default()
    };
    let entries = changes::plan(db, read, &old, &mut f, &mut patch)?;
    let reasons = f.notices(&old, &mut out.side_notes);
    let due = f.complete && f.mark.keying > old.keying;
    if due {
        let clean = f.failing == 0 && f.stale == 0;
        let failed = !patch.prior.views.is_empty();
        if clean
            && failed
            && entries.is_empty()
            && reasons.is_empty()
            && matches!(read.boundary, Boundary::Stop { ride: false })
        {
            return Ok(out);
        }
        if !clean || failed {
            out.side_notes.insert(
                0,
                if f.config {
                    "lint config changed"
                } else {
                    "lint summary"
                }
                .into(),
            );
            out.lines.push(f.summary(read.command).into());
        }
        patch.next = failures(db, wt, read.at, &mut Budget::ordinary())?;
        f.mark.deferred.clear();
    } else {
        f.mark.keying = old.keying;
    }
    out.changes = entries.len();
    if out.changes > 0 {
        out.side_notes.clear();
    }
    for (i, e) in entries.into_iter().enumerate() {
        if i < 5 {
            out.lines.push(e.line());
            if let Some(v) = patch.next.views.get_mut(&(e.id, String::new())) {
                v.told = "full".into();
            }
        }
        if e.rank == 0 {
            out.untold.push(e.check);
        }
    }
    if out.changes > 5 {
        out.lines.push(
            format!(
                "and {} more lint change{}; {} lint --changed lists them.",
                out.changes - 5,
                if out.changes == 6 { "" } else { "s" },
                read.command
            )
            .into(),
        );
    }
    out.lines.extend(reasons.into_iter().map(JsString::from));
    patch.next.marks.insert("lint-told", f.mark.encode());
    out.patch = patch.changed();
    Ok(out)
}

//! Spec 015 D6-D7. Seed by count, compare judged states, and keep Stop's
//! policy decision separate from admission of the delivery itself.
mod coverage;
mod delta;
pub(super) use delta::{Crossing, reason};
mod files;
mod render;
mod summary;

use super::{
    Budget, Patch, Read, RegistrationLine, Seed, Side, Target, json, list,
    patch::{Record, View},
    plural,
};
use crate::{
    scratch::Scratch,
    writer::{Job, Priority, snapshot},
};
use rusqlite::{Connection, OptionalExtension, Result, params};
use squeal_json::{Value, number, parse, to_string};
use squeal_store::repos::Consumer;
use std::{collections::HashMap, io};

#[derive(Clone, Copy, PartialEq)]
pub struct Complexity {
    pub threshold: i64,
    pub max_file_bytes: i64,
}

/// Only borrowed, already captured facts here, never a main-store callback.
#[derive(Default)]
pub struct Alongside<'a> {
    pub lint_news: bool,
    pub test_entries: bool,
    pub loaders: Option<&'a HashMap<String, usize>>,
}

#[derive(Default)]
pub struct Code {
    pub lines: Vec<String>,
    pub title: Option<String>,
    /// Additional title words when no function change is counted.
    pub side_notes: Vec<squeal_json::JsString>,
    pub changes: usize,
    pub standing: Option<String>,
    pub blocking: Option<String>,
    pub patch: Option<Patch>,
}

struct State {
    id: i64,
    path: String,
    name: String,
    occurrence: i64,
    measure: String,
    outcome: Option<String>,
    value: Option<f64>,
    threshold: Option<f64>,
    edit: Option<i64>,
    edited_at: Option<i64>,
    kind: Option<String>,
    to: Option<String>,
    revision: i64,
    at: i64,
}
impl State {
    fn slot(&self) -> (i64, String) {
        (self.id, self.measure.clone())
    }
    fn failing(&self) -> bool {
        self.outcome.as_deref() == Some("fail")
    }
    fn view(&self, at: i64) -> View {
        View {
            threshold: self.threshold,
            fingerprint: None,
            told: "count".into(),
            at,
        }
    }
    fn name_at(&self, line: Option<i64>) -> String {
        let mut name = self.name.clone();
        if self.occurrence > 0 {
            name.push_str(&format!(" (occurrence {})", self.occurrence + 1));
        }
        let tail = line.map(|n| format!(":{n}")).unwrap_or_default();
        format!("{name} ({}{tail})", self.path)
    }
}

struct Data<'a> {
    db: &'a Connection,
    wt: &'a str,
    states: Vec<State>,
    children: bool,
    recount: Value,
    crap: Value,
    change: Value,
}
impl<'a> Data<'a> {
    fn load(db: &'a Connection, c: &'a Consumer, budget: &mut Budget) -> Result<Self> {
        let wt = &c.worktree_id;
        let summary = budget.json(db, &format!("coverage:{wt}"))?;
        let covered = summary["v"] == 1
            && summary["since"].as_i64().is_some()
            && summary["files"].as_object().is_some();
        // Never scan every passing state. Include old failures with no state
        // to distinguish a removal from a pending or unknown judgement.
        let mut stmt = db.prepare(
            "WITH wanted(id,m) AS (
            SELECT check_id,measure FROM states INDEXED BY states_failing WHERE worktree_id=?1 AND outcome='fail'
            UNION SELECT check_id,measure FROM views WHERE worktree_id=?1 AND session_id=?2 AND agent_id=?3 AND outcome='fail')
            SELECT c.id,c.path,c.qualified_name,c.occurrence,w.m,s.outcome,s.value,s.threshold,s.edited_revision,s.edited_at,
                   t.kind,t.to_outcome,coalesce(t.revision,0),coalesce(t.at,0)
            FROM wanted w JOIN checks c ON c.id=w.id
            LEFT JOIN states s ON s.worktree_id=?1 AND s.check_id=w.id AND s.measure=w.m
            LEFT JOIN transitions t ON t.id=(SELECT id FROM transitions
                WHERE worktree_id=?1 AND check_id=w.id AND measure=w.m ORDER BY id DESC LIMIT 1)
            WHERE w.m='complexity' OR (?4 AND w.m IN ('crap','uncovered'))
            ORDER BY CASE WHEN s.outcome='fail' THEN CASE w.m WHEN 'complexity' THEN 0 WHEN 'crap' THEN 1 ELSE 2 END ELSE 3 END,
                     c.path,c.qualified_name,c.occurrence,w.m")?;
        let states = stmt
            .query_map(params![wt, c.session_id, c.agent_id, covered], |r| {
                budget.row(r)?;
                Ok(State {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    name: r.get(2)?,
                    occurrence: r.get(3)?,
                    measure: r.get(4)?,
                    outcome: r.get(5)?,
                    value: r.get(6)?,
                    threshold: r.get(7)?,
                    edit: r.get(8)?,
                    edited_at: r.get(9)?,
                    kind: r.get(10)?,
                    to: r.get(11)?,
                    revision: r.get(12)?,
                    at: r.get(13)?,
                })
            })?
            .collect::<Result<_>>()?;
        Ok(Self {
            db,
            wt,
            states,
            children: summary["children"].as_bool() == Some(true),
            recount: budget.json(db, &format!("recount:{wt}"))?,
            crap: budget.json(db, &format!("crapRecount:{wt}"))?,
            change: budget.json(db, &format!("coverageChange:{wt}"))?,
        })
    }
    fn count(&self, m: &str) -> usize {
        self.states
            .iter()
            .filter(|s| s.failing() && s.measure == m)
            .count()
    }
    fn seed(&self, next: &mut Record, at: i64) {
        next.views = self
            .states
            .iter()
            .filter(|s| s.failing())
            .map(|s| (s.slot(), s.view(at)))
            .collect();
        next.marks.insert("seeded", at.to_string());
    }
    fn counted(&self, s: &State) -> Result<Value> {
        self.counted_with(s, &mut Budget::ordinary())
    }
    fn counted_with(&self, s: &State, budget: &mut Budget) -> Result<Value> {
        let raw: Option<String> = self
            .db
            .query_row(
                "SELECT c.functions,f.path FROM files f JOIN counts c USING(blob,language,counter_version)
             WHERE f.worktree_id=? AND f.path=?",
                (self.wt, &s.path),
                |r| {
                    budget.row(r)?;
                    r.get(0)
                },
            )
            .optional()?;
        let Some(raw) = raw else {
            return Ok(Value::Null);
        };
        let value = parse(&raw).map_err(|_| rusqlite::Error::InvalidQuery)?;
        Ok(value
            .as_array()
            .ok_or(rusqlite::Error::InvalidQuery)?
            .iter()
            .find(|f| f["qualifiedName"] == s.name.as_str() && f["occurrence"] == s.occurrence)
            .cloned()
            .unwrap_or(Value::Null))
    }
}

pub fn seed_code(
    target: Target,
    at: i64,
    policy: Complexity,
    command: String,
    not_measured: Vec<String>,
) -> Job<String> {
    seed_code_with(target, at, policy, not_measured, move |line| {
        line.render(&command)
    })
}

pub(crate) fn seed_code_with<T>(
    target: Target,
    at: i64,
    policy: Complexity,
    not_measured: Vec<String>,
    finish: impl Fn(RegistrationLine) -> T + Send + 'static,
) -> Job<T> {
    Job::new(
        target.consumer.worktree_id.clone(),
        Priority::Edit,
        move |db| {
            let (seed, _) = plan(
                db,
                &target.consumer,
                at,
                policy,
                &not_measured,
                &mut Budget::ordinary(),
            )?;
            seed.apply(db, Side::Code, &target)?;
            Ok(finish(seed.line))
        },
    )
}

pub(super) fn plan(
    db: &Connection,
    consumer: &Consumer,
    at: i64,
    policy: Complexity,
    not_measured: &[String],
    budget: &mut Budget,
) -> Result<(Seed, Vec<Crossing>)> {
    let data = Data::load(db, consumer, budget)?;
    let mut record = Record::default();
    data.seed(&mut record, at.max(data.recount_at()));
    let (mut line, awaited) = data.registration(policy, budget)?;
    if let Some((last, rest)) = not_measured.split_last() {
        let names = if rest.is_empty() {
            last.clone()
        } else {
            format!("{} or {last}", rest.join(", "))
        };
        line.after.as_mut().unwrap_or(&mut line.before).push_str(&format!(" Coverage comes from Vitest, node:test and Jest runs only; functions that only {names} tests run read not measured."));
    }
    let crossings = if budget.bounded() {
        data.crossings(None, budget)?
    } else {
        Vec::new()
    };
    Ok((
        Seed {
            record,
            line,
            awaited,
        },
        crossings,
    ))
}

pub fn prepare_code(
    scratch: &Scratch,
    read: Read<'_>,
    policy: Complexity,
    other: Alongside<'_>,
) -> io::Result<Code> {
    let changes = read.boundary.admits_code(other.lint_news);
    if !changes && !read.blocking && !other.test_entries {
        return Ok(Code::default());
    }
    snapshot(scratch, Side::Code.store(), |db| {
        let mut patch = Patch::read(db, Side::Code, read.target)?;
        let data = Data::load(db, &read.target.consumer, &mut Budget::ordinary())?;
        let mut out = Code {
            blocking: data.blocking(read, policy)?,
            ..Code::default()
        };
        if changes {
            let seeded = patch
                .prior_mark()
                .parse()
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            if !data.summaries(read, seeded, &mut patch.next, &mut out) {
                let entries = data.delta(read, seeded, &mut patch.next)?;
                data.render(
                    &entries,
                    read.command,
                    other.loaders,
                    &mut patch.next,
                    &mut out,
                )?;
            }
            data.too_big(read, policy, &mut patch.next, &mut out)?;
        }
        if other.test_entries {
            out.standing = data.standing(read, policy, &mut patch.next)?;
        }
        out.patch = patch.changed();
        Ok(out)
    })
}

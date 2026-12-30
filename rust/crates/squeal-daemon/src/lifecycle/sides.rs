use super::{Forget, Owner, Registered, timely};
use crate::{
    consumers::{Key, Pin, Slot},
    hook_read::Moved,
    socket::Refusal,
    surfaces::{self, Complexity, Guarded, RegistrationLine, Side, StopSides, Target},
    writer::{self, Job, Priority},
};
use rusqlite::{Error, Result as Sql, Transaction};
use squeal_json::{Value, array, parse, to_string};
use squeal_store::StoreKind;
use std::{sync::atomic::Ordering, time::Instant};

pub struct Sides {
    pub code: Option<Complexity>,
    pub not_measured: Vec<String>,
    pub lint: bool,
}

#[derive(PartialEq)]
pub struct Lines {
    pub code: Option<String>,
    pub lint: Option<String>,
    pub(crate) code_in_progress: bool,
    pub(crate) lint_in_progress: bool,
}

// Only a deterministic rejection from pure answer construction. The Seed
// and first_stop callbacks carry Sql<T>, so give this its own error type:
// never interpret a failed query, guard or arbitrary admission as a refusal.
#[derive(Debug)]
struct RefusedAnswer;

impl std::fmt::Display for RefusedAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("first Stop answer refused")
    }
}
impl std::error::Error for RefusedAnswer {}

impl Lines {
    pub(crate) fn refused_answer() -> Error {
        Error::ToSqlConversionFailure(Box::new(RefusedAnswer))
    }
}

const MAX_RECORD: usize = 64 * 1024;
fn key(pin: &Pin) -> String {
    lines_key(&pin.generation().0)
}
pub(crate) fn lines_key(generation: &str) -> String {
    format!("dev.lifecycle-lines:{generation}")
}

fn target(pin: &Pin) -> Target {
    Target {
        consumer: pin.key().identity().clone(),
        generation: pin.generation().clone(),
    }
}

fn encode(line: RegistrationLine) -> Value {
    array![
        line.before,
        line.after.map_or(Value::Null, Value::from),
        line.in_progress
    ]
}

fn render(value: &Value, command: &str) -> Sql<(Option<String>, bool)> {
    if matches!(value, Value::Null) {
        return Ok((None, false));
    }
    let Some([before, after, in_progress]) = value.as_array().map(Vec::as_slice) else {
        return Err(Error::InvalidQuery);
    };
    let line = RegistrationLine {
        in_progress: in_progress.as_bool().ok_or(Error::InvalidQuery)?,
        before: before.as_str().ok_or(Error::InvalidQuery)?.into(),
        after: match after {
            Value::Null => None,
            _ => Some(after.as_str().ok_or(Error::InvalidQuery)?.into()),
        },
    };
    let in_progress = line.in_progress;
    Ok((Some(line.render(command)), in_progress))
}

/// Load alongside the original header. A missing row is not a disabled side.
pub fn lines(tx: &Transaction<'_>, pin: &Pin, command: &str) -> Sql<Lines> {
    if !pin.current(tx)? {
        return Err(Error::QueryReturnedNoRows);
    }
    let raw: String = tx.query_row(
        "SELECT value FROM meta WHERE key=? AND length(CAST(value AS BLOB))<=?",
        (key(pin), MAX_RECORD as i64),
        |r| r.get(0),
    )?;
    decode(&raw, command)
}

fn decode(raw: &str, command: &str) -> Sql<Lines> {
    let value = parse(raw).map_err(|_| Error::InvalidQuery)?;
    let Some([code, lint]) = value.as_array().map(Vec::as_slice) else {
        return Err(Error::InvalidQuery);
    };
    let (code, code_in_progress) = render(code, command)?;
    let (lint, lint_in_progress) = render(lint, command)?;
    Ok(Lines {
        code,
        lint,
        code_in_progress,
        lint_in_progress,
    })
}

pub(super) fn forget(tx: &Transaction<'_>, pin: &Pin, header: Forget) -> Sql<()> {
    forget_lines(tx, pin)?;
    header(tx, pin)
}

/// In the same transaction as a successful guarded debt clear, or retirement.
pub fn forget_lines(tx: &Transaction<'_>, pin: &Pin) -> Sql<()> {
    tx.execute("DELETE FROM meta WHERE key=?", [key(pin)])?;
    Ok(())
}

impl Owner {
    fn clear(&self, side: Side, pin: &Pin, end: Instant) -> Result<(), Refusal> {
        let writer = match side {
            Side::Code => &self.code,
            Side::Lint => &self.lint,
        };
        // False means no stamp for this exact generation. Never erase a successor.
        self.submit(writer, surfaces::cleanup(side, target(pin)), end)?;
        Ok(())
    }

    pub(super) fn cleanup(&self, pins: &[Pin], end: Instant) -> Result<(), Refusal> {
        // The main departure already committed. A malformed side row must
        // not strand the other side or the remaining linked consumers.
        let mut result = Ok(());
        for pin in pins {
            for side in [Side::Code, Side::Lint] {
                result = result.and(self.clear(side, pin, end));
            }
        }
        result
    }

    pub(super) fn seed_sides(
        &self,
        pin: &Pin,
        old: Option<&Pin>,
        policy: Sides,
        end: Instant,
    ) -> Result<(), Refusal> {
        let at = pin.registered_at();
        let code = if let Some(complexity) = policy.code {
            encode(self.persist(
                &self.code,
                surfaces::seed_code(target(pin), at, complexity, policy.not_measured),
                end,
            )?)
        } else {
            if let Some(old) = old {
                self.clear(Side::Code, old, end)?;
            }
            Value::Null
        };
        let lint = if policy.lint {
            self.persist(
                &self.lint,
                surfaces::seed_lint_with(target(pin), at, encode),
                end,
            )?
        } else {
            if let Some(old) = old {
                self.clear(Side::Lint, old, end)?;
            }
            Value::Null
        };
        let raw = to_string(&array![code, lint]);
        if raw.len() > MAX_RECORD {
            return Err(Refusal::TooLarge);
        }
        self.save_lines(pin, raw, false, end)
    }

    fn save_lines(
        &self,
        pin: &Pin,
        raw: String,
        finish_stop: bool,
        end: Instant,
    ) -> Result<(), Refusal> {
        let pin = pin.clone();
        let save = Job::new(
            pin.key().identity().worktree_id.clone(),
            Priority::Edit,
            move |tx| {
                // Clear only our exact marker. The current-pin check and
                // lines insert below roll this deletion back on failure.
                if finish_stop
                    && tx.execute(
                        "DELETE FROM meta WHERE key=? AND value='1'",
                        [pin.unfinished_stop()],
                    )? != 1
                {
                    return Err(Error::InvalidQuery);
                }
                if !pin.current(tx)? {
                    return Err(Error::QueryReturnedNoRows);
                }
                tx.execute(
                    "INSERT INTO meta(key,value) VALUES (?,?)",
                    (key(&pin), &raw),
                )?;
                Ok(())
            },
        )
        .declared(writer::Effect::no_result);
        self.persist(&self.main, save, end)
    }
}

impl Owner {
    /// Inside `exclusive`, after root validation, missing-main check and drain.
    /// Retain the same exclusion until the committed registration is bound.
    pub fn plan_stop_sides(
        &self,
        key: &Key,
        at: i64,
        policy: Sides,
        end: Instant,
    ) -> Result<StopSides<'_>, Refusal> {
        let c = key.identity();
        timely(end)?;
        if !self.busy.load(Ordering::Acquire)
            || c.agent_id != "main"
            || !(0..=squeal_json::MAX_SAFE_INTEGER).contains(&at)
        {
            return Err(Refusal::Invalid);
        }
        if c.worktree_id.len().saturating_add(c.session_id.len()) > MAX_RECORD
            || (policy.code.is_some()
                && policy
                    .not_measured
                    .iter()
                    .try_fold(MAX_RECORD, |left, s| {
                        left.checked_sub(s.len().saturating_add(2))
                    })
                    .is_none())
        {
            return Err(Refusal::TooLarge);
        }
        let absence = writer::snapshot(&self.scratch, StoreKind::Main, |tx| key.absence(tx))
            .map_err(|_| Refusal::Failed)?
            .ok_or(Refusal::Conflict)?;
        timely(end)?;
        let code = Guarded::read(&self.scratch, Side::Code, c, at, &policy)?;
        timely(end)?;
        let lint = Guarded::read(&self.scratch, Side::Lint, c, at, &policy)?;
        let encoded = |plan: &Option<Guarded>| {
            plan.as_ref()
                .map_or(Value::Null, |p| encode(p.line().clone()))
        };
        let lines = to_string(&array![encoded(&code), encoded(&lint)]);
        if lines.len() > MAX_RECORD {
            return Err(Refusal::TooLarge);
        }
        timely(end)?;
        Ok(StopSides {
            owner: self,
            key: key.clone(),
            absence,
            at,
            end,
            code,
            lint,
            lines,
            moved: Default::default(),
        })
    }
}

impl StopSides<'_> {
    /// Unfiltered registration lines. Apply the same progress visibility as
    /// ordinary delivery, using the original display command, never substitution.
    pub fn render(&self, command: &str) -> Result<Lines, Refusal> {
        if command.len() > MAX_RECORD {
            return Err(Refusal::TooLarge);
        }
        decode(&self.lines, command).map_err(|_| Refusal::Invalid)
    }

    /// Run the missing-main registration and its side-inclusive admission in
    /// one Main job. An admission error rolls back Main before either side.
    /// Do not bind on error: after commit a prefix may have become durable.
    pub fn register<T: Send + 'static>(
        self,
        command: &str,
        admit: impl Fn(&Transaction<'_>, &Lines) -> Sql<Registered<T>> + Send + 'static,
    ) -> Result<Registered<T>, Refusal> {
        let lines = self.render(command)?;
        let Self {
            owner,
            key,
            at,
            end,
            absence,
            code,
            lint,
            lines: raw,
            moved,
        } = self;
        if !owner.busy.load(Ordering::Acquire) {
            return Err(Refusal::Invalid);
        }
        let job = Job::new(
            key.identity().worktree_id.clone(),
            Priority::Edit,
            move |tx| {
                if Instant::now() >= end || !absence.current(tx, &key)? {
                    return Err(Error::QueryReturnedNoRows);
                }
                // A failed writer job discards the connection. Keep it open
                // for normal envelope refusals and for evidence that moved, so
                // journal readers do not race WAL teardown. Rollback and release
                // failures still fail the job.
                tx.execute_batch("SAVEPOINT first_stop")?;
                let result = match admit(tx, &lines) {
                    Err(Error::ToSqlConversionFailure(e))
                        if e.is::<RefusedAnswer>() || e.is::<Moved>() =>
                    {
                        tx.execute_batch("ROLLBACK TO first_stop; RELEASE first_stop")?;
                        return Ok(Err(e.is::<Moved>()));
                    }
                    other => other?,
                };
                tx.execute_batch("RELEASE first_stop")?;
                let opened = &result.opened;
                let pin = &opened.consumer;
                if opened.kept
                    || !opened.removed.is_empty()
                    || pin.key() != &key
                    || pin.registered_at() != at
                    || !pin.current(tx)?
                    || pin.read(tx, Slot::RegistrationOwed)?.stored().is_some()
                    || Instant::now() >= end
                {
                    return Err(Error::InvalidQuery);
                }
                tx.execute(
                    "INSERT INTO meta(key,value) VALUES (?,'1')",
                    [pin.unfinished_stop()],
                )?;
                Ok(Ok(result))
            },
        )
        .no_observations();
        let result = owner.submit(&owner.main, job, end)?.map_err(|m| {
            moved.set(m);
            Refusal::Failed
        })?;
        let pin = &result.opened.consumer;
        for (writer, plan) in [(&owner.code, code), (&owner.lint, lint)] {
            if let Some(plan) = plan
                && !owner.submit(writer, plan.apply(target(pin), end), end)?
            {
                return Err(Refusal::Conflict);
            }
        }
        owner.save_lines(pin, raw, true, end)?;
        timely(end)?;
        Ok(result)
    }
}

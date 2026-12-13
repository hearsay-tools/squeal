use super::{Forget, Owner};
use crate::{
    consumers::Pin,
    socket::Refusal,
    surfaces::{self, Complexity, RegistrationLine, Side, Target},
    writer::{Job, Priority},
};
use rusqlite::{Error, Result as Sql, Transaction};
use squeal_json::{Value, array, parse, to_string};
use std::time::Instant;

pub struct Sides {
    pub code: Option<Complexity>,
    pub not_measured: Vec<String>,
    pub lint: bool,
}

pub struct Lines {
    pub code: Option<String>,
    pub lint: Option<String>,
}

const MAX_RECORD: usize = 64 * 1024;
fn key(pin: &Pin) -> String {
    format!("dev.lifecycle-lines:{}", pin.generation().0)
}

fn target(pin: &Pin) -> Target {
    Target {
        consumer: pin.key().identity().clone(),
        generation: pin.generation().clone(),
    }
}

fn encode(line: RegistrationLine) -> Value {
    array![line.before, line.after.map_or(Value::Null, Value::from)]
}

fn render(value: &Value, command: &str) -> Sql<Option<String>> {
    if matches!(value, Value::Null) {
        return Ok(None);
    }
    let Some([before, after]) = value.as_array().map(Vec::as_slice) else {
        return Err(Error::InvalidQuery);
    };
    let line = RegistrationLine {
        before: before.as_str().ok_or(Error::InvalidQuery)?.into(),
        after: match after {
            Value::Null => None,
            _ => Some(after.as_str().ok_or(Error::InvalidQuery)?.into()),
        },
    };
    Ok(Some(line.render(command)))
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
    let value = parse(&raw).map_err(|_| Error::InvalidQuery)?;
    let Some([code, lint]) = value.as_array().map(Vec::as_slice) else {
        return Err(Error::InvalidQuery);
    };
    Ok(Lines {
        code: render(code, command)?,
        lint: render(lint, command)?,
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
            self.submit(
                &self.code,
                surfaces::seed_code_with(target(pin), at, complexity, policy.not_measured, encode),
                end,
            )?
        } else {
            if let Some(old) = old {
                self.clear(Side::Code, old, end)?;
            }
            Value::Null
        };
        let lint = if policy.lint {
            self.submit(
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
        let pin = pin.clone();
        let save = Job::new(
            pin.key().identity().worktree_id.clone(),
            Priority::Edit,
            move |tx| {
                if !pin.current(tx)? {
                    return Err(Error::QueryReturnedNoRows);
                }
                tx.execute(
                    "INSERT INTO meta(key,value) VALUES (?,?)",
                    (key(&pin), &raw),
                )?;
                Ok(())
            },
        );
        self.submit(&self.main, save, end)
    }
}

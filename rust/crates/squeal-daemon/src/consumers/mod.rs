//! Transaction-local main-store hook state. Run mutations only on the scratch
//! writer, propagate errors, and publish returned values only after commit.
mod slots;
pub use slots::{Patch, Prior, Slot, apply};

use rusqlite::{Error, OptionalExtension, Result, Transaction, params};
use squeal_hooks::{Generation, Harness, Origin};
use squeal_json::{Value, object};
use squeal_store::repos::{Consumer, slot};

/// Validated identity. Never collapse two hook IDs into one SQLite spelling or slot.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Key(Consumer);

impl Key {
    pub fn new(worktree: &str, session: &str, agent: &str) -> Result<Self> {
        if [worktree, session, agent]
            .iter()
            .any(|id| id.is_empty() || id.contains(['\n', '\0']))
        {
            return Err(Error::InvalidQuery);
        }
        Ok(Self(Consumer {
            worktree_id: worktree.into(),
            session_id: session.into(),
            agent_id: agent.into(),
        }))
    }

    pub fn identity(&self) -> &Consumer {
        &self.0
    }
    fn root(&self) -> &str {
        &self.0.worktree_id
    }
    fn slot(&self) -> String {
        slot(&self.0)
    }
    fn args(&self) -> [&str; 3] {
        [self.root(), &self.0.session_id, &self.0.agent_id]
    }

    /// None means absent. A damaged or missing generation on a live row is not absence.
    pub fn resolve(&self, tx: &Transaction<'_>) -> Result<Option<Pin>> {
        let registered_at = tx.query_row("SELECT registered_at FROM consumers WHERE worktree_id=? AND session_id=? AND agent_id=?",self.args(),|r|r.get(0)).optional()?;
        let Some(registered_at) = registered_at else {
            return Ok(None);
        };
        let row = slots::all(tx, &self.meta("dev.consumer-generation:"))?;
        let id = row
            .get(&self.slot())
            .and_then(Value::as_str)
            .filter(|s| {
                s.len() == 33
                    && s.starts_with('g')
                    && s.bytes()
                        .skip(1)
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            })
            .ok_or(Error::InvalidQuery)?;
        Ok(Some(Pin {
            key: self.clone(),
            registered_at,
            generation: Generation(id.into()),
        }))
    }
    fn meta(&self, prefix: &str) -> String {
        format!("{prefix}{}", self.root())
    }
}

/// Distinct from a server or engine registration. The submission gate checks those.
#[derive(Clone, PartialEq, Eq)]
pub struct Pin {
    key: Key,
    generation: Generation,
    registered_at: i64,
}
impl Pin {
    pub fn key(&self) -> &Key {
        &self.key
    }
    pub fn generation(&self) -> &Generation {
        &self.generation
    }
    pub fn registered_at(&self) -> i64 {
        self.registered_at
    }
    pub fn current(&self, tx: &Transaction<'_>) -> Result<bool> {
        Ok(self.key.resolve(tx)?.as_ref() == Some(self))
    }

    pub fn touch(&self, tx: &Transaction<'_>, at: i64, delivered: bool) -> Result<bool> {
        if !self.current(tx)? {
            return Ok(false);
        }
        let [w, s, a] = self.key.args();
        tx.execute("UPDATE consumers SET last_seen_at=max(last_seen_at,?4),
           last_delivered_at=CASE WHEN ?5 THEN max(coalesce(last_delivered_at,0),?4) ELSE last_delivered_at END
           WHERE worktree_id=?1 AND session_id=?2 AND agent_id=?3",params![w,s,a,at,delivered])?;
        Ok(true)
    }
}

pub struct Facts {
    pub at: i64,
    pub harness: Harness,
}

pub struct Opened {
    pub consumer: Pin,
    pub kept: bool,
}

pub fn open(tx: &Transaction<'_>, key: &Key, origin: &Origin, facts: &Facts) -> Result<Opened> {
    let source = match origin {
        Origin::Start { source } => source.as_ref().and_then(|s| s.as_str()),
        _ => None,
    };
    let main = key.0.agent_id == "main";
    let kept = matches!(source, Some("compact" | "reload"));
    if (main && kept || matches!(origin, Origin::InTurn { .. }))
        && let Some(consumer) = key.resolve(tx)?
    {
        return Ok(Opened {
            consumer,
            kept: true,
        });
    }
    let primer = (facts.harness.traits().registration_primer
        || (facts.harness == Harness::Pi && matches!(origin, Origin::InTurn { primed: false })))
        && !(main && source == Some("resume"));
    let consumer = replace(tx, key, facts.at)?;
    Slot::RegistrationOwed.write(tx, key, Some(object! {"primer"=>primer}))?;
    Slot::StopWait.write(tx, key, None)?;
    Slot::Leaving.write(tx, key, None)?;
    if !kept && !matches!(origin, Origin::InTurn { .. }) {
        Slot::TestCommandDenied.write(tx, key, None)?;
    }
    Ok(Opened {
        consumer,
        kept: false,
    })
}

fn replace(tx: &Transaction<'_>, key: &Key, at: i64) -> Result<Pin> {
    let [w, s, a] = key.args();
    tx.execute(
        "DELETE FROM consumer_views WHERE worktree_id=? AND session_id=? AND agent_id=?",
        key.args(),
    )?;
    tx.execute("INSERT OR REPLACE INTO consumers(worktree_id,session_id,agent_id,registered_at,last_seen_at) VALUES(?1,?2,?3,?4,?4)",params![w,s,a,at])?;
    let id: String = tx.query_row("SELECT 'g'||lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    slots::write(tx, key, "dev.consumer-generation:", Some(Value::from(&id)))?;
    Ok(Pin {
        key: key.clone(),
        registered_at: at,
        generation: Generation(id),
    })
}

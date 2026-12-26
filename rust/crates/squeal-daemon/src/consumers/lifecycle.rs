use super::{Key, Pin, Slot, Turn, evidence, slots, view};
use crate::scratch::Scratch;
use rusqlite::{Result, Transaction, params};
use squeal_hooks::{Generation, Harness, Origin};
use squeal_json::{JsString, Value, object};
use squeal_store::StoreKind;
use std::{fs, io};

/// Under the lifetime guard, before opening writers. Nonempty still needs
/// the writer's normal schema validation. An I/O error is not absence.
pub fn has_store(scratch: &Scratch) -> io::Result<bool> {
    Ok(fs::metadata(scratch.database(StoreKind::Main)?)?.len() != 0)
}

/// Header and process evidence already resolved by the daemon. Never infer
/// a scanned/live engine from a registration, a PID alone or a stored pass.
pub struct Facts {
    pub at: i64,
    pub harness: Harness,
    pub process: Option<ProcessId>,
    pub scanned: Option<i64>,
    /// The start of the engine that watches now, scanned or not.
    pub engine: Option<i64>,
    pub head: Option<JsString>,
    pub liveness: Option<Value>,
    pub slow_tier: Option<JsString>,
    pub groups: Option<JsString>,
    pub commit: Option<JsString>,
    pub unlisted: bool,
    pub holds: Vec<Value>,
}
impl Facts {
    pub fn new(at: i64, harness: Harness) -> Self {
        Self {
            at,
            harness,
            process: None,
            scanned: None,
            engine: None,
            head: None,
            liveness: None,
            slow_tier: None,
            groups: None,
            commit: None,
            unlisted: false,
            holds: vec![],
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessId {
    pub pid: u32,
    pub start_time: i64,
    pub namespace: String,
}
impl ProcessId {
    pub(super) fn encode(&self) -> Value {
        object! {"pid"=>i64::from(self.pid),"startTime"=>self.start_time,"pidNamespace"=>&self.namespace}
    }
}
pub struct Opened {
    pub consumer: Pin,
    pub kept: bool,
    /// Sweep cleanup after commit. Startup/resume do not remove waiter locks.
    pub removed: Vec<Pin>,
}

pub fn open(tx: &Transaction<'_>, key: &Key, origin: &Origin, facts: &Facts) -> Result<Opened> {
    let source = match origin {
        Origin::Start { source } => source.as_ref().and_then(|s| s.as_str()),
        _ => None,
    };
    let main = key.0.agent_id == "main";
    let kept = matches!(source, Some("compact" | "reload"));
    let in_turn = matches!(origin, Origin::InTurn { .. });
    if (main && kept || in_turn)
        && let Some(consumer) = key.resolve(tx)?
    {
        return Ok(Opened {
            consumer,
            kept: true,
            removed: vec![],
        });
    }
    let removed = if main && matches!(source, Some("startup" | "resume")) {
        super::departure::sweep(tx, key, true, facts.at)?
    } else {
        vec![]
    };
    let primer = (facts.harness.traits().registration_primer
        || (facts.harness == Harness::Pi && matches!(origin, Origin::InTurn { primed: false })))
        && !(main && source == Some("resume"));
    let consumer = register(tx, key, facts, !kept && !in_turn, in_turn, Some(primer))?;
    Ok(Opened {
        consumer,
        kept: false,
        removed,
    })
}

impl Pin {
    /// A later prompt/tool retries a missed header as a new in-turn registration.
    pub fn repeat_owed(&self, tx: &Transaction<'_>, facts: &Facts) -> Result<Option<Self>> {
        if !self.current(tx)? {
            return Ok(None);
        }
        let Some(primer) = self.read(tx, Slot::RegistrationOwed)?.primer() else {
            return Ok(None);
        };
        register(tx, &self.key, facts, false, true, Some(primer)).map(Some)
    }
}

/// Missing main at Stop. No registration text is held by this path.
pub fn open_at_stop(tx: &Transaction<'_>, key: &Key, facts: &Facts) -> Result<Option<Pin>> {
    if key.0.agent_id != "main" || key.resolve(tx)?.is_some() {
        return Ok(None);
    }
    register(tx, key, facts, false, true, None).map(Some)
}

fn register(
    tx: &Transaction<'_>,
    key: &Key,
    facts: &Facts,
    at_start: bool,
    in_turn: bool,
    primer: Option<bool>,
) -> Result<Pin> {
    let prior = key.resolve(tx)?;
    let still = prior.is_some();
    // Read the old generation's paired handoff before replacing its pin.
    let turn = if in_turn {
        let holds = match prior {
            Some(pin) => pin.turn(tx)?.holds,
            None => 0,
        };
        Some(Turn { idle: None, holds }.encode())
    } else {
        None
    };
    let revision = evidence::revision(tx, key)?;
    if still
        && Slot::Late
            .get(tx, key)?
            .as_ref()
            .and_then(Value::as_i64)
            .is_some()
    {
        let new_failure: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM known_states s
            WHERE s.worktree_id=?1 AND s.outcome='fail' AND NOT EXISTS(
            SELECT 1 FROM consumer_views v WHERE v.worktree_id=?1 AND v.session_id=?2
            AND v.agent_id=?3 AND v.check_id=s.check_id AND v.outcome='fail'))",
            key.args(),
            |r| r.get(0),
        )?;
        if new_failure {
            Slot::Late.write(tx, key, Some(object! {"ended"=>revision}))?;
        }
    }
    let consumer = replace(tx, key, facts.at)?;
    slots::write(tx, key, super::HARNESS, Some(facts.harness.name().into()))?;
    Slot::RegistrationOwed.write(tx, key, primer.map(|p| object! {"primer"=>p}))?;
    Slot::StopWait.write(tx, key, None)?;
    Slot::Leaving.write(tx, key, None)?;
    if at_start {
        Slot::TestCommandDenied.write(tx, key, None)?;
    }
    view::seed(tx, key, facts.at)?;
    Slot::Liveness.write(tx, key, facts.liveness.clone())?;
    Slot::Revision.write(tx, key, Some(revision.into()))?;
    Slot::SlowTier.write(tx, key, facts.slow_tier.as_ref().map(Value::from))?;
    Slot::Groups.write(tx, key, facts.groups.as_ref().map(Value::from))?;
    if let Some(id) = &facts.commit {
        Slot::Commit.write(tx, key, Some(id.into()))?;
    }
    Slot::CountsOwed.write(tx, key, facts.unlisted.then_some(true.into()))?;
    Slot::Holds.write(
        tx,
        key,
        (!facts.holds.is_empty()).then(|| Value::from(&facts.holds)),
    )?;
    if !still {
        evidence::take_up(tx, key, revision, facts, at_start)?;
    }
    Slot::Turn.write(tx, key, turn)?;
    Slot::Process.write(tx, key, facts.process.as_ref().map(ProcessId::encode))?;
    Slot::Version.write(tx, key, Some(crate::VERSION.into()))?;
    Ok(consumer)
}
fn replace(tx: &Transaction<'_>, key: &Key, at: i64) -> Result<Pin> {
    let [w, s, a] = key.args();
    tx.execute(
        "DELETE FROM consumer_views WHERE worktree_id=? AND session_id=? AND agent_id=?",
        key.args(),
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO consumers(worktree_id,session_id,agent_id,registered_at,last_seen_at)
         VALUES(?1,?2,?3,?4,?4)",
        params![w, s, a, at],
    )?;
    let id: String = tx.query_row("SELECT 'g'||lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    slots::write(tx, key, super::GENERATION, Some(Value::from(&id)))?;
    super::epoch::seed(tx, key, &id)?;
    super::absence::replaced(tx, key, &id)?;
    Ok(Pin {
        key: key.clone(),
        registered_at: at,
        generation: Generation(id),
    })
}

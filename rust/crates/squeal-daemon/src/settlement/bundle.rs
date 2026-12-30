use super::{Error, Pin, Result, matches};
use crate::{
    consumers::{self, Change, Entry, LeaveStamp, Patch, Slot, View},
    surfaces::{self, Side},
    test_news::Prepared,
    writer::Effect,
};
use rusqlite::Transaction;
use squeal_json::{JsString, Value};
use std::collections::HashSet;

pub struct Tests {
    pub view: View,
    pub updates: Vec<(i64, Option<Entry>)>,
    /// Preparation time only on a complete, unrestricted plan.
    pub advance: Option<i64>,
}
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Contact {
    #[default]
    None,
    Seen,
    Delivered,
}

/// Delete auxiliary registration evidence only alongside the matching owed clear.
/// Only rows of this consumer, never a result, a key or an inventory: `touches`
/// relies on it.
pub type Cleanup = fn(&Transaction<'_>, &consumers::Pin) -> rusqlite::Result<()>;

/// Keep the guard private: callers can still add unrelated public patches,
/// but cannot drop or replace this prior before offering the report.
pub(super) struct ChildStop {
    pub leaving: Patch,
    pub depart: Option<LeaveStamp>,
}

pub struct Bundle {
    pub(super) consumer: consumers::Pin,
    pub tests: Option<Tests>,
    pub patches: Vec<Patch>,
    pub contact: Contact,
    pub(super) sides: [Option<surfaces::Patch>; 2],
    pub(super) advance: bool,
    pub(super) turn: Option<Patch>,
    pub(super) unmarked_end: bool,
    pub(super) child: Option<Box<ChildStop>>,
    pub(super) cleanup: Option<Cleanup>,
    /// News of a hook in the middle of a turn. A Stop does not wait for its
    /// vote and tells the message again (032-569).
    pub(crate) yields: bool,
    /// Results that a hook found and says nothing of, such as first passes
    /// (032-623). Marked where they are still those that it read, else left to
    /// the next hook. The rest of the bundle is stored in both cases.
    pub(crate) marks: Option<Box<Prepared>>,
}

impl Bundle {
    pub fn new(consumer: &consumers::Pin) -> Self {
        Self {
            consumer: consumer.clone(),
            tests: None,
            patches: vec![],
            contact: Contact::None,
            sides: [None, None],
            advance: false,
            turn: None,
            unmarked_end: false,
            child: None,
            cleanup: None,
            yields: false,
            marks: None,
        }
    }
    /// Only the driver that decided departure can attach it to a held answer.
    pub fn end_child_after_acceptance(mut self) -> Self {
        self.unmarked_end = true;
        self
    }
    pub fn registration(mut self, clear: Patch, cleanup: Cleanup) -> Result<Self> {
        let (owner, slot, prior, next) = clear.retained();
        if self.cleanup.is_some()
            || owner != &self.consumer
            || slot != Slot::RegistrationOwed
            || prior.is_none()
            || next.is_some()
        {
            return Err(Error::Stale);
        }
        self.patches.push(clear);
        self.cleanup = Some(cleanup);
        Ok(self)
    }

    /// A handed Pi Stop can owe a registration vote without speaking. Keep
    /// contact immediate, conditioned on the very same debt as the held clear.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn split_registration(&mut self, tx: &Transaction<'_>) -> rusqlite::Result<Self> {
        let invalid = || rusqlite::Error::InvalidQuery;
        let prior = self.consumer.read(tx, Slot::RegistrationOwed)?;
        let clear = self
            .patches
            .iter_mut()
            .find(|p| {
                let (owner, slot, before, after) = p.retained();
                owner == &self.consumer
                    && slot == Slot::RegistrationOwed
                    && before == prior.stored()
                    && before.is_some()
                    && after.is_none()
            })
            .ok_or_else(invalid)?;
        if self.contact != Contact::Seen {
            return Err(invalid());
        }
        let cleanup = self.cleanup.take().ok_or_else(invalid)?;
        let clear = std::mem::replace(clear, prior.guard());
        Self::new(&self.consumer)
            .registration(clear, cleanup)
            .map_err(|_| invalid())
    }

    pub fn side(mut self, p: surfaces::Patch) -> Result<Self> {
        let index = match p.side() {
            Side::Code => 0,
            Side::Lint => 1,
        };
        if self.sides[index].is_some() {
            return Err(Error::Stale);
        }
        self.sides[index] = Some(p);
        Ok(self)
    }
    /// Waiter wake owns the exact idle state until acceptance, not before.
    pub fn wake(mut self, tx: &Transaction<'_>) -> rusqlite::Result<Self> {
        self.contact = Contact::Delivered;
        self.resume(tx, true)
    }
    /// A held tool/peek can retake idle and clear leaving, even when silent.
    pub fn heard(mut self, tx: &Transaction<'_>, delivered: bool) -> rusqlite::Result<Self> {
        self.patches
            .push(self.consumer.read(tx, Slot::Leaving)?.clear());
        self.heard_at_stop(tx, delivered)
    }
    /// A Stop is contact but does not clear a leaving child. Keep an
    /// already-active turn untouched, including a concurrent fast hold.
    pub fn heard_at_stop(
        mut self,
        tx: &Transaction<'_>,
        delivered: bool,
    ) -> rusqlite::Result<Self> {
        self.contact = if delivered {
            Contact::Delivered
        } else {
            Contact::Seen
        };
        self.resume(tx, false)
    }
    fn resume(mut self, tx: &Transaction<'_>, wake: bool) -> rusqlite::Result<Self> {
        let mut turn = self.consumer.turn(tx)?;
        self.advance = turn.idle.take().is_some();
        if self.turn.is_some() || (wake && !self.advance) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if self.advance {
            self.turn = Some(self.consumer.patch(tx, Change::Turn(turn))?);
        }
        Ok(self)
    }
    /// Only that this hook begins a turn, without its results. Compares the
    /// same ended turn, so a Stop or a wake that came between them wins.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn beginning(&self) -> Option<Self> {
        let turn = self.turn.clone().filter(|_| self.advance)?;
        let leaving = |p: &&Patch| p.retained().1 == Slot::Leaving;
        Some(Self {
            patches: self.patches.iter().filter(leaving).cloned().collect(),
            contact: Contact::Seen,
            advance: true,
            turn: Some(turn),
            ..Self::new(&self.consumer)
        })
    }
    pub(super) fn validate(&self, pin: &Pin, root: &str, silent: bool) -> Result<()> {
        let c = &self.consumer;
        if !matches(pin, root, c) || (silent && self.contact == Contact::Delivered) {
            return Err(Error::Stale);
        }
        let key = c.key().identity();
        if self.unmarked_end && (silent || key.agent_id == "main" || self.child.is_some()) {
            return Err(Error::Stale);
        }
        let mut budget = Budget(32 << 20);
        if self.child.is_some() {
            if silent || self.contact != Contact::Delivered || key.agent_id == "main" {
                return Err(Error::Stale);
            }
            budget.charge(size_of::<ChildStop>())?;
        }
        let identity = key.worktree_id.len()
            + key.agent_id.len()
            + key.session_id.len()
            + c.generation().0.len();
        budget.charge(identity)?;
        if self.marks.is_some() && (!silent || self.tests.is_some()) {
            return Err(Error::Stale);
        }
        let marks = self.marks.iter().map(|p| (&p.view, &p.updates));
        for (view, updates) in marks.chain(self.tests.iter().map(|t| (&t.view, &t.updates))) {
            let (owner, mark, implied) = view.retained();
            if owner != c {
                return Err(Error::Stale);
            }
            budget.charge(identity)?;
            budget.rows(implied, 16)?;
            budget.rows(view.stored().len(), 128)?;
            budget.rows(updates.capacity(), 64)?;
            if let Some(m) = mark {
                budget.value(m, 0)?;
            }
            let stored = view.stored().values();
            for e in stored.chain(updates.iter().filter_map(|(_, e)| e.as_ref())) {
                if let Some(fp) = &e.fingerprint {
                    budget.charge(fp.capacity())?;
                }
            }
        }
        budget.rows(self.patches.capacity(), size_of::<Patch>())?;
        let mut slots = HashSet::new();
        let mut clears_owed = false;
        for p in self
            .patches
            .iter()
            .chain(&self.turn)
            .chain(self.child.iter().map(|child| &child.leaving))
        {
            let (owner, slot, prior, next) = p.retained();
            if owner != c || !slots.insert(slot) {
                return Err(Error::Stale);
            }
            if slot == Slot::RegistrationOwed && prior.is_some() && next.is_none() {
                clears_owed = true;
            }
            // Turn takeover is paired with in-memory rotation. Denial and
            // waiting records are never delayed until an output receipt.
            budget.charge(identity)?;
            for v in [prior, next].into_iter().flatten() {
                budget.value(v, 0)?;
            }
            if prior != next
                && (matches!(
                    slot,
                    Slot::TestCommandDenied | Slot::StopWait | Slot::Version | Slot::Process
                ) || slot == Slot::Turn && self.turn.is_none()
                    || slot == Slot::Leaving && next.is_some())
            {
                return Err(Error::Stale);
            }
        }
        if clears_owed != self.cleanup.is_some() || (silent && clears_owed) {
            return Err(Error::Stale);
        }
        for p in self.sides.iter().flatten() {
            if &p.target().consumer != key || &p.target().generation != c.generation() {
                return Err(Error::Stale);
            }
            let (rows, bytes) = p.retained();
            budget.charge(identity)?;
            budget.rows(rows, 160)?;
            budget.charge(bytes)?;
        }
        Ok(())
    }
    /// Contact and an optional progress cache, beside guards. Losing the cache
    /// only costs another read; it consumes no owed news or cursor. Turn,
    /// child, view and delivery records still require their ordinary commit.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn contact_alone(&self) -> bool {
        self.contact == Contact::Seen
            && !self.advance
            && self.turn.is_none()
            && self.tests.is_none()
            && self.marks.is_none()
            && self.child.is_none()
            && self.cleanup.is_none()
            && self.sides.iter().all(Option::is_none)
            && self.view_only()
    }

    // Called after append_guards. The progress cache owns no news or cursor.
    // Equal slot CASes are guards, except that an end or leave mark can
    // rotate private evidence even when its visible value is unchanged.
    fn view_only(&self) -> bool {
        self.patches.iter().all(|patch| {
            let (_, slot, prior, next) = patch.retained();
            slot == Slot::EditProgress
                || prior == next && slot != Slot::Turn && !(slot == Slot::Leaving && next.is_some())
        })
    }

    /// A told message writes slots and the view of its consumer, never a
    /// result, and neither does a `Cleanup`: the start that follows uses what
    /// this one read (032-1018). A new turn also ends evidence.
    pub(super) fn touches(&self) -> fn() -> Effect {
        if self.advance {
            || Effect::NoObservations
        } else if self.view_only() {
            || Effect::Settlement
        } else {
            Effect::no_result
        }
    }

    pub(super) fn commit(&self, tx: &Transaction<'_>, at: i64) -> rusqlite::Result<bool> {
        let mut told = (self.tests.as_ref()).map(|t| (&t.view, &t.updates, t.advance));
        if let Some(p) = &self.marks
            && p.guard.holds(tx)?
        {
            told = Some((&p.view, &p.updates, p.advance));
        }
        let ok = match told {
            Some((view, updates, Some(time))) => {
                view.commit_complete(tx, updates, &self.patches, time)?
            }
            Some((view, updates, None)) => view.commit(tx, updates, &self.patches)?,
            None => consumers::apply(tx, &self.patches)?,
        };
        if ok
            && self.contact != Contact::None
            && !self
                .consumer
                .touch(tx, at, self.contact == Contact::Delivered)?
        {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        if ok && self.advance {
            self.consumer.advance_turn(tx)?;
        }
        if ok && let Some(cleanup) = self.cleanup {
            cleanup(tx, &self.consumer)?;
        }
        Ok(ok)
    }
    pub(super) fn append_guards(&mut self) -> Option<LeaveStamp> {
        self.patches.extend(self.turn.take());
        let child = self.child.take()?;
        self.patches.push(child.leaving);
        child.depart
    }
}

/// Admission units, not allocator accounting. No JSON serialization or deep
/// copy before admission. Bound nesting independently from payload size.
struct Budget(usize);
impl Budget {
    fn charge(&mut self, n: usize) -> Result<()> {
        self.0 = self.0.checked_sub(n).ok_or(Error::TooLarge)?;
        Ok(())
    }
    fn rows(&mut self, n: usize, width: usize) -> Result<()> {
        self.charge(n.checked_mul(width).ok_or(Error::TooLarge)?)
    }
    fn text(&mut self, s: &JsString) -> Result<()> {
        if let Some(s) = s.as_str() {
            self.charge(s.len())
        } else {
            self.rows(s.len_utf16(), 2)
        }
    }
    fn value(&mut self, v: &Value, depth: u8) -> Result<()> {
        if depth > 32 {
            return Err(Error::TooLarge);
        }
        self.charge(64)?;
        match v {
            Value::String(s) => self.text(s)?,
            Value::Array(a) => {
                for item in a {
                    self.value(item, depth + 1)?;
                }
            }
            Value::Object(o) => {
                for (name, item) in o.iter() {
                    self.text(name)?;
                    self.value(item, depth + 1)?;
                }
            }
            _ => (),
        }
        Ok(())
    }
}

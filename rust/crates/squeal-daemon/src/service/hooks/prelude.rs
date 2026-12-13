//! One native operation on an already admitted engine, peer or private call.
//! No launch, continuation, delivery or fallback to another owner here.
use super::{Call, Result, now, refusal, unavailable};
use crate::{
    consumers,
    context::External,
    hook_registration, hook_view, settlement,
    socket::{
        Refusal,
        native::{Operation, Reply},
    },
    stop_facts, writer,
};
use squeal_hooks::{Action, Event, Harness, Hook, Prepare};
use squeal_keys::volatile::VtPattern;
use squeal_store::StoreKind;

impl Call<'_> {
    /// `eligible` is the owner's checked launch decision for Preflight only.
    /// Leave and RecordWait do not authorize a launch. Refusal after submission
    /// is not proof of rollback: never retry or reconstruct a stamp by rereading.
    pub(crate) fn prelude(&mut self, hook: &Hook, op: &Operation, eligible: bool) -> Result<Reply> {
        let Action::Prepare(prepare) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        if prepare.generation.is_some()
            || !matches!(
                hook.harness,
                Harness::ClaudeCode | Harness::Codex | Harness::Antigravity
            )
        {
            return Err(Refusal::Invalid);
        }
        let id = self.key.identity();
        if hook.session != id.session_id.as_str()
            || hook.agent != id.agent_id.as_str()
            || self
                .pins
                .as_ref()
                .is_some_and(|(_, p)| p.identity().harness != hook.harness)
        {
            return Err(Refusal::Conflict);
        }
        self.recheck()?;
        let actual = if self.history.is_some() {
            None
        } else {
            Some(self.engine()?.incarnation())
        };
        if actual != op.engine() {
            return Err(Refusal::Conflict);
        }
        let (record, expected) = match (op, &prepare.event) {
            (Operation::Preflight | Operation::EnginePreflight(_), _) => {
                let local = self.pins.as_ref().map(|(c, _)| c);
                let stamp = writer::snapshot(self.scratch, StoreKind::Main, |tx| {
                    consumers::preflight(tx, &self.key, local, hook.harness)
                })
                .map_err(unavailable)?;
                self.recheck()?;
                if let Some((_, pin)) = &self.pins {
                    self.book.quiescent(pin).map_err(refusal)?;
                }
                return Ok(Reply::Prelude { eligible, stamp });
            }
            (Operation::Leave { expected, .. }, Event::SubagentStop { fork: false, .. })
                if hook.agent != "main" && hook.harness != Harness::Antigravity =>
            {
                (false, expected)
            }
            (Operation::RecordWait { expected, .. }, Event::StopSlow { guarded: false })
                if hook.agent == "main" =>
            {
                (true, expected)
            }
            _ => return Err(Refusal::Invalid),
        };
        let (consumer, pin) = self.pins.as_ref().ok_or(Refusal::NotRegistered)?;
        let turn = writer::snapshot(self.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx))
            .map_err(unavailable)?;
        // Compare, never restore, the caller's original generation and durable
        // turn. The stamped job below checks this same local witness in Main.
        if turn.stamp(None) != *expected {
            return Err(Refusal::Conflict);
        }
        self.book.quiescent(pin).map_err(refusal)?;
        if record {
            self.require_wait(hook.harness, prepare, pin.turn())?;
        }
        let guard = self
            .history
            .as_ref()
            .map(|_| self.main_guard())
            .transpose()?;
        let check = move |tx: &rusqlite::Transaction<'_>| match &guard {
            Some(g) => g.revalidate(tx),
            None => Ok(true),
        };
        self.recheck()?;
        let (next, stamp) = if record {
            self.book
                .record_wait_stamped(pin, &turn, self.deadline, check)
        } else {
            self.book
                .mark_leaving_stamped(pin, &turn, now()?, self.deadline, check)
        }
        .map_err(|error| match error {
            settlement::Error::Busy => Refusal::Busy,
            settlement::Error::Stale => Refusal::Conflict,
            settlement::Error::RolledBack => Refusal::Failed,
            _ => Refusal::Unavailable,
        })?;
        self.advance(next)?;
        Ok(Reply::Prelude {
            eligible: false,
            stamp: Some(stamp),
        })
    }

    // Same policy gate as drive::slow::begin, without a refresh, a handoff
    // check or a hold-budget check. External reads HEAD directly, not via Git.
    fn require_wait(&self, harness: Harness, prepare: &Prepare, turn: u64) -> Result<()> {
        let ext = External::acquire(
            self.scratch,
            self.env,
            now()?,
            prepare.process.as_ref(),
            self.presence()?,
            VtPattern::Node24_21,
            self.deadline,
        )
        .map_err(unavailable)?;
        let sides = hook_registration::sides(ext.policy())?;
        let policy =
            stop_facts::Policy::read(self.env, &ext, &sides).map_err(|_| Refusal::Failed)?;
        hook_view::check_policy(self.env.root(), ext.policy()).map_err(unavailable)?;
        let started = prepare
            .started_ms
            .try_into()
            .map_err(|_| Refusal::Invalid)?;
        policy
            .begin_slow(harness, started, turn)
            .map_err(|_| Refusal::Failed)?
            .ok_or(Refusal::Unavailable)?;
        Ok(())
    }
}

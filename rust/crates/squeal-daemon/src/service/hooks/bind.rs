//! 032-384 tag 17: the Rust `hook bind` for a Pi or OpenCode root. The Ready
//! owner's own stop and legacy authority decides, with the CLI's literal
//! settings. Eligible: an engine under the intent reservation, rechecked at
//! the effect. Stopped: an exact History epoch, no engine and no validation.
//! No consumer, stamp, vote or delivery here: binding is not delivery.
use super::*;
use crate::{hook_presence::Decision, socket::BindPhase};
use squeal_json::object;

impl Service {
    pub(in crate::service) fn bind(
        &self,
        settings: Settings,
        harness: Harness,
        phase: BindPhase,
        end: Instant,
    ) -> Reply {
        if !matches!(harness, Harness::Pi | Harness::OpenCode) {
            return Err(Refusal::Invalid);
        }
        registry::check(end)?;
        settings.validate_literals()?;
        self.validate(&settings)?;
        if let Some((id, _)) = self.joined_engine(&settings, end)? {
            return Ok(object! {"registration" => id});
        }
        if phase == BindPhase::End {
            // Cleanup only: never a Git print, legacy write, lift or engine.
            let nonce = history::mint()?;
            let binding = self.join_history(&settings, None, &nonce, end)?;
            return Ok(object! {"history" => binding.epoch()});
        }
        let (binding, decision) = self.root_preflight(&settings, end)?;
        if decision != Decision::Open {
            self.registry.lock().unwrap().check_history(&binding, end)?;
            return Ok(object! {"history" => binding.epoch()});
        }
        // As a start intent (intake.rs): create only from that exact
        // binding. Another registration or a successor wins untouched.
        let Some(old) = self
            .registry
            .lock()
            .unwrap()
            .reserve_intent(&binding, end)?
        else {
            return self
                .joined_engine(&settings, end)?
                .map(|(id, _)| object! {"registration" => id})
                .ok_or(Refusal::Conflict);
        };
        let root = settings.root.as_os_str().to_owned();
        self.close_history(&root, old, Some(end))?;
        #[cfg(test)]
        if let Some(cut) = cut::RESERVED.take() {
            cut();
        }
        // Authority at the effect: a stop since the Preflight wins.
        if !matches!(self.decision_now(&settings, end), Ok(Decision::Open)) {
            self.registry.lock().unwrap().release_starting(&root);
            return Err(Refusal::Busy);
        }
        self.start_reserved(root, settings, end)
    }

    /// The current engine and its settings, or none, when these may join it
    /// (ambient differences as `hook_inputs` allows). A different engine is a
    /// conflict. A selection, never an admission: recheck the ID in
    /// event_encoded. A transition is not evidence of absence.
    pub(in crate::service) fn joined_engine(
        &self,
        settings: &Settings,
        end: Instant,
    ) -> Result<Option<(String, Settings)>> {
        let engine = self.registry.lock().unwrap().engine(&settings.root, end)?;
        let Some(engine) = engine else {
            return Ok(None);
        };
        let id = engine.handle.incarnation().to_owned();
        let settings = self.hook_inputs(settings.clone(), Some(&id), end)?;
        Ok(Some((id, settings)))
    }
}

#[cfg(test)]
pub(in crate::service) mod cut {
    use crate::service::Service;
    use std::cell::Cell;
    type Opened = Option<Box<dyn FnOnce(&Service)>>;
    thread_local! {
        /// After the reservation and drain, before the fresh stop check.
        pub static RESERVED: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
        /// After a pinned Open returned and released its reservation.
        pub static OPENED: Cell<Opened> = const { Cell::new(None) };
    }
}

#[cfg(test)]
#[path = "../../../tests/service/bind.rs"]
mod tests;

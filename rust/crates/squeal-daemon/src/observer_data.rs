//! Private Slow observer material (032-207). Never take this from an ordinary
//! request, persist it, derive Debug or include it in diagnostics.
//!
//! Join order (private, trusted, matching binaries only):
//! 1. Capture Entry before input. Under lifetime and proven absence, resolve
//!    the actual consumer, harness and durable turn. Use Original::new and
//!    sample for 192 record_wait_issue; keep a,b only on confirmed commit.
//! 2. First pinned Ready: start 193's single Window. Freeze once, then use
//!    Frozen::new(binding, server, &bytes, b, window). The opening carries
//!    settings.params(hook.encode()), clock::clock_bytes, a and D. No peer
//!    supplies the binding, policy, generation, durable turn or commitment.
//! 3. Under owner exclusion validate root, literal settings, pins, harness,
//!    wait record, durable priors and quiescence. Read clock::read_clock,
//!    rebuild Original using the local policy and turn. Use sample again
//!    outside SQL, and transaction guards at consume_observer. Only a
//!    confirmed burn supplies H(b) for Challenges::open. Retain the bounded
//!    opening inputs in memory through that challenge only, not in Main.
//! 4. Echo verification releases only (nonce,b,P). Use lower hex for binary
//!    fields, enforce both complete frame caps, cancel even on a malformed
//!    finish with a known nonce. Original::finish spends before decoding P
//!    and resumes the clock. No retries on loss, cancellation or ambiguity.
//! 5. Reobserve under that owner by the same deadline. Verify recorded wait,
//!    rebuild Original, restore with the actual same-snapshot handoff, new
//!    view and required policy. Poll immediately using the returned Git cache
//!    and epoch + anchor.elapsed(). Win cancellation and recheck movement,
//!    authority and admit_by before admission. Preserve the accepted stamp
//!    through polls and the guarded effect. Never re-record, restart or rebind.
#![cfg_attr(
    not(test),
    allow(dead_code, reason = "032-207: remove with trusted observer dispatch")
)]

pub(crate) mod clock;
pub(crate) mod progress;
#[cfg(test)]
mod tests;

use crate::{
    VERSION, consumers::TurnStamp, observer_proof::Binding, observer_time::Evidence,
    settlement::observer, socket::Settings,
};
use clock::clock_bytes;
use squeal_hooks::{Action, Event, Harness, Hook, Process};
use squeal_json::{array, to_string};
use squeal_keys::{digest::sha256, files::worktree_id};
use squeal_policy::LoadedPolicy;
use std::time::Instant;

// Two separate frames. Reserve tag, envelope and fixed fields (lower hex
// secrets/digests, clock or nonce). Transport must still check the whole body.
const ROOM: usize = 256 * 1024 - 512;

pub(crate) struct Original {
    binding: Binding,
    clock: Evidence,
    harness: Harness,
    generation: String,
}

impl Original {
    /// Use the actual validated scratch clone, literal inputs, bounded local
    /// policy from External and the actual consumer's stamp at both ends.
    pub(crate) fn new(
        clone_id: &str,
        settings: &Settings,
        hook: &Hook,
        policy: &LoadedPolicy,
        turn: &TurnStamp,
        clock: Evidence,
    ) -> Option<Self> {
        let pin = turn.consumer();
        let id = pin.key().identity();
        if clone_id.len() != 16
            || !clone_id
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            || id.worktree_id != worktree_id(settings.root.to_str()?)
            || id.session_id != hook.session.as_str()?
            || id.agent_id != "main"
            || hook.agent != "main"
        {
            return None;
        }
        let params = parameters(settings, hook, clock)?;
        // LoadedPolicy is settled locally (External's 1 MiB source cap), never
        // decoded from the peer. Keep loader diagnostics and D9 ordering too.
        let policy = to_string(&array![
            policy.policy.clone(),
            &policy.problems,
            policy.unparsed,
            &policy.unknown_keys
        ]);
        let stamp = turn.stamp(None);
        // Fixed widths: 16, 32, 32, 32, 33, 8, 8, 64. No variable boundaries.
        let bytes = [
            clone_id.as_bytes(),
            &sha256(&[VERSION.as_bytes()]),
            &sha256(&[params.as_bytes()]),
            &sha256(&[policy.as_bytes()]),
            stamp.generation.0.as_bytes(),
            &stamp.turn.to_be_bytes(),
            &pin.registered_at().to_be_bytes(),
            &clock_bytes(clock)?,
        ]
        .concat();
        Some(Self {
            binding: Binding::new(&bytes)?,
            clock,
            harness: hook.harness,
            generation: stamp.generation.0,
        })
    }

    pub(crate) fn binding(&self) -> Binding {
        self.binding
    }
}

fn parameters(settings: &Settings, hook: &Hook, clock: Evidence) -> Option<String> {
    let Action::Prepare(p) = &hook.action else {
        return None;
    };
    hook.harness.traits().waiting_stop?;
    if !matches!(p.event, Event::StopSlow { guarded: false })
        || p.generation.is_some()
        || u64::try_from(p.started_ms).ok()?.min(clock.epoch_ms) != clock.started_ms
        || hook.session.len_utf16() > 1024
        || p.command.len_utf16() > 8192
        || p.skill.as_ref().is_some_and(|s| s.len_utf16() > 4096)
        || matches!(&p.process, Some(Process::Identified { pid_namespace, .. }) if pid_namespace.len() > 512)
    {
        return None;
    }
    settings.check_size().ok()?;
    if [
        &settings.root,
        &settings.home,
        &settings.git,
        &settings.node,
        &settings.bundle,
    ]
    .iter()
    .any(|p| !p.is_absolute() || p.as_os_str().as_encoded_bytes().contains(&0))
        || settings.env.iter().any(|(k, v)| {
            k.is_empty()
                || k.as_encoded_bytes().iter().any(|&b| b == 0 || b == b'=')
                || v.as_encoded_bytes().contains(&0)
        })
    {
        return None;
    }
    let text = to_string(&settings.params(hook.encode().ok()?).ok()?);
    (text.len() <= ROOM).then_some(text)
}

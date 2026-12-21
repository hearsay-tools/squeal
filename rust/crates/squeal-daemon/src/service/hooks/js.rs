//! 032-384 tag 18: a Pi or OpenCode hook on the exact History epoch its
//! bind returned. The binding's own settings; never a new book, never an
//! engine. Fast turn ends reuse the History Fast continuation (S1).
use super::*;
use crate::socket::native::Stamp;
use history::{JS, key};
use squeal_hooks::Event;

impl HistoryAccess<'_> {
    pub(in crate::service) fn admit_js(
        &self,
        root: &Path,
        epoch: &str,
        hook: &Hook,
        end: Instant,
    ) -> Reply {
        let service = self.0;
        registry::check(end)?;
        let settings = service.history_settings(root, epoch, end)?;
        let key = key(&settings, hook, JS)?;
        let answer = |_, reply: squeal_hooks::Reply| reply.encode().map_err(Into::into);
        let request = match &hook.action {
            Action::Prepare(p) if fast(hook, &p.event) => {
                let stamp = service.js_turn(&key, hook, end)?;
                let expiry = peer_fast::expiry(hook, end)?;
                let slot = service.observations.reserve(&settings, hook, expiry)?;
                let input = peer_fast::Input::Start(stamp, Some(epoch.into()));
                return service.fast_observation(&settings, slot, input, end, answer);
            }
            Action::Prepare(_) | Action::PrepareHanded(_) | Action::PrepareKept(_) => {
                HistoryRequest::Prepare(None)
            }
            // A wait token belongs to exactly one table: this service's Fast
            // continuations or the History book. Each checks its own id,
            // inputs and expiry; neither accepts the other's.
            Action::Poll(_) => match service.observations.poll(&settings, hook) {
                Ok((slot, observations::Progress::Fast(state))) => {
                    let input = peer_fast::Input::Resume(state);
                    return service.fast_observation(&settings, slot, input, end, answer);
                }
                Ok(_) => return Err(Refusal::Conflict),
                Err(_) => HistoryRequest::Bound(epoch),
            },
            Action::Cancel(id) => match service.observations.cancel(&settings, hook) {
                Ok(()) => return answer(None, squeal_hooks::Reply::Cancelled(id.clone())),
                Err(_) => HistoryRequest::Bound(epoch),
            },
            Action::Verdict { .. } => HistoryRequest::Bound(epoch),
        };
        let required = matches!(request, HistoryRequest::Prepare(_)).then_some(epoch);
        self.admit_as(true, &settings, hook, request, required, end, |history| {
            drive(history.call()?, hook)?.encode().map_err(Into::into)
        })
    }
}

/// Pi settle and OpenCode's main-agent stop: the turn-end report.
fn fast(hook: &Hook, event: &Event) -> bool {
    match (hook.harness, event) {
        (Harness::Pi, Event::Settle) => true,
        (Harness::OpenCode, Event::Stop { guarded: false, .. }) => hook.agent == "main",
        _ => false,
    }
}

impl Service {
    /// 032-384: the literal settings of the exact History epoch on this root,
    /// refreshing its use. An engine on the root is a conflict, never a
    /// redirect; a missing slot is not registered.
    pub(in crate::service) fn history_settings(
        &self,
        root: &Path,
        epoch: &str,
        end: Instant,
    ) -> Result<Settings> {
        let mut registry = self.registry.lock().unwrap();
        registry.accepting(end)?;
        let found = registry.bindings().into_iter().find_map(|b| match b {
            Active::History(h) if h.settings.root.as_os_str() == root.as_os_str() => Some(h),
            _ => None,
        });
        let Some(found) = found else {
            return Err(match registry.engine(root, end)? {
                Some(_) => Refusal::Conflict,
                None => Refusal::NotRegistered,
            });
        };
        let settings = found.settings.clone();
        // Refreshes `used`; an exact epoch never mints.
        registry.history(&settings, Some(epoch), || unreachable!("exact epoch"), end)?;
        Ok(settings)
    }

    /// The durable turn of the consumer this exact generation names, read
    /// under lifecycle exclusion: the comparison a Fast History turn end
    /// keeps. Never a stamp from the host, never a missing generation.
    fn js_turn(&self, key: &Key, hook: &Hook, end: Instant) -> Result<Stamp> {
        let Action::Prepare(p) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        if p.generation.is_none() {
            return Err(Refusal::Conflict);
        }
        self.lifecycle.exclusive(end, || {
            let consumer = requester(&self.scratch, key, hook, false, end)?;
            let consumer = consumer.ok_or(Refusal::Conflict)?;
            let turn =
                writer::snapshot(&self.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx))
                    .map_err(unavailable)?;
            Ok(turn.stamp(None))
        })
    }
}

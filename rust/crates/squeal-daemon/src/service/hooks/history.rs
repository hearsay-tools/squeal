//! Admission on a live clone without an engine on this root. Only the clone
//! service can construct the access capability. No endpoint or driver here.
use super::*;
use crate::consumers::TurnStamp;

pub struct HistoryAccess<'a>(pub(in crate::service) &'a Service);

pub enum HistoryRequest<'a> {
    /// One registered Fast or Slow step, released before Git and delays.
    StopStep,
    /// A stamp is a compare condition, not authority to restore a receipt.
    Prepare(Option<&'a TurnStamp>),
    /// Poll, cancel and vote must address the book that issued their token.
    Bound(&'a str),
}

impl Binding {
    pub(in crate::service) fn epoch(&self) -> &str {
        &self.route.registration
    }
}
/// A peer-only epoch and its checked driver context. The epoch is never
/// available on a private pair or an engine call.
pub struct History<'a> {
    epoch: &'a str,
    ctx: Call<'a>,
}
impl<'a> std::ops::Deref for History<'a> {
    type Target = Call<'a>;
    fn deref(&self) -> &Self::Target {
        &self.ctx
    }
}
impl<'a> History<'a> {
    pub fn call(&mut self) -> Result<&mut Call<'a>> {
        self.ctx.recheck()?;
        Ok(&mut self.ctx)
    }
    /// Include in the private reply, never in Stats or an engine request.
    pub fn epoch(&self) -> &str {
        self.epoch
    }
}

pub(in crate::service) fn mint() -> Result<String> {
    let nonce = crate::primitives::random_hex().map_err(|_| Refusal::Failed)?;
    Ok(format!("h{nonce}"))
}

impl HistoryAccess<'_> {
    /// Supply the original trusted settings on each call. Encode inside the
    /// callback so the final check covers projection. Never wait for output
    /// here or launch children in this temporary environment.
    pub fn admit(
        &self,
        settings: &Settings,
        hook: &Hook,
        request: HistoryRequest<'_>,
        end: Instant,
        driver: impl FnOnce(&mut History<'_>) -> Reply,
    ) -> Reply {
        self.admit_with(settings, hook, request, None, end, driver)
    }

    /// A resumed Prepare must find its original binding, never mint one.
    /// Keep the typed local result behind the same final admission fence.
    pub(super) fn admit_with<T>(
        &self,
        settings: &Settings,
        hook: &Hook,
        request: HistoryRequest<'_>,
        required_epoch: Option<&str>,
        end: Instant,
        driver: impl FnOnce(&mut History<'_>) -> Result<T>,
    ) -> Result<T> {
        registry::check(end)?;
        let key = validate(settings, hook)?;
        self.admit_key(key, settings, hook, request, required_epoch, end, driver)
    }

    /// 032-384: the same admission, for Pi and OpenCode when `js` (tag 18
    /// and its Fast continuation), else exactly `admit_with`.
    #[allow(clippy::too_many_arguments)] // admit_with plus the validator choice.
    pub(super) fn admit_as<T>(
        &self,
        js: bool,
        settings: &Settings,
        hook: &Hook,
        request: HistoryRequest<'_>,
        required_epoch: Option<&str>,
        end: Instant,
        driver: impl FnOnce(&mut History<'_>) -> Result<T>,
    ) -> Result<T> {
        if !js {
            return self.admit_with(settings, hook, request, required_epoch, end, driver);
        }
        registry::check(end)?;
        let key = key(settings, hook, JS)?;
        self.admit_key(key, settings, hook, request, required_epoch, end, driver)
    }

    #[allow(clippy::too_many_arguments)] // One private seam for both validators.
    fn admit_key<T>(
        &self,
        key: Key,
        settings: &Settings,
        hook: &Hook,
        request: HistoryRequest<'_>,
        required_epoch: Option<&str>,
        end: Instant,
        driver: impl FnOnce(&mut History<'_>) -> Result<T>,
    ) -> Result<T> {
        let service = self.0;
        service.validate(settings)?;
        let step = matches!(request, HistoryRequest::StopStep);
        // The message is out. Without its vote it would be told again, so a
        // vote waits here too, as long as it may wait for the store.
        let vote = matches!(hook.action, Action::Verdict { .. });
        let end = if vote {
            end.max(Instant::now() + drive::VOTE_STORED)
        } else {
            end
        };
        let (epoch, stamp) = match (&hook.action, request) {
            (Action::Prepare(_), HistoryRequest::StopStep) => (required_epoch, None),
            (
                Action::Prepare(_) | Action::PrepareHanded(_) | Action::PrepareKept(_),
                HistoryRequest::Prepare(stamp),
            ) => (required_epoch, stamp),
            (
                Action::Poll(_) | Action::Cancel(_) | Action::Verdict { .. },
                HistoryRequest::Bound(id),
            ) if required_epoch.is_none() => (Some(id), None),
            _ => return Err(Refusal::Invalid),
        };
        // Entropy and filesystem work never run under the registry mutex.
        let nonce = if epoch.is_none() {
            mint()?
        } else {
            String::new()
        };
        // Claude Code and Codex start both halves together. Take turns for one history
        // step or vote, not across a delay, a Git probe or the wait for Fast's End.
        // Otherwise either bind, comparison or RecordWait can lose to Busy. Only within
        // one session: a vote can wait long for the store.
        let paired = matches!(hook.harness, Harness::Codex | Harness::ClaudeCode)
            && match &hook.action {
                Action::Prepare(p) if step => matches!(
                    p.event,
                    Event::Stop { guarded: false, .. } | Event::StopSlow { guarded: false }
                ),
                Action::Verdict { .. } => hook.agent == "main",
                _ => false,
            };
        // Nor may one of these lose to another session. Refused, the hook before an
        // edit lets the edit through (032-997).
        let waits = paired
            || vote
            || matches!(&hook.action, Action::Prepare(p) | Action::PrepareHanded(p) | Action::PrepareKept(p)
                if matches!(p.event, Event::Before { .. }));
        let found = || service.join_history(settings, epoch, &nonce, end);
        let history = if waits {
            crate::service::in_turn(end, found)
        } else {
            found()
        }?;
        let settings = &history.settings;
        let source = Active::History(history.clone());
        let _step = paired
            .then(|| native::stop_turn(history.stop_turn(&key), end))
            .transpose()?;
        let bind_once = || {
            let pins = bind(
                &service.scratch,
                &history.book,
                &history.route,
                &key,
                hook,
                stamp,
                end,
            )?;
            Ok((pins, history.changes.now(&key)))
        };
        let (pins, changes) = if waits {
            service.lifecycle.live_requester(end, bind_once)
        } else {
            service.lifecycle.exclusive(end, bind_once)
        }?;
        hook_registration::before_engine(&service.scratch, settings, |env| {
            let fence =
                LiveFence::driver(service, &source, &key, hook.harness, pins.as_ref(), changes);
            let check = |_: &Scratch, _: &Path| {
                service
                    .registry
                    .lock()
                    .unwrap()
                    .check_history(&history, end)
                    .map_err(|_| std::io::Error::other("inactive root retired"))
            };
            fence.check(end)?;
            let presence =
                hook_presence::History::peer(&service.scratch, &settings.root, &check, now()?, end)
                    .map_err(unavailable)?;
            let ctx = Call {
                scratch: &service.scratch,
                settings: &history.settings,
                history: Some(presence),
                env,
                owner: &service.lifecycle,
                fence: EventFence::Service(fence),
                book: &history.book,
                key,
                pins,
                deadline: end,
            };
            ctx.recheck()?;
            // Only in the turn of its session is a new offer this step's own.
            let pin = ctx.pins.as_ref().filter(|_| paired).map(|(_, p)| p.clone());
            let before = pin.as_ref().and_then(|p| history.book.held(p));
            let mut admitted = History {
                epoch: history.epoch(),
                ctx,
            };
            let reply = driver(&mut admitted).and_then(|reply| {
                admitted.ctx.recheck()?;
                Ok(reply)
            });
            if let (Err(_), Some(pin)) = (&reply, &pin) {
                history.book.withdraw_offer(pin, before.as_ref());
            }
            reply
        })
    }
}

pub(in crate::service) fn validate(settings: &Settings, hook: &Hook) -> Result<Key> {
    key(
        settings,
        hook,
        &[Harness::ClaudeCode, Harness::Codex, Harness::Antigravity],
    )
}

/// The JS hosts on the private History route (032-384).
pub(super) const JS: &[Harness] = &[Harness::Pi, Harness::OpenCode];

pub(super) fn key(settings: &Settings, hook: &Hook, allowed: &[Harness]) -> Result<Key> {
    if !allowed.contains(&hook.harness) {
        return Err(Refusal::Invalid);
    }
    hook.encode()?;
    settings.validate_literals()?;
    Key::new(
        &squeal_store::layout::worktree_id_of_real_path(
            settings.root.to_str().ok_or(Refusal::Invalid)?,
        ),
        hook.session.as_str().ok_or(Refusal::Invalid)?,
        hook.agent.as_str().ok_or(Refusal::Invalid)?,
    )
    .map_err(|_| Refusal::Invalid)
}

pub(super) fn bind(
    scratch: &Scratch,
    book: &Book,
    route: &Route,
    key: &Key,
    hook: &Hook,
    stamp: Option<&TurnStamp>,
    end: Instant,
) -> Result<Option<Pins>> {
    let Some(consumer) = requester(scratch, key, hook, false, end)? else {
        return if stamp.is_none() {
            Ok(None)
        } else {
            Err(Refusal::Conflict)
        };
    };
    let pin = resolve(
        book,
        route,
        &consumer,
        hook.harness,
        matches!(
            hook.action,
            Action::Prepare(_) | Action::PrepareHanded(_) | Action::PrepareKept(_)
        ),
    )?;
    // Resolve first. A prompt between a previous read and resolution could
    // otherwise attach the old observation to its new, perfectly valid pin.
    if let Some(expected) = stamp {
        let current = writer::snapshot(scratch, StoreKind::Main, |tx| {
            Ok(consumer.harness(tx)? == hook.harness && consumer.turn_stamp(tx)? == *expected)
        })
        .map_err(|_| Refusal::Failed)?;
        if !current {
            return Err(Refusal::Conflict);
        }
    }
    if tells_last(hook) {
        book.withdraw_vote(&pin);
    }
    book.quiescent(&pin).map_err(refusal)?;
    Ok(Some((consumer, pin)))
}

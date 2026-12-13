//! Admission on a live clone without an engine on this root. Only the clone
//! service can construct the access capability. No endpoint or driver here.
use super::*;
use crate::consumers::TurnStamp;
use std::io::Read;

pub struct HistoryAccess<'a>(pub(in crate::service) &'a Service);

pub enum HistoryRequest<'a> {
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
    let mut nonce = [0; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut nonce))
        .map_err(|_| Refusal::Failed)?;
    Ok(format!("h{:032x}", u128::from_be_bytes(nonce)))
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
        let service = self.0;
        registry::check(end)?;
        let key = validate(settings, hook)?;
        service.validate(settings)?;
        let (epoch, stamp) = match (&hook.action, request) {
            (Action::Prepare(_) | Action::PrepareKept(_), HistoryRequest::Prepare(stamp)) => {
                (required_epoch, stamp)
            }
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
        let history = service.registry.lock().unwrap().history(
            settings,
            epoch,
            || Binding::new(service, settings.clone(), nonce),
            end,
        )?;
        let source = Active::History(history.clone());
        let (pins, changes) = service.lifecycle.exclusive(end, || {
            let pins = bind(
                &service.scratch,
                &history.book,
                &history.route,
                &key,
                hook,
                stamp,
                end,
            )?;
            Ok((pins, history.changes.load(Ordering::Acquire)))
        })?;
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
            let mut admitted = History {
                epoch: history.epoch(),
                ctx,
            };
            let reply = driver(&mut admitted)?;
            admitted.ctx.recheck()?;
            Ok(reply)
        })
    }
}

pub(in crate::service) fn validate(settings: &Settings, hook: &Hook) -> Result<Key> {
    if !matches!(
        hook.harness,
        Harness::ClaudeCode | Harness::Codex | Harness::Antigravity
    ) {
        return Err(Refusal::Invalid);
    }
    hook.encode()?;
    settings.check_size().map_err(|_| Refusal::TooLarge)?;
    if [
        &settings.root,
        &settings.home,
        &settings.bundle,
        &settings.git,
        &settings.node,
    ]
    .iter()
    .any(|path| !path.is_absolute())
        || settings
            .env
            .iter()
            .any(|(k, v)| k.is_empty() || k.to_str().is_none() || v.to_str().is_none())
    {
        return Err(Refusal::Invalid);
    }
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
        matches!(hook.action, Action::Prepare(_) | Action::PrepareKept(_)),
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
    book.quiescent(&pin).map_err(refusal)?;
    Ok(Some((consumer, pin)))
}

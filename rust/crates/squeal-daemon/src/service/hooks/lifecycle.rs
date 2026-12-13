use super::*;
use crate::{
    hook_registration::Inputs,
    lifecycle::{Open, OpenPrior, OpenTarget},
};
use squeal_hooks::{Lifecycle, LifecycleReply, header::Rest};
use squeal_presence::{DaemonView, Down, MarkedStart, StartMark};

impl Engine {
    pub(super) fn presence(&self, service: &Service, at: i64) -> Result<Presence> {
        // A published loop observation is a heartbeat, not validation.
        let obs = match self.handle.last() {
            Ok(obs) => obs,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                return Ok(Presence::down(Down {
                    starting: Some(MarkedStart {
                        since: self.started as f64,
                        mark: StartMark::Start,
                    }),
                    start_slow: at.saturating_sub(self.started) as f64
                        > squeal_presence::DAEMON_START_SLOW_MS,
                    ..Down::default()
                }));
            }
            Err(e) => return Err(unavailable(e)),
        };
        let last = service.origin.saturating_add(obs.at_ms as i64).min(at);
        // The TS default heartbeat is five seconds. An overdue observation
        // proves neither a responsive engine nor a common down view.
        if at.saturating_sub(last) > 5_000 * squeal_presence::HEARTBEAT_GRACE_INTERVALS {
            return Err(Refusal::Unavailable);
        }
        let header = DaemonView::Alive {
            last_heartbeat_at: last,
            stopping: None,
            short: None,
            late: None,
        };
        Ok(Presence {
            header: header.clone(),
            news: header,
            edit_down: None,
            rest: Rest::None,
            started: Some(self.started),
            version: Some(crate::VERSION.into()),
            scanned: obs.ready,
        })
    }
}

impl OpenTarget<'_> {
    fn matches(self, engine: Option<&Engine>, history: Option<&Binding>) -> bool {
        match self {
            Self::Engine(id) => engine.is_some_and(|e| e.handle.incarnation() == id),
            Self::Inactive { history: expected } => {
                engine.is_none()
                    && expected.is_none_or(|id| history.is_some_and(|h| h.epoch() == id))
            }
        }
    }
}

impl Service {
    pub(in crate::service) fn lifecycle(
        &self,
        root: &Path,
        supplied: Option<&Settings>,
        hook: &Hook<Lifecycle>,
        end: Instant,
    ) -> Reply {
        self.lifecycle_with(root, supplied, hook, None, end)
    }

    /// For checked tag 11 supply both the original literal settings and
    /// Some((target, prior)). The old unpinned routes still use `lifecycle`.
    pub(in crate::service) fn lifecycle_with(
        &self,
        root: &Path,
        supplied: Option<&Settings>,
        hook: &Hook<Lifecycle>,
        check: Option<(OpenTarget<'_>, &OpenPrior)>,
        end: Instant,
    ) -> Reply {
        let (engine, history);
        let mut fence = LiveFence::new(self, None, hook.harness);
        fence.reserve(end)?;
        if !matches!(hook.action, Lifecycle::Open { .. }) {
            if check.is_some() {
                return Err(Refusal::Invalid);
            }
            let reply = hook_registration::handle(
                &self.lifecycle,
                &mut fence,
                root,
                hook,
                now()?,
                None,
                end,
            )?
            .encode()?;
            fence.check(end)?;
            return Ok(reply);
        }
        // The reservation excludes engine and history transitions until
        // projection. Do not retain the map lock over seeding or the drain.
        (engine, history) = {
            let mut registry = self.registry.lock().unwrap();
            let engine = registry.engine(root, end)?;
            let history = if engine.is_none() {
                registry.bindings().into_iter().find_map(|b| match b {
                    Active::History(h) if h.settings.root.as_os_str() == root.as_os_str() => {
                        Some(h)
                    }
                    _ => None,
                })
            } else {
                None
            };
            (engine, history)
        };
        let binding = engine.as_deref().map(|e| &e.binding).or(history.as_deref());
        if supplied.is_some_and(|s| {
            s.root.as_os_str() != root.as_os_str() || binding.is_some_and(|b| b.settings != *s)
        }) {
            return Err(Refusal::Conflict);
        }
        fence.engine = engine.as_deref();
        let op = if let Some((target, prior)) = check {
            supplied
                .ok_or(Refusal::Invalid)?
                .check_size()
                .map_err(|_| Refusal::Invalid)?;
            if !target.matches(engine.as_deref(), history.as_deref()) {
                return Err(Refusal::Conflict);
            }
            fence.history = history.as_deref();
            Open::Checked(hook, prior)
        } else {
            Open::Request(hook)
        };
        let result = if let Some(e) = &engine {
            self.validate(&e.settings)?;
            let at = now()?;
            let env = hook_registration::environment(&self.scratch, &e.settings, e.handle.temp())?;
            hook_registration::request(
                &self.lifecycle,
                &mut fence,
                op,
                at,
                Inputs {
                    scratch: &self.scratch,
                    env: &env,
                    presence: e.presence(self, at)?,
                },
                None,
                end,
            )
        } else {
            let settings = supplied.ok_or(Refusal::NotRegistered)?;
            self.open_inactive(&mut fence, settings, op, history.as_deref(), end)
        }?;
        let reply = result.encode()?;
        fence.check(end)?;
        if let (Some(b), Some((_, p))) = (binding, fence.bound.as_ref()) {
            if check.is_some() {
                b.book.quiescent(p).map_err(refusal)?;
            } else {
                b.book.current(p).map_err(refusal)?;
            }
        }
        Ok(reply)
    }

    fn open_inactive(
        &self,
        fence: &mut LiveFence<'_>,
        settings: &Settings,
        op: Open<'_>,
        history: Option<&Binding>,
        end: Instant,
    ) -> Result<LifecycleReply> {
        self.validate(settings)?;
        let check = |_: &Scratch, path: &Path| {
            let mut registry = self.registry.lock().unwrap();
            let valid = match history {
                Some(binding) => registry.check_history(binding, end).is_ok(),
                None => matches!(registry.engine(path, end), Ok(None)),
            };
            if registry.changing && valid {
                Ok(())
            } else {
                Err(std::io::Error::other("inactive root lost"))
            }
        };
        crate::lifecycle::open_inactive(&self.lifecycle, fence, settings, op, end, |at| {
            hook_presence::History::peer(&self.scratch, &settings.root, &check, at, end)
        })
    }
}

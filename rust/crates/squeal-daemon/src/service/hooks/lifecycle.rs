use super::*;
use crate::{
    hook_registration::Inputs,
    lifecycle::{Open, OpenPrior, OpenTarget},
};
use squeal_hooks::{Lifecycle, LifecycleReply, header::Rest};
use squeal_presence::{DaemonView, Down, MarkedStart, StartMark};

impl Engine {
    pub(in crate::service) fn presence(&self, at: i64) -> Result<Presence> {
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
        let last = self.handle.looked(&obs, at);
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
            #[cfg(test)]
            scanned: (obs.ready || obs.stands) && !crate::hook_read::LOOKING.take(),
            #[cfg(not(test))]
            scanned: obs.ready || obs.stands,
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

    /// 032-384 tag 19: a Pi or OpenCode Open on the exact engine
    /// registration or History epoch its bind returned, checked under the
    /// same reservation as the Open. History uses that binding's settings.
    pub(in crate::service) fn pinned_open(
        &self,
        root: &Path,
        target: &str,
        hook: &Hook<Lifecycle>,
        end: Instant,
    ) -> Reply {
        if !matches!(hook.harness, Harness::Pi | Harness::OpenCode)
            || !matches!(hook.action, Lifecycle::Open { .. })
        {
            return Err(Refusal::Invalid);
        }
        let pin = if target.starts_with('h') {
            OpenTarget::Inactive {
                history: Some(target),
            }
        } else {
            OpenTarget::Engine(target)
        };
        let reply = self.open_with(root, None, hook, None, Some(pin), end)?;
        #[cfg(test)]
        if let Some(cut) = super::bind::cut::OPENED.take() {
            cut(self);
        }
        Ok(reply)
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
        self.open_with(root, supplied, hook, check, None, end)
    }

    fn open_with(
        &self,
        root: &Path,
        supplied: Option<&Settings>,
        hook: &Hook<Lifecycle>,
        check: Option<(OpenTarget<'_>, &OpenPrior)>,
        pin: Option<OpenTarget<'_>>,
        end: Instant,
    ) -> Reply {
        let (engine, history);
        // 032-384: a JS host ends only its exact generation. A null end is
        // refused before any reservation, revoke or write; a stale one stays
        // the departure's Conflict. Shell harnesses keep the null end.
        if matches!(hook.harness, Harness::Pi | Harness::OpenCode)
            && matches!(
                hook.action,
                Lifecycle::EndSession { generation: None }
                    | Lifecycle::EndConsumer { generation: None }
            )
        {
            return Err(Refusal::Invalid);
        }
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
            // A pin is exact under this reservation (032-384).
            if pin.is_some_and(|pin| !pin.matches(engine.as_deref(), history.as_deref())) {
                return Err(Refusal::Conflict);
            }
            (engine, history)
        };
        let pinned = pin.and(history.as_ref()).map(|h| h.settings.clone());
        let supplied = supplied.or(pinned.as_ref());
        if pin.is_some() {
            fence.history = history.as_deref();
        }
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
                    presence: e.presence(at)?,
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
        // 032-384: an admitted pinned History Open is a use, refreshed under
        // this same reservation, so no reaper tick fits between the commit
        // and the refresh, and no other reservation can make it Busy.
        if let (Some(_), Some(h)) = (pin, history.as_deref()) {
            self.registry.lock().unwrap().use_history(h)?;
        }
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

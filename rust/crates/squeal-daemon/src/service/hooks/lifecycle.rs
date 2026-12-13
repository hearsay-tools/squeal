use super::*;
use crate::hook_registration::Inputs;
use squeal_hooks::{Lifecycle, header::Rest};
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
impl Service {
    pub(in crate::service) fn lifecycle(
        &self,
        root: &Path,
        supplied: Option<&Settings>,
        hook: &Hook<Lifecycle>,
        end: Instant,
    ) -> Reply {
        let engine;
        let mut fence = LiveFence::new(self, None, hook.harness);
        fence.reserve(end)?;
        engine = if matches!(hook.action, Lifecycle::Open { .. }) {
            self.registry.lock().unwrap().engine(root, end)?
        } else {
            None
        };
        fence.engine = engine.as_deref();
        let at = now()?;
        let result = if !matches!(hook.action, Lifecycle::Open { .. }) {
            hook_registration::handle(&self.lifecycle, &mut fence, root, hook, at, None, end)
        } else if let Some(e) = &engine {
            if supplied.is_some_and(|s| s != &e.settings) {
                return Err(Refusal::Conflict);
            }
            self.validate(&e.settings)?;
            let env = hook_registration::environment(&self.scratch, &e.settings, e.handle.temp())?;
            hook_registration::handle(
                &self.lifecycle,
                &mut fence,
                root,
                hook,
                at,
                Some(Inputs {
                    scratch: &self.scratch,
                    env: &env,
                    presence: e.presence(self, at)?,
                }),
                end,
            )
        } else {
            let settings = supplied.ok_or(Refusal::NotRegistered)?;
            self.validate(settings)?;
            // The transition reservation covers the exact absence check and
            // the entire Open. Never hold the map over a presence or DB read.
            let check = |_: &Scratch, path: &Path| {
                let mut registry = self.registry.lock().unwrap();
                if registry.changing && matches!(registry.engine(path, end), Ok(None)) {
                    Ok(())
                } else {
                    Err(std::io::Error::other("inactive root lost"))
                }
            };
            crate::lifecycle::open_inactive(
                &self.lifecycle,
                &mut fence,
                settings,
                hook,
                end,
                |at| hook_presence::History::peer(&self.scratch, root, &check, at, end),
            )
        }?;
        let reply = result.encode()?;
        fence.check(end)?;
        if let (Some(e), Some((_, p))) = (engine.as_ref(), fence.bound.as_ref()) {
            e.book.current(p).map_err(refusal)?;
        }
        Ok(reply)
    }
}

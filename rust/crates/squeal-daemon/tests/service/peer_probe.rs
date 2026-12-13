//! The adapter tests inspect the typed delay without issuing a service token.
use super::*;
use crate::socket::{Reply, native::Route};
use hooks::{peer_fast, peer_idle};
use std::ops::ControlFlow;

struct Probe<W, E>(Option<W>, Option<E>);
impl<W: FnOnce() -> bool, E: FnOnce(Option<Route>, squeal_hooks::Reply) -> Reply>
    hooks::observations::Output for Probe<W, E>
{
    type Delay = u32;
    fn win(&mut self) -> bool {
        self.0.take().unwrap()()
    }
    fn answer(&mut self, route: Route, reply: squeal_hooks::Reply) -> Reply {
        self.1.take().unwrap()(Some(route), reply)
    }
    fn delay(&mut self, ms: u32) -> Result<u32, Refusal> {
        assert!((1..=squeal_hooks::MAX_POLL_MS).contains(&ms));
        Ok(ms)
    }
}

impl Service {
    pub(super) fn peer_fast(
        &self,
        settings: &Settings,
        hook: &Hook,
        input: peer_fast::Input,
        end: Instant,
        win: impl FnOnce() -> bool,
        encode: impl FnOnce(Option<Route>, squeal_hooks::Reply) -> Reply,
    ) -> Result<ControlFlow<Value, (peer_fast::Resume, u32)>, Refusal> {
        self.peer_fast_step(
            settings,
            hook,
            input,
            end,
            &mut Probe(Some(win), Some(encode)),
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn peer_idle(
        &self,
        settings: &Settings,
        hook: &Hook,
        input: peer_idle::IdleInput,
        engine: Option<&str>,
        end: Instant,
        win: impl FnOnce() -> bool,
        encode: impl FnOnce(Option<Route>, squeal_hooks::Reply) -> Reply,
    ) -> Result<ControlFlow<Value, (peer_idle::IdleResume, u32)>, Refusal> {
        self.peer_idle_step(
            settings,
            hook,
            input,
            engine,
            end,
            &mut Probe(Some(win), Some(encode)),
        )
    }
}

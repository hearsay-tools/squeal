use super::{
    TOKEN,
    fixture::Fixture,
    socket::{
        Request,
        native::{Operation, Prior, Stamp},
    },
};
use squeal_hooks::{Action, Event, Generation};
use std::time::SystemTime;

pub(super) fn slow_request(f: &Fixture) -> Request {
    let mut request = f.start();
    let Request::Native { op, hook, .. } = &mut request else {
        unreachable!()
    };
    *op = Operation::Admit {
        engine: None,
        prior: Prior::Expected(Stamp {
            generation: Generation(format!("g{TOKEN}")),
            turn: 7,
            leave: None,
        }),
    };
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = SystemTime::UNIX_EPOCH.elapsed().unwrap().as_millis() as i64;
    p.event = Event::StopSlow { guarded: false };
    request
}

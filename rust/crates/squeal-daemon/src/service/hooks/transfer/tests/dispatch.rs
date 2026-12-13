use super::*;
use crate::socket::{
    Reply, Request,
    native::Route,
    transfer::{Finish, FinishReply, Frame, Incoming, Message, Open, read_echo},
};

impl Case {
    fn dispatch(&self, message: Message, by: Instant) -> Reply {
        let clone = self.service.scratch.clone_id();
        let bytes = message.encode(clone, SERVER, 0, 2000).unwrap();
        let frame = Frame::parse(&bytes, clone, SERVER, 0).unwrap();
        let req = Request::Transfer(Incoming(Ok(frame.decode().unwrap())));
        self.service.dispatch(req, by)
    }

    fn start(&self, by: Instant) -> Result<Nonce> {
        let child = Frozen::new(
            self.original.binding(),
            SERVER,
            &self.bytes,
            self.b,
            Window::new(Instant::now(), by).unwrap(),
        )
        .unwrap();
        let open = Open {
            settings: self.settings.clone(),
            hook: self.hook.clone(),
            clock: read_clock(&self.clock).unwrap(),
            secret: self.a,
            opening: child.opening(),
        };
        let echo = self.dispatch(Message::Open(Box::new(open)), by)?;
        Ok(child
            .answer(SERVER, read_echo(&echo).unwrap())
            .unwrap()
            .nonce)
    }

    fn complete(&self, nonce: Nonce) -> Reply {
        self.dispatch(
            Message::Finish(Finish {
                nonce,
                secret: self.b,
                progress: self.bytes.clone(),
            }),
            end(),
        )
    }
}

#[test]
fn peer_finish_uses_the_retained_wait_once() {
    let mut c = Case::new();
    let clock = read_clock(&c.clock).unwrap();
    let machine = Slow::begin(
        c.hook.harness,
        clock.started_ms,
        0,
        120_000.0,
        &Required {
            tests: &["suite"],
            ..Default::default()
        },
    )
    .unwrap();
    c.bytes = c
        .original
        .freeze(machine, None, None, clock.resume(clock.origin_ns).unwrap())
        .unwrap();
    let prior = c.service.writers[0].stats().submitted;
    let n = c.start(end()).unwrap();
    let reply = c.complete(n).unwrap();
    assert!(matches!(c.complete(n), Err(Refusal::Conflict)));
    assert_eq!(c.service.writers[0].stats().submitted, prior + 1);
    let decoded = FinishReply {
        hook: &c.hook,
        stamp: &c.stamp,
        route: &Route::Unbound,
    }
    .decode(&reply)
    .unwrap();
    assert!(matches!(decoded, squeal_hooks::Reply::Pending { .. }));
}

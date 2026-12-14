use super::*;
use crate::socket::{
    Reply, Request,
    native::Route,
    transfer::{Finish, FinishReply, Frame, Incoming, Message, Open, read_echo},
};

impl Case {
    // Match the root's required-group budget, unlike 220's proof-only cases.
    fn ready() -> Self {
        Self::issue(1, 120_000.0, SERVER).0
    }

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

    fn reserve(&self, n: usize) -> Vec<Reservation> {
        (0..n)
            .map(|_| {
                self.service
                    .reserve_observer(&self.settings, &self.hook, &self.clock, end())
                    .unwrap()
            })
            .collect()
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
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let c = Case::ready();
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

#[test]
fn first_engine_can_receive_a_peer_or_its_own_opening() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for initially_registered in [false, true] {
        let c = Case::ready();
        let id = initially_registered.then(|| c.register());
        let n = c.start(end()).unwrap();
        let route = Route::Engine(id.unwrap_or_else(|| c.register()));
        let value = c.complete(n).unwrap();
        let decoded = FinishReply {
            hook: &c.hook,
            stamp: &c.stamp,
            route: &route,
        }
        .decode(&value)
        .unwrap();
        assert!(matches!(decoded, squeal_hooks::Reply::Pending { .. }));
        assert!(matches!(c.complete(n), Err(Refusal::Conflict)));
    }
}

#[test]
fn replacing_the_selected_engine_consumes_but_cannot_retarget() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let c = Case::ready();
    let id = c.register();
    let n = c.start(end()).unwrap();
    c.service.unregister(&c.settings.root, &id, end()).unwrap();
    assert_ne!(id, c.register());
    assert!(matches!(c.complete(n), Err(Refusal::Conflict)));
    assert!(matches!(c.complete(n), Err(Refusal::Conflict)));
}

#[test]
fn malformed_material_spends_the_recognized_nonce_and_frees_capacity() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let c = Case::ready();
    let n = c.start(end()).unwrap();
    // The 233 codec delivers a recognizable but malformed Finish this way.
    let malformed = Request::Transfer(Incoming(Err(n)));
    let _others = c.reserve(31);
    let before = c.service.writers[0].stats().submitted;
    assert!(matches!(c.start(end()), Err(Refusal::Busy)));
    assert_eq!(before, c.service.writers[0].stats().submitted);
    assert!(matches!(
        c.service.dispatch(malformed, end()),
        Err(Refusal::Invalid)
    ));
    let _freed = c.reserve(1);
    assert!(matches!(c.complete(n), Err(Refusal::Conflict)));
}

#[test]
fn invalid_fixture_id_disables_the_receiver_before_burn() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let c = Case::issue(1, 120_000.0, "test").0;
    let before = c.service.writers[0].stats().submitted;
    assert!(matches!(c.start(end()), Err(Refusal::Unavailable)));
    assert_eq!(before, c.service.writers[0].stats().submitted);
}

#[test]
fn expired_packet_or_altered_progress_spends_even_an_unexpired_opening() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for expired in [true, false] {
        let c = Case::ready();
        let n = c.start(end()).unwrap();
        let mut progress = c.bytes.clone();
        let by = if expired {
            Instant::now()
        } else {
            progress[0] ^= 1;
            end()
        };
        let result = c.dispatch(
            Message::Finish(Finish {
                nonce: n,
                secret: c.b,
                progress,
            }),
            by,
        );
        assert!(matches!(
            (expired, result),
            (true, Err(Refusal::Unavailable)) | (false, Err(Refusal::Conflict))
        ));
        assert!(matches!(c.complete(n), Err(Refusal::Conflict)));
    }
}

#[test]
fn a_turn_change_after_open_cannot_restore_on_the_new_turn() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let c = Case::ready();
    let n = c.start(end()).unwrap();
    c.peer(end(), |ctx| {
        let (consumer, pin) = ctx.pins.as_ref().unwrap();
        let next = ctx
            .book
            .immediate(pin, consumer, settlement::Action::Prompt, end(), |_| {
                Ok(true)
            })
            .unwrap();
        ctx.advance(next)
    })
    .unwrap();
    assert!(matches!(c.complete(n), Err(Refusal::Conflict)));
    assert!(matches!(c.complete(n), Err(Refusal::Conflict)));
}

#[test]
fn changed_literal_prior_is_not_the_issued_event() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let mut c = Case::ready();
    c.settings.home.push(".");
    assert!(matches!(c.start(end()), Err(Refusal::Conflict)));
}

#[test]
fn thirty_two_lost_finishes_release_capacity_by_the_last_open_deadline() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (mut c, more) = Case::issue(32, 120_000.0, SERVER);
    c.register();
    // Each event has its own two-second window. Don't turn this into a
    // requirement that 32 sequential writer transactions fit in one window.
    c.start(end()).unwrap();
    let mut more = more.into_iter();
    let final_issue = more.next_back().unwrap();
    for issue in more {
        c.a = issue.a;
        c.b = issue.b;
        c.start(end()).unwrap();
    }
    c.a = final_issue.a;
    c.b = final_issue.b;
    let by = Instant::now() + Duration::from_secs(2);
    let last = c.start(by).unwrap();
    std::thread::sleep(by.saturating_duration_since(Instant::now()));
    let _all = c.reserve(32);
    assert!(matches!(c.complete(last), Err(Refusal::Conflict)));
}

// 220 proof probes stop before dispatch. 223 tests supply their own checkout.
impl Transfers {
    pub(super) fn finish(
        &self,
        server: &str,
        nonce: Nonce,
        material: Option<([u8; 32], &[u8])>,
    ) -> Result<Finished> {
        self.redeem(server, nonce, material)
            .map(|(_, finished)| finished)
    }
}

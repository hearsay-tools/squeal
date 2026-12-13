//! The exact 150 result, not a reading from the gap before 144 removes the child.
use super::*;
use squeal_daemon::{
    lifecycle::{Fence, Owner, Scope},
    socket::Refusal,
};

struct Live<'a> {
    rig: &'a Rig,
    accepted: Pin,
    child: &'a consumers::Pin,
    departed: bool,
}

impl Fence for Live<'_> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, _: Instant) -> Result<(), Refusal> {
        assert!(matches!(scope, Scope::One(key) if key == self.child.key()));
        self.rig.book.revoke(&self.accepted).unwrap();
        self.rig.book.drain().unwrap();
        Ok(())
    }
    fn bind(&mut self, _: &consumers::Pin) -> Result<(), Refusal> {
        panic!("a departure must not rebind")
    }
    fn departed(&mut self, pins: &[consumers::Pin]) -> Result<(), Refusal> {
        assert!(pins == std::slice::from_ref(self.child));
        self.departed = true;
        Ok(())
    }
}

#[test]
fn final_removal_uses_the_voted_stamp_even_if_the_turn_has_not_moved() {
    for race in [None, Some(Action::Resume), Some(Action::Leaving(Some(3)))] {
        let r = Rig::new();
        let (p, c) = paid_agent(&r, "child");
        let stamp = mark(&r, &p, &c);
        let id = offer(&r, &p, &c, stamp, false);
        let settled = r.book.verdict(&p, &id, true, 5, end()).unwrap().unwrap();
        assert!(settled.end_child);
        let voted = settled.leave.unwrap();
        assert!(voted == stamp);
        let stale = race.is_some();
        if let Some(action) = race {
            let after = r
                .book
                .immediate(&settled.pin, &c, action, end(), |_| Ok(true))
                .unwrap();
            assert_eq!(settled.pin.turn(), after.turn());
            assert!(!r.read(|tx| voted.current(tx, &c)));
        }
        let mut fence = Live {
            rig: &r,
            accepted: settled.pin,
            child: &c,
            departed: false,
        };
        let root = r._dir.path().canonicalize().unwrap();
        let result = Owner::new(&r.scratch, &r.writers, |_, _| Ok(())).end_marked_child(
            &root,
            (&c, &voted),
            Harness::ClaudeCode,
            6,
            &mut fence,
            end(),
        );
        assert_eq!(
            result,
            if stale {
                Err(Refusal::Conflict)
            } else {
                Ok(())
            }
        );
        assert_eq!(fence.departed, !stale);
        assert_eq!(r.read(|tx| c.current(tx)), stale);
        if stale {
            assert_news(&r, &c, true);
            let lease = r.book.reserve(&fence.accepted, end()).unwrap();
            r.book.release(lease).unwrap();
        }
    }
}

#[test]
fn replacement_generation_at_the_same_time_never_inherits_a_departure() {
    for accepted in [false, true] {
        let r = Rig::new();
        let (p, c) = paid_agent(&r, "child");
        let stamp = mark(&r, &p, &c);
        let id = offer(&r, &p, &c, stamp, false);
        let settled = accepted.then(|| r.book.verdict(&p, &id, true, 5, end()).unwrap().unwrap());
        r.book
            .revoke(settled.as_ref().map_or(&p, |s| &s.pin))
            .unwrap();
        r.book.drain().unwrap();
        let (current, child) = r.register_agent("a", "child");
        assert_eq!(c.registered_at(), child.registered_at());
        assert!(c.generation() != child.generation());
        let replacement = mark(&r, &current, &child);
        assert!(matches!(
            r.book.verdict(&current, &id, true, 5, end()),
            Err(Error::Stale)
        ));
        if let Some(s) = settled {
            let root = r._dir.path().canonicalize().unwrap();
            let mut fence = Live {
                rig: &r,
                accepted: s.pin,
                child: &c,
                departed: false,
            };
            assert_eq!(
                Owner::new(&r.scratch, &r.writers, |_, _| Ok(())).end_marked_child(
                    &root,
                    (&c, &s.leave.unwrap()),
                    Harness::ClaudeCode,
                    6,
                    &mut fence,
                    end(),
                ),
                Err(Refusal::Conflict)
            );
        }
        assert!(r.read(|tx| replacement.current(tx, &child)));
    }
}

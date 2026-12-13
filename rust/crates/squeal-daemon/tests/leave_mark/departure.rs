use super::*;
use squeal_daemon::{
    lifecycle::{Fence, Owner, Scope},
    socket::Refusal,
};

// Stand in for 109: no other writer gets in after drain. Simulate a last
// accepted job between the lifecycle snapshot and the final removing job.
struct Drain<'a> {
    rig: &'a Rig,
    pin: Pin,
    child: &'a consumers::Pin,
    last: Option<Box<dyn FnOnce() + 'a>>,
    drained: bool,
    departed: bool,
}
impl Fence for Drain<'_> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, _: Instant) -> Result<(), Refusal> {
        assert!(matches!(scope, Scope::One(key) if key == self.child.key()));
        assert!(!self.drained);
        self.rig.book.revoke(&self.pin).unwrap();
        if let Some(last) = self.last.take() {
            last();
        }
        self.rig.book.drain().unwrap();
        self.drained = true;
        Ok(())
    }
    fn bind(&mut self, _: &consumers::Pin) -> Result<(), Refusal> {
        panic!("never adopt a raced successor")
    }
    fn departed(&mut self, pins: &[consumers::Pin]) -> Result<(), Refusal> {
        assert!(self.drained && pins == std::slice::from_ref(self.child));
        self.departed = true;
        Ok(())
    }
}

impl Rig {
    fn drain<'a>(&'a self, p: Pin, c: &'a consumers::Pin) -> Drain<'a> {
        Drain {
            rig: self,
            pin: p,
            child: c,
            last: None,
            drained: false,
            departed: false,
        }
    }
    fn depart(&self, stamp: LeaveStamp, fence: &mut Drain<'_>) -> Result<(), Refusal> {
        Owner::new(&self.scratch, &self.writers, |_, _| Ok(())).end_marked_child(
            &self.root,
            (fence.child, &stamp),
            Harness::ClaudeCode,
            6,
            fence,
            end(),
        )
    }
    fn accept(&self, p: &Pin, c: &consumers::Pin, stamp: LeaveStamp) -> Pin {
        let lease = self.book.reserve(p, end()).unwrap();
        let bundle = self.read(|tx| {
            let mut b = Bundle::new(c).heard_at_stop(tx, true)?;
            let prior = c.read(tx, Slot::Leaving)?;
            assert!(prior.leave_stamp() == Some(stamp));
            b.patches.push(prior.guard());
            Ok(b.end_child_after_acceptance())
        });
        let report = self.book.offer(lease, bundle).unwrap();
        let settled = self
            .book
            .verdict(p, &report, true, 4, end())
            .unwrap()
            .unwrap();
        assert!(settled.end_child);
        settled.pin
    }
}

#[test]
fn positive_vote_does_not_authorize_departure_after_active_resume_or_remark() {
    for action in [Action::Resume, Action::Leaving(Some(3))] {
        let r = Rig::new();
        let (p, c) = r.register("child");
        let stamp = r.mark(&c);
        let accepted = r.accept(&p, &c, stamp);
        let after = r
            .book
            .immediate(&accepted, &c, action, end(), |_| Ok(true))
            .unwrap();
        assert_eq!(accepted.turn(), after.turn());
        let mut fence = r.drain(accepted, &c);
        assert_eq!(r.depart(stamp, &mut fence), Err(Refusal::Conflict));
        assert!(!fence.drained && !fence.departed);
        assert!(r.read(|tx| c.current(tx)));
        assert!(!r.read(|tx| stamp.current(tx, &c)));
    }
}

#[test]
fn final_job_rechecks_mark_and_generation_after_revocation() {
    for replace in [false, true] {
        let r = Rig::new();
        let (p, c) = r.register("child");
        let old = r.mark(&c);
        let mut fence = r.drain(p, &c);
        let child = c.clone();
        let rig = &r;
        fence.last = Some(Box::new(move || {
            rig.write(move |tx| {
                let next = if replace {
                    let next = consumers::open(
                        tx,
                        child.key(),
                        &Origin::Start { source: None },
                        &Facts::new(1, Harness::ClaudeCode),
                    )?
                    .consumer;
                    assert!(next.leave_stamp(tx)?.is_none());
                    next
                } else {
                    child.clone()
                };
                next.mark_leaving(tx, 3)?;
                Ok(())
            })
        }));
        assert_eq!(r.depart(old, &mut fence), Err(Refusal::Conflict));
        assert!(fence.drained && !fence.departed);
        assert!(r.book.reserve(&fence.pin, end()).is_err());
        r.read(|tx| {
            let next = c.key().resolve(tx)?.unwrap();
            assert_eq!(next != c, replace);
            let fresh = next.leave_stamp(tx)?.unwrap();
            assert!(fresh != old && fresh.at() == old.at());
            Ok(())
        });
    }
}

#[test]
fn only_the_marked_child_departs_and_loses_both_slots() {
    let r = Rig::new();
    let (main_pin, main) = r.register("main");
    let mut invalid = r.drain(main_pin, &main);
    assert_eq!(r.depart(r.mark(&main), &mut invalid), Err(Refusal::Invalid));
    assert!(!invalid.drained);
    let (_, sibling) = r.register("peer");
    let other = r.mark(&sibling);
    let (p, c) = r.register("child");
    let stamp = r.mark(&c);
    let mut fence = r.drain(r.accept(&p, &c, stamp), &c);
    assert_eq!(r.depart(other, &mut fence), Err(Refusal::Conflict));
    assert!(!fence.drained);
    r.depart(stamp, &mut fence).unwrap();
    assert!(fence.departed);
    r.read(|tx| {
        assert!(!c.current(tx)? && main.current(tx)? && other.current(tx, &sibling)?);
        for prefix in ["leaving:", "dev.consumer-leave:"] {
            let key = format!("{prefix}{}", c.key().identity().worktree_id);
            let row: String =
                tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))?;
            assert!(!row.contains("child"));
            assert!(row.contains("peer"));
        }
        Ok(())
    });
}

#[test]
fn failed_main_cleanup_restores_the_child_and_mark_but_not_its_revoked_receipt() {
    let r = Rig::new();
    let (p, c) = r.register("child");
    let stamp = r.mark(&c);
    let mut fence = r.drain(p, &c);
    let owner = Owner::new(&r.scratch, &r.writers, |tx, pin| {
        assert!(!pin.current(tx)?);
        Err(rusqlite::Error::InvalidQuery)
    });
    assert_eq!(
        owner.end_marked_child(
            &r.root,
            (&c, &stamp),
            Harness::ClaudeCode,
            6,
            &mut fence,
            end()
        ),
        Err(Refusal::Failed)
    );
    assert!(fence.drained && !fence.departed);
    assert!(r.book.reserve(&fence.pin, end()).is_err());
    assert!(r.read(|tx| stamp.current(tx, &c)));
}

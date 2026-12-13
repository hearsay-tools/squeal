use super::*;
use squeal_daemon::receipts::{self, Authority, Route};

struct Live<'a> {
    receipts: Authority<(), ()>,
    owner: &'a Owner,
    scratch: &'a Scratch,
    current: Option<(Pin, receipts::Pin)>,
    revocations: usize,
    departures: usize,
}
impl Fence for Live<'_> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, end: Instant) -> Result<(), Refusal> {
        assert_eq!(self.owner.exclusive(end, || Ok(())), Err(Refusal::Busy));
        if let Some((prior, turn)) = self.current.take() {
            match scope {
                Scope::Session(id) => assert_eq!(id, "s"),
                Scope::One(key) => assert!(prior.key() == key),
            }
            // Old SQL is intact until the last writer has drained.
            writer::snapshot(self.scratch, StoreKind::Main, |tx| {
                assert!(prior.current(tx)?);
                Ok(())
            })
            .unwrap();
            self.receipts.revoke(&turn).unwrap();
            self.receipts.drain().unwrap();
            assert!(matches!(
                self.receipts.synchronize(&turn, end, |_| Ok(())),
                Err(receipts::Error::Stale)
            ));
            self.revocations += 1;
        }
        Ok(())
    }
    fn bind(&mut self, pin: &Pin) -> Result<(), Refusal> {
        writer::snapshot(self.scratch, StoreKind::Main, |tx| {
            assert!(pin.current(tx)?);
            assert!(lifecycle::lines(tx, pin, "display")?.lint.is_some());
            Ok(())
        })
        .unwrap();
        if let Some((old, _)) = &self.current {
            assert!(old == pin);
            return Ok(());
        }
        let c = pin.key().identity();
        let turn = self
            .receipts
            .enroll(Hook {
                harness: Harness::ClaudeCode,
                session: c.session_id.as_str().into(),
                agent: c.agent_id.as_str().into(),
                action: pin.generation().clone(),
            })
            .unwrap();
        self.current = Some((pin.clone(), turn));
        Ok(())
    }
    fn departed(&mut self, pins: &[Pin]) -> Result<(), Refusal> {
        self.departures += pins.len();
        Ok(())
    }
}

#[test]
fn drain_before_replace_bind_after_seeds_and_do_not_revoke_a_kept_view() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let mut live = Live {
        owner: &owner,
        scratch: &scratch,
        current: None,
        revocations: 0,
        departures: 0,
        receipts: Authority::new(
            Route {
                server: guard.incarnation().into(),
                root: root.to_str().unwrap().into(),
                registration: "a".repeat(32),
            },
            &writers,
        ),
    };
    for source in ["startup", "compact", "resume"] {
        owner
            .open(
                &root,
                Open::Request(&start(source)),
                Header,
                sides(),
                &mut live,
                deadline(),
            )
            .unwrap()
            .unwrap();
    }
    assert_eq!(live.revocations, 1);
    let (pin, _) = live.current.as_ref().unwrap();
    let end = Hook {
        action: Lifecycle::EndSession {
            generation: Some(pin.generation().clone()),
        },
        ..start("resume")
    };
    owner.end(&root, &end, 99, &mut live, deadline()).unwrap();
    assert_eq!((live.revocations, live.departures), (2, 1));
    writers.close().unwrap();
}

#[test]
fn unchecked_root_or_stale_scratch_never_dispatches_the_writer() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let (other, _) = fixture();
    let _guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let attempt = |path: &Path| {
        owner.open(
            path,
            Open::Request(&start("resume")),
            Header,
            sides(),
            &mut lifecycle::Offline,
            deadline(),
        )
    };
    assert!(matches!(
        attempt(&other.path().canonicalize().unwrap()),
        Err(Refusal::Invalid)
    ));
    fs::write(root.join(".git/squeal-dev/extra-waiter"), "bad").unwrap();
    assert!(matches!(attempt(&root), Err(Refusal::Invalid)));
    assert_eq!(writers.writer(StoreKind::Main).stats().submitted, 0);
    writers.close().unwrap();
}

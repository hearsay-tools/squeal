//! 032-602: the settings change while runs that have ended wait for their
//! save. The new scheduler knows none of them. The pool is asked after each
//! step, as the daemon does.
use super::discovery::busy::now;
use super::lanes::{PASS, both, file, hold, ran, release};
use super::*;
use squeal_scheduler::RunId;
use squeal_scheduler::capacity::{Admission, Capacity};
use squeal_wire::runner::CancelCause;

const FILES: [&str; 3] = ["b", "c", "d"];

struct Owner {
    e: WorktreeEngine,
    pool: Capacity,
    seat: Admission,
    batches: Vec<ResultBatch>,
    /// The steps that a result waits for its save.
    slow_save: usize,
}
impl Owner {
    fn turn(&mut self) {
        let at = now();
        let mut turn = self.seat.turn(at);
        let step = self
            .e
            .step_with(at, 1000 + at as i64, |ask| turn.offer(ask), |_| {});
        turn.finish(self.e.charged_tiers());
        step.unwrap();
        std::thread::sleep(Duration::from_millis(2));
    }
    fn step(&mut self) {
        self.turn();
        let Some((token, write)) = self.e.pending() else {
            return;
        };
        if let Write::Results(batch) = write {
            self.batches.push(batch.clone());
            let open = self.ids();
            for _ in 0..self.slow_save {
                self.turn();
                assert_eq!(self.ids(), open, "nothing starts beside this save");
            }
        }
        self.e.ack(token).unwrap();
        self.seat.turn(now()).interrupted(self.e.charged_tiers());
    }
    fn until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            self.step();
            assert!(Instant::now() < end, "{what}: {:?}", self.e.status());
        }
    }
    fn ids(&self) -> Vec<RunId> {
        self.e.active_tiers().map(|t| t.id).collect()
    }
}

fn reloaded(name: &str, clean: bool) {
    let t = both(name, r#","runner":{"tierSize":2}"#);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    for name in FILES {
        file(&t, &format!("{name}.test.mjs"));
    }
    hold(&t, &FILES);
    let pool = Capacity::new(3.try_into().unwrap(), 1.try_into().unwrap());
    let seat = pool.register().unwrap();
    let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut o = Owner {
        e,
        pool,
        seat,
        batches: vec![],
        slow_save: 10,
    };
    o.until("two runs", |_| ran(&t).len() == 2);
    let old = o.ids();
    assert_eq!(old.len(), 2);

    // One ends and is not saved. A clean one leaves its place to the third file.
    if clean {
        release(&t, &ran(&t)[0]);
    } else {
        assert!(o.e.cancel_tier(old[0], CancelCause::Stop).unwrap());
    }
    let open = if clean { 3 } else { 2 };
    o.until("one has ended", |o| {
        o.e.control().settling && o.ids().len() == open
    });
    let old = o.ids();
    assert_eq!((o.pool.usage().local, o.batches.len()), (2, 0));

    // The next look finds the settings. They cut what still runs.
    let config = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
    t.write(
        "squeal.config.json",
        &config.replace("\"tierSize\":2", "\"tierSize\":3"),
    );
    o.e.reconcile();
    o.until("a result", |o| !o.batches.is_empty());
    for name in FILES {
        let _ = fs::remove_file(t.0.join(format!("hold-{name}")));
    }
    let mut later = vec![];
    o.until("settled", |o| {
        later.extend(o.ids().into_iter().filter(|id| !old.contains(id)));
        let c = o.e.control();
        c.ready && !c.running && o.e.status().files.iter().all(|f| f.current)
    });
    assert!(!later.is_empty() && later.iter().all(|id| old.iter().all(|o| id > o)));
    assert_eq!(o.pool.usage().local, 0);
    for name in FILES {
        let path = format!("{name}.test.mjs");
        let files = o.batches.iter().flat_map(|b| &b.files);
        let said: Vec<_> = files
            .filter(|f| f.file.path == path && f.decision == Decision::Accepted)
            .map(|f| (f.decision, f.states.first().map(|s| s.outcome)))
            .collect();
        assert_eq!(said, [PASS], "{name}");
    }
    o.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn settings_that_change_before_a_save_end_no_engine() {
    reloaded("reloaded-clean", true);
}

/// A run that was cut keeps its place up to its save.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn settings_that_change_before_the_save_of_a_cut_run_end_no_engine() {
    reloaded("reloaded-cut", false);
}

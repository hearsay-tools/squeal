//! 032-381: real ESLint lint through a hosted pool. The test is the host
//! agent: it stages every engine demand at once and steers lint's.
use super::*;
use squeal_daemon::registration::Owners;
use squeal_scheduler::capacity::{Answer, Capacity, Exchange, Notice, Purpose};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const SILENT: u8 = 0;
const BUSY: u8 = 1;
const STAGE: u8 = 2;

struct Agent {
    mode: Arc<AtomicU8>,
    seen: Arc<Mutex<Vec<Notice>>>,
    stop: Arc<AtomicBool>,
    join: Option<thread::JoinHandle<()>>,
}
impl Agent {
    fn start(mut ex: Exchange, origin: Instant) -> Self {
        let mode = Arc::new(AtomicU8::new(SILENT));
        let seen = Arc::new(Mutex::new(vec![]));
        let stop = Arc::new(AtomicBool::new(false));
        let (m, s, end) = (mode.clone(), seen.clone(), stop.clone());
        let join = thread::spawn(move || {
            let now = || origin.elapsed().as_millis() as u64;
            let (mut silent, mut refused) = (vec![], vec![]);
            let mut token = 0;
            while !end.load(Ordering::Acquire) {
                ex.wait(Duration::from_millis(20));
                for n in ex.poll(now()) {
                    if let Notice::Demand {
                        root,
                        generation,
                        purpose,
                        ask,
                    } = n
                    {
                        if purpose == Purpose::Analysis {
                            silent.push((root, generation));
                        } else {
                            token += 1;
                            ex.staged(now(), root, generation, token, ask.want);
                        }
                    }
                    s.lock().unwrap().push(n);
                }
                match m.load(Ordering::Acquire) {
                    BUSY => {
                        for (root, generation) in silent.drain(..) {
                            ex.refused(now(), root, generation, Answer::Busy);
                            refused.push((root, generation));
                        }
                    }
                    STAGE => {
                        for (root, generation) in silent.drain(..).chain(refused.drain(..)) {
                            token += 1;
                            ex.staged(now(), root, generation, token, 1);
                        }
                    }
                    _ => {}
                }
            }
        });
        Self {
            mode,
            seen,
            stop,
            join: Some(join),
        }
    }
    fn lint_demands(&self) -> usize {
        (self.seen.lock().unwrap().iter())
            .filter(|n| {
                matches!(
                    n,
                    Notice::Demand {
                        purpose: Purpose::Analysis,
                        ..
                    }
                )
            })
            .count()
    }
    fn saw(&self, f: impl Fn(&Notice) -> bool) -> bool {
        self.seen.lock().unwrap().iter().any(f)
    }
}
impl Drop for Agent {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.join.take().unwrap().join().unwrap();
    }
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn hosted_lint_waits_unrecorded_then_recorded_then_claims_one_lease() {
    let repo = eslint("edit");
    fs::write(repo.root.join("subject.js"), "debugger;").unwrap();
    let origin = Instant::now();
    let (capacity, exchange) = Capacity::with_host(2.try_into().unwrap(), 2.try_into().unwrap());
    let agent = Agent::start(exchange, origin);
    let pool = Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        capacity.clone(),
        temp(&repo),
        Duration::from_secs(30),
    )
    .unwrap();
    let h = pool.start(settings(&repo.root)).unwrap();
    h.refresh(false, end()).unwrap();
    let waits = || {
        writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
            tx.query_row(
                "SELECT count(*) FROM meta WHERE key LIKE 'lint-cpu-wait:%'
                 AND json_extract(value,'$.cause')='queue'",
                [],
                |row| row.get::<_, i64>(0),
            )
        })
        .unwrap()
    };
    // The host never answers: lint stays pending, records no wait, and
    // keeps one demand alive by idle renewal (no new generation).
    wait(|| agent.lint_demands() == 1);
    thread::sleep(Duration::from_millis(800));
    let lint = h.last().unwrap().analysis[1];
    assert!(lint.fail == 0, "{lint:?}");
    assert_eq!(waits(), 0, "an unanswered ask is not a refusal");
    assert_eq!(agent.lint_demands(), 1, "renewed inside 250 ms");
    assert!(!agent.saw(|n| matches!(n, Notice::Withdrawn { .. })));
    // A real refusal is recorded once and the same place is kept.
    agent.mode.store(BUSY, Ordering::Release);
    wait(|| waits() == 1);
    thread::sleep(Duration::from_millis(800));
    assert_eq!(agent.lint_demands(), 1);
    assert_eq!(capacity.usage().local, 0, "no permit while refused");
    // The stage is claimed by the pass, the result lands and the wait ends.
    agent.mode.store(STAGE, Ordering::Release);
    wait(|| {
        let lint = h.last().unwrap().analysis[1];
        lint.fail == 1 && !lint.pending
    });
    assert_eq!(waits(), 0);
    assert!(agent.saw(|n| matches!(n, Notice::Claimed { .. })));
    wait(|| agent.saw(|n| matches!(n, Notice::Release { .. })));
    assert_eq!(agent.lint_demands(), 1, "exactly one slow backlog lease");
    assert!(!h.retire(end()).unwrap().failed);
    wait(|| agent.saw(|n| matches!(n, Notice::Retired { .. })));
    assert_eq!(capacity.usage(), Default::default());
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn supersession_and_retirement_while_refused_leave_no_lint_demand() {
    let repo = eslint("edit");
    let subject = repo.root.join("subject.js");
    fs::write(&subject, "debugger;").unwrap();
    let origin = Instant::now();
    let (capacity, exchange) = Capacity::with_host(2.try_into().unwrap(), 2.try_into().unwrap());
    let agent = Agent::start(exchange, origin);
    agent.mode.store(BUSY, Ordering::Release);
    let pool = Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        capacity.clone(),
        temp(&repo),
        Duration::from_secs(30),
    )
    .unwrap();
    let h = pool.start(settings(&repo.root)).unwrap();
    h.refresh(false, end()).unwrap();
    wait(|| agent.lint_demands() == 1);
    thread::sleep(Duration::from_millis(500));
    // An edit supersedes the refused pass: the edit's lint runs at once,
    // without a permit, while backlog keeps (or re-asks) one demand.
    fs::write(&subject, "debugger; // edited").unwrap();
    assert_eq!(h.refresh(false, end()).unwrap().observation.revision, 1);
    wait(|| {
        let lint = h.last().unwrap().analysis[1];
        lint.revision == Some(1) && lint.fail == 1
    });
    assert_eq!(capacity.usage().local, 0, "no backlog permit was taken");
    let live = |a: &Agent| {
        let seen = a.seen.lock().unwrap();
        let asked = (seen.iter())
            .filter(|n| {
                matches!(
                    n,
                    Notice::Demand {
                        purpose: Purpose::Analysis,
                        ..
                    }
                )
            })
            .count();
        let ended = (seen.iter())
            .filter(|n| matches!(n, Notice::Withdrawn { .. }))
            .count();
        asked - ended.min(asked)
    };
    assert!(live(&agent) <= 1, "at most one lint demand at a time");
    // Retirement while refused: the demand ends with the incarnation.
    assert!(!h.retire(end()).unwrap().failed);
    wait(|| agent.saw(|n| matches!(n, Notice::Retired { .. })));
    assert_eq!(capacity.usage(), Default::default());
    let asked = agent.lint_demands();
    thread::sleep(Duration::from_millis(400));
    assert_eq!(agent.lint_demands(), asked, "nothing asks after retirement");
}

//! 032-382 daemon twin: the owner loop states an edit's held catch-up in the
//! last 30 s of its wait through the real 365 exchange, wakes at that lead
//! through a cached planner sleep instead of polling toward it, withdraws on
//! an edit restart and retires once. Owner clocks are injected.
use super::{
    Driver, acknowledged,
    faults::fixture::{Repo, wait},
};
use crate::journal::{Journal, Progress};
use squeal_scheduler::capacity::{Admission, Capacity, Exchange, Notice, Reply};
use std::{
    fs,
    os::unix::fs::symlink,
    path::Path,
    time::{Duration, Instant},
};

const DIRECT: &str =
    "import {it} from 'vitest'; import n from './n.mjs'; it('n',()=>{if(!n)throw Error()});";

// Field order is drop order: the journal stops its hosts before the repo goes.
struct Root {
    j: Journal,
    admission: Option<Admission>,
    driver: Driver,
    ex: Exchange,
    token: u64,
    quiet: Vec<usize>,
    repo: Repo,
}

impl Root {
    fn new() -> (Self, Capacity) {
        // Only a Vitest host answers an edit's reach, which makes catch-up.
        let repo = Repo::init(|root| {
            fs::write(root.join("package.json"), r#"{"type":"module"}"#).unwrap();
            fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
            fs::create_dir(root.join("node_modules")).unwrap();
            symlink(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../node_modules/vitest")
                    .canonicalize()
                    .unwrap(),
                root.join("node_modules/vitest"),
            )
            .unwrap();
            fs::write(
                root.join("vitest.config.mjs"),
                "export default {test:{cache:false,isolate:false,include:['*.test.mjs']}};",
            )
            .unwrap();
            fs::write(
                root.join("squeal.config.json"),
                r#"{"baseline":{"onStart":"lookup-then-run-missing"},"runner":{"tierSize":1},
                  "coverage":{"enabled":false},"lint":{"enabled":false}}"#,
            )
            .unwrap();
            fs::write(root.join("n.mjs"), "export default 1;").unwrap();
            fs::write(root.join("mid.mjs"), "export {default} from './n.mjs';").unwrap();
            // The bare source's direct reader runs as the edit's tier, as
            // does one transitive reader; the rest are catch-up.
            fs::write(root.join("z.test.mjs"), DIRECT).unwrap();
            for i in 0..6 {
                let body = DIRECT.replace("./n.mjs", "./mid.mjs");
                fs::write(root.join(format!("t{i}.test.mjs")), body).unwrap();
            }
        });
        let (capacity, ex) = Capacity::with_host(4.try_into().unwrap(), 2.try_into().unwrap());
        let root = Self {
            j: repo.start("quiet"),
            admission: capacity.register(),
            driver: Driver::default(),
            ex,
            token: 0,
            quiet: Vec::new(),
            repo,
        };
        (root, capacity)
    }

    /// One owner-loop iteration as `Owner::drive`, then the fake agent stages
    /// every demand in full. Returns the step's wake.
    fn turn(&mut self, now: u64) -> u64 {
        if self.j.engine().pending().is_none() {
            self.j.sync_shared().unwrap();
        }
        let at = 1_000 + now as i64;
        let admission = self.admission.as_mut().unwrap();
        let wake = self
            .driver
            .step_at(self.j.engine_mut(), now, at, admission)
            .unwrap();
        let c = self.j.engine().control();
        assert!(c.problem.is_none(), "{:?}", self.j.engine().status());
        if let Progress::Committed(_) = self.j.poll(at).unwrap() {
            acknowledged(admission, now, self.j.engine());
        }
        self.serve(now);
        wake
    }

    fn serve(&mut self, now: u64) {
        for notice in self.ex.poll(now) {
            match notice {
                Notice::Demand {
                    root,
                    generation,
                    ask,
                    ..
                } => {
                    self.token += 1;
                    let reply = self.ex.staged(now, root, generation, self.token, ask.want);
                    assert_eq!(reply, Reply::Installed);
                }
                Notice::Quiet { files, .. } => self.quiet.push(files),
                _ => (),
            }
        }
    }

    fn settled(&self) -> bool {
        let c = self.j.engine().control();
        c.ready && !c.running && self.j.engine().pending().is_none()
    }

    /// The turn before `at` sleeps to it and not past it, and so does one
    /// before each timer of the driver. Far from all of them it sleeps 1 s.
    fn rests(&mut self, now: u64, at: u64) -> u64 {
        const S: Duration = Duration::from_secs(1);
        let ms = Duration::from_millis;
        let left = |r: &Self, now, live| Some(r.driver.rest(&r.j, true, live, now)?.1);
        let idle = |r: &mut Self, after| {
            r.driver.settled = None;
            r.driver.idle(r.j.engine_mut(), after, Instant::now());
        };
        self.driver.remote.checked();
        // The turns that `edit` left open: a plan and the last looks.
        let mut now = now;
        wait(|| {
            now += 25;
            self.turn(now);
            idle(self, S * 120);
            left(self, now, false) == Some(S)
        });
        assert!(self.driver.rest(&self.j, false, false, now).is_none());
        // The clock of the retries and of the idle end is the real one.
        assert_eq!(left(self, now, true), None, "the retry row is unread");
        self.driver.retries.read_at(Instant::now() + S * 60);
        assert_eq!(left(self, now, true), Some(S));
        self.driver.retries.read_at(Instant::now() + ms(300));
        assert!(left(self, now, true).unwrap() <= ms(300));
        idle(self, ms(300));
        assert!(left(self, now, false).unwrap() <= ms(300));
        idle(self, S * 120);
        self.turn(at - 300);
        // A full pass of the watch is due by then. Let it end.
        let mut now = at - 300;
        wait(|| {
            now += 1;
            self.turn(now);
            idle(self, S * 120);
            left(self, now, false).is_some()
        });
        assert_eq!(left(self, now, false), Some(ms(at - now)), "{now} {at}");
        now
    }

    /// Edits the bare source and advances the owner clock 25 ms a turn
    /// (the watch debounces on it) until the revision settles. Returns the
    /// clock then and the demand's next deadline.
    fn edit(&mut self, mut now: u64, value: u32) -> (u64, u64) {
        fs::write(
            self.repo.root.join("n.mjs"),
            format!("export default {value};"),
        )
        .unwrap();
        let revision = self.j.engine().control().revision;
        // Between the listing and the edit's first tier nothing runs either. A
        // turn that begins and ends settled has started nothing. Without this
        // the caller's jump of the clock makes a running tier a hung one.
        let mut before = false;
        wait(|| {
            now += 25;
            self.turn(now);
            let settled = self.j.engine().control().revision > revision && self.settled();
            std::mem::replace(&mut before, settled) && settled
        });
        (now, self.j.engine().quiet_demand(now).1.unwrap())
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_states_its_catch_up_at_the_lead_withdraws_on_restart_and_retires_once() {
    let (mut r, capacity) = Root::new();
    // The start-up baseline runs every file once (a leased backlog tier the
    // fake agent stages), so the edit below cancels nothing.
    let mut now = 0;
    wait(|| {
        now += 25;
        r.turn(now);
        r.settled() && r.j.engine().status().files.iter().all(|f| f.current)
    });
    assert_eq!(r.j.engine().status().files.len(), 7);
    // The edit's tiers run; its catch-up waits 120 s and states nothing yet.
    let (now, lead) = r.edit(now, 2);
    assert!(lead > now + 60_000 && lead <= now + 90_000, "{now} {lead}");
    assert_eq!(r.j.engine().quiet_demand(now).0, 0);
    // 032-591: it rests, never past the lead, the retry read or the idle end.
    let now = r.rests(now, lead);
    // The planner's sleep is the wait's end; the owner wakes at the lead.
    assert!(r.turn(now) <= lead);
    assert!(r.turn(lead - 1) <= lead);
    assert!(r.quiet.is_empty(), "{:?}", r.quiet);
    let wakes = r.ex.stats().wakes;
    let held = r.j.engine().quiet_demand(lead).0;
    assert!(held >= 3, "{held}");
    for now in (lead..lead + 1_000).step_by(25) {
        r.turn(now);
    }
    assert_eq!(r.quiet, [held], "stated once, not per poll");
    assert_eq!(r.ex.stats().wakes, wakes + 1);
    assert_eq!(capacity.usage().local, 0, "a statement holds no lease");
    // An edit restarts the wait: withdrawn, and the lead moves with it.
    let (now, moved) = r.edit(lead + 9_000, 3);
    assert!(
        moved > now + 60_000 && moved <= now + 90_000,
        "{now} {moved}"
    );
    assert_eq!(r.quiet, [held, 0]);
    // The restarted wait states what the engine holds at its new lead. Here
    // the second edit's cut runs the readers as edit work (they have results
    // now), so it holds none and nothing more is said.
    r.turn(moved);
    let again = r.j.engine().quiet_demand(moved).0;
    let told: &[usize] = if again == 0 {
        &[held, 0]
    } else {
        &[held, 0, again]
    };
    assert_eq!(r.quiet, told);
    // Retirement: the agent hears it once and nothing more is stated.
    let root = r.admission.as_ref().unwrap().root();
    r.admission = None;
    assert_eq!(r.ex.poll(moved + 1), [Notice::Retired { root }]);
    assert_eq!(r.ex.poll(moved + 2), []);
}

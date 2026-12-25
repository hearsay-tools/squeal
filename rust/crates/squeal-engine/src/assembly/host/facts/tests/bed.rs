//! One runner in one place, in a real engine. Only the runners are stand-ins:
//! the configuration, the engine and every branch in it are the product's.
pub use super::{cases::*, home::*};
use crate::assembly::{
    host::{Host, Spec, facts::At},
    *,
};
use squeal_remote::daemon_lane::DaemonRemote;
use squeal_scheduler::{Ask, Grant};
use std::{sync::Arc, time::Instant};

/// Lets the runs end. The first field of [`Bed`], so a failed check does it
/// before the engine goes, which waits for them.
struct Go(PathBuf);
impl Go {
    fn now(&self) {
        let _ = std::fs::write(&self.0, "");
    }
}
impl Drop for Go {
    fn drop(&mut self) {
        self.now();
    }
}
pub struct Bed {
    go: Go,
    pub e: WorktreeEngine,
    pub at: At,
    machine: Option<Arc<DaemonRemote>>,
    there: Option<Host>,
    start: Instant,
    pub home: Home,
}
impl Bed {
    pub fn new(at: At, more: &str) -> Self {
        Self::beside(at, more, false)
    }
    /// `beside`: a command, "q", is configured after the project.
    pub fn beside(at: At, more: &str, beside: bool) -> Self {
        Self::at_home(at, more, beside, Home::new())
    }
    pub fn at_home(at: At, more: &str, beside: bool, home: Home) -> Self {
        home.configure(at, more);
        let mut reg = home.registration(at, true);
        if beside {
            reg.processes.push(command("q"));
        }
        let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        // Published by a runner here, and then taken over by the machine.
        super::remote::bind(&home, &mut e, "all", "remote-key");
        let there = e.remote.prepared.remove(&0).filter(|_| routed(at));
        let machine = e.remote.handle.take();
        e.remote.prepared.clear();
        let mut bed = Self {
            go: Go(home.0.join("go")),
            e,
            at,
            machine,
            there,
            start: Instant::now(),
            home,
        };
        bed.stand_in();
        bed
    }
    /// The native runners of this case and the command beside it.
    fn stand_in(&mut self) {
        let (home, reg) = (&self.home, &self.e.reg);
        for (part, spec) in self.e.config.hosts.iter().enumerate() {
            let project = if part == 0 { "p" } else { "q" };
            let worker = |proven| native(home, reg, spec.runner(), project, proven);
            let host = match spec {
                Spec::Js(..) => continue,
                Spec::Pytest(_) => Host::Pytest(worker(true)),
                Spec::Container(..) => Host::Container(worker(true)),
                Spec::Process(_) => Host::Process(worker(false)),
            };
            self.e.remote.prepared.insert(part, host);
        }
    }
    pub fn host(&self) -> &Host {
        &self.e.hosts[0]
    }
    /// Before its first step. None for a script: it starts when it is needed.
    pub fn host_of_its_place(&mut self) -> Option<Host> {
        let own = self.e.remote.prepared.remove(&0);
        self.there.take().or(own)
    }
    pub fn flight(&self) -> &Flight {
        self.e.flights.iter().find(|f| f.part == 0).unwrap()
    }
    /// One step. `run`: a run may start.
    pub fn step(&mut self, run: bool) {
        let now = self.start.elapsed().as_millis() as u64;
        let grant = |ask: Ask| run.then(|| Grant::local(ask.want));
        self.e
            .step_with(now, 1_000 + now as i64, grant, |_| {})
            .unwrap();
        let c = self.e.control();
        assert!(c.problem.is_none(), "{:?}: {c:?}", self.at);
    }
    pub fn ack(&mut self) {
        if let Some((token, _)) = self.e.pending() {
            self.e.ack(token).unwrap();
        }
    }
    #[track_caller]
    pub fn until(&mut self, run: bool, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(30);
        while !done(self) {
            assert!(Instant::now() < end, "{:?}: {:?}", self.at, self.e.status());
            self.ack();
            self.step(run);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    /// Listed, keyed and saved, and nothing runs yet.
    #[track_caller]
    pub fn publish(&mut self) {
        self.until(false, |b| {
            b.e.state == State::Ready && b.e.published() && b.e.pending().is_none()
        });
    }
    /// From here on the machine runs it, if this case is routed.
    pub fn hand_over(&mut self) {
        if let Some(there) = self.there.take() {
            self.wake();
            drop(std::mem::replace(&mut self.e.hosts[0], there));
        }
        assert_eq!(self.host().place(), Some(self.at.place));
    }
    /// The machine is there and awake, whoever uses it.
    pub fn wake(&mut self) {
        if let Some(machine) = self.machine.take() {
            machine.wake();
            self.e.remote.handle = Some(machine);
        }
    }
    /// Its run is under way and waits for `go`.
    #[track_caller]
    pub fn run(&mut self) {
        self.publish();
        self.hand_over();
        self.until(true, |b| b.e.flights.iter().any(|f| f.part == 0));
    }
    pub fn end(mut self) {
        self.go.now();
        self.wake();
        let _ = self.e.shutdown();
    }
}

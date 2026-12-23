//! A started execution host and the owner side of its clone: admissions,
//! planner turns on the runtime's own clock, and real-time waits.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use squeal_daemon::host_pool::runtime::{
    CpuSource, Options, PAUSE, Platform, Runtime as Execution,
};
use squeal_daemon::host_pool::thread::Submitted;
use squeal_scheduler::capacity::Admission;
use squeal_scheduler::capacity::host::Config;
use squeal_scheduler::{Ask, Tier};

use crate::common::Runtime;

pub struct Started(pub Option<Execution>);

impl Started {
    /// The production platform but for where the CPU is read.
    pub fn new(limit: usize, cpu: CpuSource) -> Self {
        let current = Platform::current();
        Self::on(limit, Platform { cpu, ..current }, PAUSE)
    }

    pub fn on(limit: usize, platform: Platform, pause: Duration) -> Self {
        let options = Options {
            limit: limit.try_into().unwrap(),
            registrations: 16.try_into().unwrap(),
            origin: Instant::now(),
            platform,
            pause,
        };
        Self(Some(Execution::start(options).expect("the agent thread")))
    }

    /// This process's own tree and host, as in production.
    #[cfg(target_os = "linux")]
    pub fn current(limit: usize) -> Self {
        Self::new(limit, Platform::current().cpu)
    }

    pub fn x(&self) -> &Execution {
        self.0.as_ref().unwrap()
    }

    pub fn now(&self) -> u64 {
        self.x().now()
    }

    pub fn admit(&self) -> Admission {
        self.x().capacity().register().unwrap()
    }

    pub fn register(&self, a: &Admission, rt: &Runtime, config: Config) -> Submitted {
        self.x().register(a, Execution::worktree(rt.env(), config))
    }

    /// Waits up to `ms` of real time for `done`, checking every 5 ms.
    pub fn until(&self, ms: u64, mut done: impl FnMut(&Execution) -> bool) -> bool {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            if done(self.x()) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        done(self.x())
    }

    /// Offers `ask` every 25 ms (the owner's poll) on the runtime's clock
    /// until it launches locally, for at most `ms`.
    pub fn launch(&self, a: &mut Admission, ask: Ask, files: u32, ms: u64) -> Option<Tier> {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            if let Some(t) = crate::rig::launch(a, self.now(), ask, files) {
                return Some(t);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        None
    }

    /// `Runtime::finish`; `Err` keeps the runtime.
    pub fn finish(&mut self, ms: u64) -> Result<squeal_daemon::host_pool::thread::Health, ()> {
        let x = self.0.take().unwrap();
        x.finish(Duration::from_millis(ms)).map_err(|x| {
            self.0 = Some(*x);
        })
    }
}

/// The mark's `cores`, `None` when absent or without them.
pub fn cores(rt: &Runtime, id: &str) -> Option<f64> {
    let text = std::fs::read_to_string(rt.mark_path(id)).ok()?;
    squeal_presence::host::pool::PoolMark::parse(&text)?.cores
}

/// A private directory standing for a `/proc` root, removed on drop.
pub struct ProcRoot(pub Runtime);

impl ProcRoot {
    pub fn new(label: &str) -> Self {
        let rt = Runtime::new(label);
        std::fs::create_dir(rt.0.join("proc")).unwrap();
        Self(rt)
    }

    pub fn path(&self) -> PathBuf {
        self.0.0.clone()
    }

    #[cfg(target_os = "linux")]
    pub fn proc(&self) -> PathBuf {
        self.0.0.join("proc")
    }
}

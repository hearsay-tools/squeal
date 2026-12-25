//! 032-556: the test slots that this daemon shares with every other daemon of
//! the user on this computer, stable's included. See `host_pool/NOTES.md`.
use super::registry::ROOTS;
use crate::{
    host_pool::{
        runtime::{CpuSource, Options, PAUSE, Platform, Runtime},
        settings::{self, Inputs},
        thread::Health,
    },
    registration::hosted::Host,
    scratch::Scratch,
    writer::Writer,
};
use squeal_json::{Value, object};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

pub(super) struct Shared {
    runtime: Arc<Runtime>,
    /// A development scratch's own pool, removed at the end.
    private: Option<PathBuf>,
    cpus: usize,
}

impl Shared {
    /// `temp` is the daemon's private directory (`temp::prepare`).
    pub fn open(scratch: &Scratch, temp: &Path, main: &Writer) -> io::Result<(Self, Host)> {
        let cpus = squeal_presence::host::host_load().cpus.max(1) as usize;
        let private = (!scratch.is_live()).then(|| private(scratch, temp));
        let private = private.transpose()?;
        let mut platform = Platform::current();
        if private.is_some() {
            // A test's result must not depend on this computer's load.
            platform.cpu = CpuSource::Absent;
        }
        let pause = PAUSE;
        #[cfg(feature = "dev-harness")]
        let pause = broken::pause().map_or(pause, |ms| {
            platform.cpu = CpuSource::Broken;
            ms
        });
        let runtime = Arc::new(Runtime::start(Options {
            // The most `hostSlots` can be. The shared pool is the real limit.
            limit: cpus.try_into().map_err(io::Error::other)?,
            registrations: ROOTS.try_into().map_err(io::Error::other)?,
            origin: Instant::now(),
            platform,
            pause,
        })?);
        let (scratch, writer) = (scratch.clone(), main.clone());
        let host = Host {
            runtime: runtime.clone(),
            private: private.clone(),
            resolve: Box::new(move |root| {
                let found = settings::resolve(&Inputs {
                    worktree_id: root.worktree_id,
                    root: root.root,
                    common_dir: root.common_dir,
                    env: root.env,
                    cpus,
                })?;
                crate::registration::note_settings(&scratch, &writer, &found);
                Ok(found.config)
            }),
        };
        let shared = Self {
            runtime,
            private,
            cpus,
        };
        Ok((shared, host))
    }

    pub fn tick(&self) {
        self.runtime.tend();
    }

    pub fn stats(&self) -> Value {
        let used = self.runtime.capacity().usage();
        let state = self.runtime.state();
        let thread = match state.health {
            Health::Starting => "starting".to_owned(),
            Health::Running => "running".to_owned(),
            Health::Draining => "draining".to_owned(),
            Health::Ended => "ended".to_owned(),
            Health::Failed(why) => format!("failed: {why}"),
        };
        object! {
            "limit"=>self.cpus as i64,"local"=>used.local as i64,"reserved"=>used.reserved as i64,
            "unleased"=>used.unleased as i64,"thread"=>thread,"restarts"=>state.restarts as i64,
        }
    }

    /// After every owner has ended: gives back the slots and the marks. A
    /// thread that does not end in time ends with the process, and so do
    /// its file locks.
    pub fn close(&self) -> io::Result<()> {
        self.runtime.stop();
        let end = Instant::now() + Duration::from_secs(5);
        while !matches!(self.runtime.health(), Health::Ended | Health::Failed(_)) {
            if Instant::now() >= end {
                eprintln!("the thread of the shared test slots did not end in time");
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        match &self.private {
            Some(dir) => fs::remove_dir_all(dir),
            None => Ok(()),
        }
    }
}

/// A sibling of `temp`, which only this daemon uses while it holds the
/// clone's lifetime lock. One that a killed daemon left is empty of owners.
fn private(scratch: &Scratch, temp: &Path) -> io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = temp.with_file_name(format!("pool-{}", scratch.clone_id()));
    match fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => (),
    }
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    Ok(dir)
}

/// Test fault (feature `dev-harness`, never the shipping CLI): the pool's
/// thread panics at each start.
#[cfg(feature = "dev-harness")]
pub mod broken {
    use std::{sync::OnceLock, time::Duration};
    static PAUSE: OnceLock<Duration> = OnceLock::new();
    /// Before `serve`: every start panics, and the first pause is `pause`.
    pub fn arm(pause: Duration) {
        let _ = PAUSE.set(pause);
    }
    pub(super) fn pause() -> Option<Duration> {
        PAUSE.get().copied()
    }
}

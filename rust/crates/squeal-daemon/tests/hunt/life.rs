//! One engine with its journal over one worktree, driven as the daemon does.
use super::machine::Machine;
use crate::{
    hunt_engine::journal::Repo,
    journal::{self, Journal},
    results, writer,
};
use squeal_engine::{
    assembly::{WorktreeEngine, Write},
    revision::Trigger,
};
use squeal_store::StoreKind;
use std::{
    path::{Path, PathBuf},
    rc::Rc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub fn epoch() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    since.as_millis() as i64
}

pub struct Life {
    pub root: PathBuf,
    pub id: String,
    j: Option<Journal>,
    /// Where its tests run, when not here.
    machine: Option<Rc<Machine>>,
    start: Instant,
    /// What rests waits for minutes. The hunt moves the clock instead.
    skew: u64,
}

impl Life {
    pub fn new(repo: &Repo, root: &Path, name: &str, machine: Option<Rc<Machine>>) -> Self {
        let mut life = Self {
            root: root.into(),
            id: String::new(),
            j: None,
            machine,
            start: Instant::now(),
            skew: 0,
        };
        life.begin(repo, name);
        life
    }

    fn begin(&mut self, repo: &Repo, name: &str) {
        let mut j = match &self.machine {
            Some(machine) => machine.start(repo, &self.root, name),
            None => repo.at(&self.root, name),
        };
        let id = j.engine().worktree().to_owned();
        self.id.clone_from(&id);
        let scratch = repo.scratch.clone();
        j.engine_mut().dormant_results(move |files| {
            writer::snapshot(&scratch, StoreKind::Main, |tx| {
                results::dormant::lookup(tx, &id, files)
            })
        });
        self.j = Some(j);
        self.start = Instant::now();
        self.skew = 0;
    }

    /// `killed`: the daemon ends without saying so.
    pub fn restart(&mut self, repo: &Repo, name: &str, killed: bool) {
        let old = self.j.take().unwrap();
        if killed {
            drop(old);
            journal::fence(&repo.writer, &self.id).unwrap();
        } else {
            old.retire().unwrap();
        }
        self.begin(repo, name);
    }

    pub fn end(mut self) {
        self.j.take().unwrap().retire().unwrap();
    }

    pub fn journal(&mut self) -> &mut Journal {
        self.j.as_mut().unwrap()
    }

    pub fn engine(&self) -> &WorktreeEngine {
        self.j.as_ref().unwrap().engine()
    }

    /// No run starts any more: only the keys are made.
    pub fn hold(&mut self) {
        self.journal().engine_mut().hold_until(Some(u64::MAX));
    }

    fn step(&mut self) {
        let now = self.start.elapsed().as_millis() as u64 + self.skew + 1;
        let j = self.journal();
        if j.engine().pending().is_none() {
            j.sync_shared().unwrap();
            j.engine_mut().step(now, epoch()).unwrap();
        }
    }

    /// Until the write that is under way is in the store.
    pub fn save(&mut self) {
        let end = Instant::now() + Duration::from_secs(20);
        while self.engine().pending().is_some() {
            assert!(Instant::now() < end, "a write hangs");
            self.journal().poll(epoch()).unwrap();
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// A look with a deadline, as of a hook (`named`: of its files) or a wait.
    /// Some: the file, its key and whether it passes, of all that it calls current
    /// at that moment, and whether a part alone answered.
    #[allow(clippy::type_complexity)]
    pub fn ask(&mut self, named: bool) -> Result<(bool, Vec<(String, String, bool)>), &'static str> {
        let end = Instant::now() + Duration::from_millis(1500);
        loop {
            self.save();
            let e = self.journal().engine_mut();
            let said = match named {
                true => e.poll_confirm_named(epoch(), end),
                false => e.poll_confirm_inputs(epoch(), end),
            };
            match said {
                Ok(Some(true)) => break,
                Ok(Some(false)) => return Err("refused"),
                Ok(None) => thread::sleep(Duration::from_millis(1)),
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => return Err("late"),
                Err(_) => return Err("failed"),
            }
        }
        let e = self.engine();
        let view = if named { e.named_view() } else { e.status_view() };
        let files = view.files().filter(|f| f.current).map(|f| {
            let fail = squeal_engine::outcomes::Outcome::Fail;
            let passes = !f.known.unwrap().states.iter().any(|s| s.outcome == fail);
            (f.path.to_owned(), f.key.to_owned(), passes)
        });
        Ok((!e.control().ready, files.collect()))
    }

    pub fn turn(&mut self) {
        self.step();
        self.save();
        thread::sleep(Duration::from_millis(1));
    }

    /// Saves the first whole look at the disk that starts now. The number of
    /// files that lost their key, or None where all of them did.
    pub fn look(&mut self) -> Option<usize> {
        self.save();
        self.journal().engine_mut().reconcile();
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            assert!(
                Instant::now() < end,
                "no look: {:?}",
                self.engine().status()
            );
            self.step();
            let whole = matches!(self.engine().pending(),
                Some((_, Write::Revision(r))) if r.trigger() != Trigger::Watch);
            let narrow = self.engine().pending_withdrawal().map(|files| files.len());
            self.save();
            if whole {
                return narrow;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// Until every one of `files` tests has a current answer. False when some
    /// still have none after three long waits.
    pub fn settle(&mut self, files: usize) -> bool {
        let end = Instant::now() + Duration::from_secs(90);
        let (mut still, mut waits) = (0, 0);
        while Instant::now() < end {
            self.turn();
            let e = self.engine();
            if e.pending().is_some() || !e.control().ready || e.control().running {
                still = 0;
                continue;
            }
            let all = e.status().files;
            if all.len() == files && all.iter().all(|f| f.current) {
                return true;
            }
            still += 1;
            if still > 40 {
                if waits == 3 {
                    return false;
                }
                waits += 1;
                still = 0;
                self.skew += 1_000_000;
            }
        }
        false
    }
}

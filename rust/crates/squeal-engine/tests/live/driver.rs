use super::fixture::Root;
use squeal_engine::{
    assembly::{FileStatus, Status, Write},
    outcomes::{Check, Decision, End, Kind, Known, Outcome},
    revision::Trigger,
};
use std::{
    fs,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub fn file<'a>(status: &'a Status, path: &str) -> &'a FileStatus {
    status.files.iter().find(|f| f.file.path == path).unwrap()
}

pub fn settled(s: &Status, revision: i64, size: usize) -> bool {
    s.ready
        && !s.running
        && s.revision == revision
        && s.files.len() == size
        && s.files.iter().all(|f| f.current)
}

pub struct Pair {
    pub a: Root,
    pub b: Root,
    pub start: Instant,
}

impl Pair {
    // Always drive both registrations, including the one expected to stay quiet.
    pub fn until(
        &mut self,
        label: &str,
        done: impl Fn(&Status, &Status) -> bool,
    ) -> (Status, Status) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let now = self.start.elapsed().as_millis() as u64;
            let at = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64;
            let wake = self.a.step(now, at).min(self.b.step(now, at));
            let a = self.a.engine.status();
            let b = self.b.engine.status();
            assert!(Instant::now() < deadline, "timeout: {label}: {a:?} {b:?}");
            if done(&a, &b) {
                return (a, b);
            }
            let wait = Duration::from_millis(wake).saturating_sub(self.start.elapsed());
            if !wait.is_zero() {
                std::thread::park_timeout(
                    wait.min(deadline.saturating_duration_since(Instant::now())),
                );
            }
        }
    }
}

impl Root {
    fn step(&mut self, now: u64, at: i64) -> u64 {
        let e = &mut self.engine;
        let wake = e.step(now, at).unwrap();
        let s = e.status();
        assert!(
            s.problem.is_none() && s.last_loss.is_none() && !s.conflict,
            "{s:?}"
        );
        let Some((token, write)) = e.pending() else {
            return wake;
        };
        match write {
            Write::Revision(stage) => {
                if let Some(n) = stage.number() {
                    assert_eq!(n, s.revision + 1);
                    assert_eq!(stage.trigger(), Trigger::Watch, "{stage:?}");
                    assert_eq!(stage.changes().len(), 1, "{stage:?}");
                }
            }
            // No neighbour tells anything here.
            Write::Kept(..) => panic!("no news"),
            Write::Inventory(index) => {
                assert!(!s.ready);
                for f in e.inventory_files() {
                    let key = index.get(e.ledger(), &f).unwrap();
                    assert!(!key.key.is_empty() && key.unmade.is_empty(), "{f:?}");
                }
                let version = &index.projects["app"].environment.descriptor.node_version;
                if self.version.is_empty() {
                    self.version = version.clone();
                }
                assert_eq!(version, &self.version);
            }
            Write::Results(batch) => {
                // The other file can still run beside it (032-602).
                assert!(s.running);
                for result in &batch.files {
                    assert!(
                        !file(&s, &result.file.path).current,
                        "published before ack: {s:?}"
                    );
                }
                assert_eq!(batch.end, End::Completed, "{batch:?}");
                assert_eq!(batch.run.worktree, e.worktree());
                assert_eq!(batch.revision, s.revision);
                assert!(
                    self.results.len() < 4,
                    "unexpected runs: {:?}",
                    self.results
                );
                self.results.push(batch.clone());
            }
        }
        e.ack(token).unwrap();
        now
    }

    pub fn shutdown(self) {
        assert_eq!(fs::read_to_string(self.temp.join("other")).unwrap(), "x");
        let hosts = self.engine.status().hosts;
        assert_eq!(hosts.len(), 1);
        let start = Instant::now();
        self.engine.shutdown().unwrap();
        assert!(start.elapsed() < Duration::from_secs(5));
        #[cfg(target_os = "linux")]
        assert!(
            !std::path::Path::new(&format!("/proc/{}", hosts[0]))
                .try_exists()
                .unwrap()
        );
    }

    pub fn baseline(&mut self, s: &Status) {
        assert_eq!(s.revision, 0);
        assert_eq!(
            fs::read_to_string(self.temp.join("version")).unwrap(),
            self.version
        );
        assert_eq!(
            self.results.iter().map(|b| b.files.len()).sum::<usize>(),
            2,
            "unexpected baseline runs: {:?}",
            self.results
        );
        for batch in self.results.drain(..) {
            assert!(!batch.run.dirty && batch.run.commit.is_some());
            for f in batch.files {
                assert_eq!(f.decision, Decision::Accepted, "{f:?}");
                assert!(f.transitions.is_empty(), "{f:?}");
                current(s, &f.file.path, Outcome::Pass);
            }
        }
    }

    pub fn accepted(&mut self, s: &Status, path: &str, expected: &[Kind]) {
        assert_eq!(self.results.len(), 1, "{:?}", self.results);
        let batch = self.results.pop().unwrap();
        assert_eq!(batch.run.revision, s.revision);
        assert_eq!(batch.files.len(), 1, "{batch:?}");
        let f = &batch.files[0];
        assert_eq!(f.file.path, path);
        assert_eq!(f.key, file(s, path).key);
        assert_eq!(f.decision, Decision::Accepted, "{f:?}");
        assert_eq!(
            f.transitions.iter().map(|t| t.kind).collect::<Vec<_>>(),
            expected,
            "{f:?}"
        );
        assert_eq!(file(s, path).known.as_ref().unwrap().run, batch.run);
        for t in &f.transitions {
            assert_eq!(t.check, Check::Test("dependent".into()));
            if t.kind == Kind::PassToFail {
                assert!(f.failures[&t.check].text.errors.contains("helper broken"));
            }
        }
    }
}

pub fn current<'a>(s: &'a Status, path: &str, outcome: Outcome) -> &'a Known {
    let f = file(s, path);
    let k = f.known.as_ref().unwrap();
    assert!(f.current && !f.key.is_empty());
    assert_eq!(k.key.as_ref(), Some(&f.key));
    assert_eq!(k.states.len(), 2, "{k:?}");
    let test = Check::Test(path.strip_suffix(".test.mjs").unwrap().into());
    for (check, expected) in [(test, outcome), (Check::File, Outcome::Pass)] {
        let state = k
            .states
            .iter()
            .find(|state| state.check == check)
            .unwrap_or_else(|| panic!("missing {check:?}: {k:?}"));
        assert_eq!(state.outcome, expected, "{k:?}");
    }
    k
}

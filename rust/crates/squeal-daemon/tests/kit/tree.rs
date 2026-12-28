//! One active incarnation. Step, persist and drain in lockstep: the engine
//! retains one terminal report, not a history of all dispatched tiers.
use super::*;
use crate::daemon::journal::Journal;
use squeal_engine::assembly::{
    CancelCause,
    kit::{KitRun, KitTrace},
};
use squeal_store::repos::TestFileRef;
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(super) struct Tree {
    root: PathBuf,
    journal: Journal,
    start: Instant,
}

fn epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

impl Tree {
    pub fn open(repo: &Repo, root: PathBuf, fixture: &Fixture, name: &str) -> Self {
        let reg = fixture.registration(repo, &root, name);
        let mut journal = Journal::start(&repo.scratch, &repo.writer, reg, 0, epoch()).unwrap();
        journal.engine_mut().enable_kit();
        journal.engine_mut().hold_until(Some(u64::MAX));
        let mut tree = Self {
            root,
            journal,
            start: Instant::now(),
        };
        tree.ready();
        tree
    }

    pub fn retire(self) -> std::io::Result<()> {
        self.journal.retire()
    }

    pub fn kit(&self) -> &KitTrace {
        self.journal.engine().kit()
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn tick(&mut self, deadline: Instant) -> Option<KitRun> {
        let now = self.now();
        let j = &mut self.journal;
        assert!(
            Instant::now() < deadline,
            "journal timeout: {:?}",
            j.engine().status()
        );
        if j.engine().pending().is_none() {
            j.sync_shared().unwrap();
        }
        j.engine_mut().step_granted(now, epoch()).unwrap();
        let control = j.engine().control();
        assert!(
            control.problem.is_none() && control.last_loss.is_none(),
            "{:?}",
            j.engine().status()
        );
        j.poll(epoch()).unwrap();
        let report = j.engine_mut().take_kit_run();
        if report.is_some() {
            j.engine_mut().hold_until(Some(u64::MAX));
        } else {
            thread::sleep(Duration::from_millis(2));
        }
        report
    }

    fn ready(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            let control = self.journal.engine().control();
            assert!(
                !control.running && control.hold_until.is_some(),
                "unexpected dispatch"
            );
            if control.ready && !self.journal.refresh_shared().unwrap() {
                return;
            }
            assert!(self.tick(deadline).is_none());
        }
    }

    pub fn edit(&mut self, fixture: &mut Fixture, op: &Value) {
        let (path, change) = fixture.edit(&self.root, op);
        self.journal.engine_mut().kit_edit(&path, change).unwrap();
        self.ready();
        assert_eq!(self.kit().edit.as_ref().unwrap().path, path);
    }

    fn dispatch(&mut self, files: &[TestFileRef], cut: &Value) -> (KitRun, Value) {
        let marker = cut.get("marker").map(|m| self.root.join(text(m)));
        if let Some(path) = &marker
            && path.try_exists().unwrap()
        {
            fs::remove_file(path).unwrap();
        }
        let until = self.now() + 150_000;
        let e = self.journal.engine_mut();
        e.request_forced(files, until).unwrap();
        e.hold_until(None);
        let start = Instant::now();
        let mut wait = None;
        let report = loop {
            if let Some(report) = self.tick(start + Duration::from_secs(150)) {
                break report;
            }
            if let Some(marker) = &marker
                && wait.is_none()
            {
                let waited = start.elapsed().as_millis() >= cut["waitMs"].as_i64().unwrap() as u128;
                if waited || marker.try_exists().unwrap() {
                    let cause = match text(&cut["cause"]) {
                        "stop" => CancelCause::Stop,
                        "step-down" => CancelCause::StepDown,
                        other => panic!("unknown cause: {other}"),
                    };
                    if self.journal.engine_mut().cancel_with(cause).unwrap() {
                        wait = Some(if waited { "waited" } else { "cut" });
                    }
                }
            }
        };
        let facts = if marker.is_some() {
            let signal = report.delivered.map(|cause| match cause {
                CancelCause::Stop => "stop",
                CancelCause::StepDown => "step-down",
                CancelCause::Backlog => "backlog",
                CancelCause::Supersession => "supersession",
                CancelCause::Yield => "yield",
            });
            object! {"wait" => wait.unwrap_or("ended"), "signal" => signal, "stop" => signal == Some("stop")}
        } else {
            assert!(report.delivered.is_none());
            Value::Null
        };
        self.ready();
        (report, facts)
    }

    pub fn run(&mut self, tests: &Value, cut: &Value, step: &mut Object) {
        let files = readers::select(self.kit(), tests);
        assert!(cut.is_null() || files.len() == 1);
        let mut reports = HashMap::new();
        let mut end = None;
        while reports.len() < files.len() {
            let remaining = files
                .iter()
                .filter(|f| !reports.contains_key(*f))
                .cloned()
                .collect::<Vec<_>>();
            let (run, facts) = self.dispatch(&remaining, cut);
            step.insert("cut", facts);
            let raw = run.end().expect("lost terminal report");
            if end.is_none() || raw != "completed" {
                end = Some(raw.to_owned());
            }
            assert!(!run.committed.files.is_empty());
            for row in &run.committed.files {
                assert!(
                    remaining.contains(&row.file),
                    "unexpected dispatch: {:?}",
                    row.file
                );
                let file = run.file(&row.file).unwrap();
                let results = file
                    .results
                    .iter()
                    .map(|r| object! {"fullName" => r.full_name, "outcome" => r.outcome})
                    .collect::<Vec<_>>();
                let facts = object! {
                    "path" => &row.file.path, "completed" => file.completed, "fileError" => file.file_error,
                    "observed" => file.observed, "results" => results,
                };
                assert!(reports.insert(row.file.clone(), facts).is_none());
            }
        }
        step.insert("end", end.unwrap());
        step.insert(
            "files",
            files
                .iter()
                .map(|f| reports.remove(f).unwrap())
                .collect::<Vec<_>>(),
        );
    }
}

//! 032-721. The execution contract for the hosts that run here and only take a
//! hard stop: pytest, a container and a process. The hosts are the real ones,
//! but Docker is `container::docker`. Local Vitest, which takes every cause with
//! a receipt, is the reference: `cancel::vitest_*`, `discovery::busy_yield` and
//! `lanes`. Runs on another machine are 032-722.
use super::*;
use squeal_engine::assembly::{ProcessProject, kit::KitRun};
use std::{collections::BTreeSet, ffi::OsString};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Pytest,
    Container,
    Process,
}
use Place::{Container, Process, Pytest};

impl Place {
    /// Rule 4: how a result names this place.
    fn name(self) -> Option<&'static str> {
        (self == Container).then_some("container backend")
    }
    /// The file that `Bed::hold` stops in the middle.
    fn held(self) -> &'static str {
        match self {
            Process => "check.sh",
            _ => "test_b.py",
        }
    }
}

/// One engine whose run holds on `place.held()`.
struct Bed {
    e: WorktreeEngine,
    place: Place,
    start: Instant,
    /// The engine's scratch before it started, with the Python environment.
    temp: BTreeSet<OsString>,
    t: Scratch,
}

/// A pytest file that passes one test, tells its process and waits in the
/// next test for as long as `hold-<name>` exists.
fn python_file(t: &Scratch, name: &str) -> String {
    let at = squeal_json::Value::from(t.0.to_str().unwrap());
    format!(
        "import os, time\nfrom pathlib import Path\nAT = Path({at})\ndef test_ends(): pass\n\
         def test_holds():\n    (AT / 'new-{name}').write_text(str(os.getpid()))\n    \
         (AT / 'new-{name}').rename(AT / 'pid-{name}')\n    \
         while (AT / 'hold-{name}').exists(): time.sleep(.01)\n"
    )
}
/// The same for a command. It ignores TERM, so only KILL ends it early.
/// The braces make the shell read all of it first. The one of macOS reads line
/// by line, and a test writes the file anew as soon as `pid-` is there.
fn shell_file(t: &Scratch, name: &str) -> String {
    let at = t.0.to_str().unwrap();
    format!(
        "{{ trap '' TERM\necho $$ > '{at}/new-{name}'\n/bin/mv '{at}/new-{name}' '{at}/pid-{name}'\n\
         while [ -e '{at}/hold-{name}' ]; do /bin/sleep 0.01; done; exit 0; }}\n"
    )
}
fn command(project: &str, file: &str) -> ProcessProject {
    ProcessProject {
        project: project.into(),
        file: file.into(),
        argv: vec!["/bin/sh".into(), file.into()],
    }
}

impl Bed {
    /// Two pytest files in one run, `test_a.py` and `test_b.py`, or one command.
    /// `runner` and `batch` are the settings `runner` and `batchSize`: 5 lets one
    /// run take both files.
    fn project(place: Place, runner: &str, batch: usize) -> (Scratch, Registration) {
        let t = Scratch::new("contract");
        fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
        t.write(".gitignore", "__pycache__/\n.pytest_cache/\n");
        let projects = if place == Process {
            t.write("check.sh", &shell_file(&t, "b"));
            String::new()
        } else {
            let python = cancel::fixture(
                &t,
                r#"import {syncFixture} from './test/helpers/pytest-env.ts';
const result = syncFixture('test/keys/validity/python', '3.13');
if (!result.ok) throw new Error(result.reason);
console.log(result.env.python);"#,
            );
            t.write("test_a.py", "def test_a(): pass\n");
            t.write("test_b.py", &python_file(&t, "b"));
            let target = if place == Container {
                r#","container":"backend""#
            } else {
                ""
            };
            format!(
                r#""containers":{{"backend":{{"image":"demo","keyMode":"image-id"}}}},"pytest":[{{"name":"py","python":"{python}","include":["test_*.py"],"batchSize":{batch}{target}}}],"#
            )
        };
        t.write(
            "squeal.config.json",
            &format!(
                r#"{{{projects}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}},"runner":{runner}}}"#
            ),
        );
        let mut reg = if place == Container {
            let reg = container::docker(&t);
            container::allow(&t, true);
            reg
        } else {
            native::registration(&t)
        };
        if place == Process {
            reg.processes.push(command("shell", "check.sh"));
        }
        fs::write(t.0.join("hold-b"), "").unwrap();
        (t, reg)
    }
    fn start(place: Place, (t, reg): (Scratch, Registration), seed: Seed) -> Self {
        let temp = names(&t);
        let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
        e.enable_kit();
        Self {
            e,
            place,
            start: Instant::now(),
            temp,
            t,
        }
    }
    /// A run in the middle of `place.held()`, and that file's process.
    fn hold(place: Place) -> (Self, i64) {
        let project = Self::project(place, r#"{"timeoutMs":null}"#, 5);
        let mut bed = Self::start(place, project, Seed::default());
        let pid = bed.running("b");
        (bed, pid)
    }
    /// One step and its write. Each run gets one worker of this machine.
    fn pump(&mut self) -> Option<KitRun> {
        let now = self.start.elapsed().as_millis() as u64;
        let one = |_| Some(squeal_scheduler::Grant::local(1));
        self.e
            .step_with(now, 1000 + now as i64, one, |_| {})
            .unwrap();
        let (token, write) = self.e.pending()?;
        let results = matches!(write, Write::Results(_));
        self.e.ack(token).unwrap();
        results.then(|| self.e.take_kit_run().unwrap())
    }
    #[track_caller]
    fn until<T>(&mut self, mut done: impl FnMut(&mut Self) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(value) = done(self) {
                return value;
            }
            assert!(Instant::now() < end, "still waiting: {:?}", self.e.status());
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    /// The process that waits on `hold-<name>`.
    #[track_caller]
    fn running(&mut self, name: &str) -> i64 {
        self.until(|b| {
            b.goes_on();
            let pid = fs::read_to_string(b.t.0.join(format!("pid-{name}"))).ok()?;
            Some(pid.trim().parse().unwrap())
        })
    }
    /// One step in which the held file's run neither ends nor is lost.
    #[track_caller]
    fn goes_on(&mut self) {
        let ended = self.pump().map(|r| r.committed);
        let mut files = ended.iter().flat_map(|b| &b.files);
        let held = self.place.held();
        assert!(files.all(|f| f.file.path != held), "ended: {ended:?}");
        let control = self.e.control();
        assert!(
            control.problem.is_none() && control.last_loss.is_none(),
            "{control:?}"
        );
    }
    /// The next run of this file that ends.
    #[track_caller]
    fn ended(&mut self, path: &str) -> KitRun {
        self.until(|b| b.pump().filter(|run| said(run, path).is_some()))
    }
    /// Until every file has a result at its key.
    #[track_caller]
    fn settled(&mut self) {
        self.until(|b| {
            b.pump();
            let current = b.e.status().files.iter().all(|f| f.current);
            (b.e.control().ready && current).then_some(())
        });
    }
    fn current(&self, path: &str) -> bool {
        let files = self.e.status().files;
        files.iter().any(|f| f.file.path == path && f.current)
    }
    fn release(&self, name: &str) {
        fs::remove_file(self.t.0.join(format!("hold-{name}"))).unwrap();
    }
    /// Rule 6: a shutdown that ends within its deadline leaves nothing.
    #[track_caller]
    fn shutdown(self, pids: &[i64]) {
        let Self { e, t, temp, .. } = self;
        e.shutdown().unwrap();
        // A killed process of the container can wait for init to reap it.
        until(|| !pids.iter().any(|&p| alive(p)));
        assert!(!t.0.join("live").exists(), "the container is left");
        assert_eq!(names(&t), temp, "scratch is left");
    }
}
fn names(t: &Scratch) -> BTreeSet<OsString> {
    let entries = fs::read_dir(t.0.join("tmp")).unwrap();
    entries.map(|f| f.unwrap().file_name()).collect()
}
/// Not a look at /proc: the process tests run on macOS too.
pub(crate) fn alive(pid: i64) -> bool {
    signal(pid, "-0")
}
/// How many processes these started that are still there.
pub(crate) fn children(of: &[i64]) -> usize {
    let ps = Command::new("ps").args(["-axo", "ppid="]).output().unwrap();
    assert!(ps.status.success(), "{ps:?}");
    let parents = String::from_utf8(ps.stdout).unwrap();
    let parents = parents.split_whitespace().map(|p| p.parse().unwrap());
    parents.filter(|p| of.contains(p)).count()
}
fn signal(pid: i64, signal: &str) -> bool {
    let kill = Command::new("/bin/kill")
        .args([signal, &pid.to_string()])
        .output();
    kill.unwrap().status.success()
}
/// What a run says of a file: the decision, the outcomes and the place.
type Said<'a> = (Decision, Vec<Outcome>, Option<&'a str>);
fn said<'a>(run: &'a KitRun, path: &str) -> Option<Said<'a>> {
    let file = run.committed.files.iter().find(|f| f.file.path == path)?;
    let states = file.states.iter().map(|s| s.outcome).collect();
    Some((file.decision, states, file.remote.as_deref()))
}
/// The file has no result of this run.
fn nothing(decision: Decision) -> Option<Said<'static>> {
    Some((decision, vec![], None))
}
/// It ran whole in this place, and `tests` tests of it passed. The file is a
/// check as well.
fn passed(place: Place, tests: usize) -> Option<Said<'static>> {
    let states = vec![Outcome::Pass; tests + 1];
    Some((Decision::Accepted, states, place.name()))
}

#[path = "contract/cut.rs"]
mod cut;
#[path = "contract/exit.rs"]
mod exit;
#[path = "contract/lost.rs"]
mod lost;
#[path = "contract/shutdown.rs"]
mod shutdown;
#[path = "contract/slot.rs"]
mod slot;

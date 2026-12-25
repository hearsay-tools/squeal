//! 032-722: the execution contract for runs sent to another machine, also
//! when they come back (`research/runner-contract.md`, rules 1 to 6). The
//! machine is the fake SSH peer. Here, Jest is that peer again and pytest is
//! the real one. No file and no result says by its name where it ran.
use super::*;
use crate::cancel::fixture;
use squeal_engine::assembly::kit::KitRun;
use squeal_scheduler::capacity::{Admission, Capacity};

#[path = "contract/ends.rs"]
mod ends;
#[path = "contract/places.rs"]
mod places;

/// The two test files of a worktree, and so its runners.
type Files = [&'static str; 2];
const VITEST: Files = ["a.spec.mjs", "b.spec.mjs"];
const JEST: Files = ["a.test.mjs", "b.test.mjs"];
const PYTEST: Files = ["test_a.py", "test_b.py"];
const BOTH: Files = ["a.test.mjs", "test_b.py"];

/// `batch`: the files of one background run.
fn configure(t: &Scratch, files: Files, batch: i64) {
    let mut config = squeal_json::Object::new();
    config.insert("coverage", object! {"enabled"=>false});
    config.insert("baseline", object! {"onStart"=>"lookup-then-run-missing"});
    if files.contains(&"a.test.mjs") {
        let jest = object! {"name"=>"app","config"=>"jest.config.cjs","batchSize"=>batch};
        config.insert("jest", array![jest]);
    }
    if files.contains(&"test_b.py") {
        let python = fixture(
            t,
            r#"import {syncFixture} from './test/helpers/pytest-env.ts';
const result = syncFixture('test/keys/validity/python', '3.13');
if (!result.ok) throw new Error(result.reason);
console.log(result.env.python);"#,
        );
        let py = object! {"name"=>"py","python"=>python,"include"=>array!["test_*.py"],"batchSize"=>batch};
        config.insert("pytest", array![py]);
    }
    t.write("squeal.config.json", &to_string(&config.into()));
    t.write(".gitignore", "__pycache__/\n.pytest_cache/\n");
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    for path in files {
        write(t, path, 1);
    }
}
/// pytest here says its process, and waits for the same gate as the peer.
fn write(t: &Scratch, path: &str, version: usize) {
    let body = if path.ends_with(".py") {
        format!(
            "import os, time\nfrom pathlib import Path\ndef test_works():\n    top = Path(__file__).parents[1]\n    with open(top / 'calls', 'a') as calls: calls.write(f'{{os.getpid()}} open {path}\\n')\n    while (top / 'hold-run-{path}').exists(): time.sleep(.01)\n# {version}\n"
        )
    } else {
        format!("export default {version};")
    };
    t.write(path, &body);
}
/// What pytest's adapter says of the install that this worktree has.
fn local_python(t: &Scratch) -> Value {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.enable_kit();
    e.hold_until(Some(u64::MAX));
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    let r = &e.kit().runners["py"];
    let env = object! {"runnerName"=>&r.runner_name,"runnerVersion"=>&r.runner_version,"adapterVersion"=>&r.adapter_version,"resolvedConfig"=>&r.resolved_config,"files"=>&r.files};
    e.shutdown().unwrap();
    env
}
/// `lane` with an on-demand start, so that a test can prepare the machine.
fn entry(loss: &str) -> Value {
    let Value::Object(mut v) = lane("box", loss) else {
        unreachable!()
    };
    v.insert("start", "on-demand");
    v.into()
}

type Said<'a> = (Decision, Option<&'a str>, Option<Outcome>);
const THERE: Said = (Decision::Accepted, Some("box"), Some(Outcome::Pass));
const HERE: Said = (Decision::Accepted, None, Some(Outcome::Pass));
const CUT: Said = (Decision::Cancelled, None, None);

/// Opens every gate, so that no engine waits for a held run.
struct Gates(std::path::PathBuf);
impl Drop for Gates {
    fn drop(&mut self) {
        for entry in fs::read_dir(&self.0).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with("hold-run-") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// One worktree with a machine, and every run that ended. The fields end in
/// this order: a failed test opens its gates, ends its engine, then its files.
struct Case {
    _gates: Gates,
    e: WorktreeEngine,
    /// The daemon's own: what runs here has a permit of this pool.
    pool: Capacity,
    seat: Admission,
    files: Files,
    origin: Instant,
    /// Milliseconds that the engine's clock is ahead.
    ahead: u64,
    /// The version of the files that an edit wrote last.
    version: usize,
    runs: Vec<KitRun>,
    t: Scratch,
}
impl Case {
    fn new(files: Files, entry: Value, batch: i64, more: &[(&str, Value)]) -> Self {
        let t = Scratch::new("contract");
        configure(&t, files, batch);
        if files.contains(&"test_b.py") {
            // The machine has the install that this one has.
            fs::write(t.0.join("py-env"), to_string(&local_python(&t))).unwrap();
        }
        // JavaScript runners that start here are the peer too.
        fs::write(t.0.join("local-peer"), "").unwrap();
        let mut peer = squeal_json::Object::new();
        peer.insert("files", files.map(Value::from).to_vec());
        peer.insert("split", files == BOTH);
        for (key, value) in more {
            peer.insert(*key, value.clone());
        }
        let pool = Capacity::new(4.try_into().unwrap(), 2.try_into().unwrap());
        let seat = pool.register().unwrap();
        let mut e = with_capacity(&t, entry, peer.into(), Some(&seat));
        let mut peer = include_str!("../peer.cjs").to_owned();
        for (from, to) in [
            (
                "files: config.configFiles ?? [],",
                r#"files: config.configFiles ?? [], ...(runner === "pytest" ? JSON.parse(fs.readFileSync("py-env")) : {}),"#,
            ),
            (
                r#"path.includes(".spec.") === (runner === "vitest")"#,
                r#"path.endsWith(".py") === (runner === "pytest")"#,
            ),
            (
                "if (config.read) {",
                r#"if (config.read && side === "there") {"#,
            ),
        ] {
            assert!(peer.contains(from), "{from}");
            peer = peer.replace(from, to);
        }
        fs::write(t.0.join("peer.cjs"), peer).unwrap();
        e.enable_kit();
        Self {
            _gates: Gates(t.0.clone()),
            t,
            e,
            pool,
            seat,
            files,
            origin: Instant::now(),
            ahead: 0,
            version: 1,
            runs: vec![],
        }
    }
    fn wake(&mut self) {
        // A stack that waits for a lease says so until its walk has ended.
        let _ = self.e.wake_remote(true);
    }
    fn gate(&self, n: usize) -> std::path::PathBuf {
        self.t.0.join(format!("hold-run-{}", self.files[n]))
    }
    fn hold(&self, n: usize) {
        fs::write(self.gate(n), "").unwrap();
    }
    fn release(&self, n: usize) {
        fs::remove_file(self.gate(n)).unwrap();
    }
    fn edit(&mut self, n: usize) {
        self.version += 1;
        write(&self.t, self.files[n], self.version);
        self.e.reconcile();
    }
    fn mark(&self, name: &str, value: &str) {
        fs::write(self.t.0.join(name), value).unwrap();
    }
    fn calls(&self) -> String {
        fs::read_to_string(self.t.0.join("calls")).unwrap_or_default()
    }
    /// The process of each run that waited at a gate, there or here, and its
    /// files. A test of pytest here is one such line.
    fn opened(&self) -> Vec<(i64, String)> {
        let calls = self.calls();
        let open = calls.lines().filter_map(|l| l.split_once(" open "));
        open.map(|(pid, f)| (pid.parse().unwrap(), f.into()))
            .collect()
    }
    /// Both files pass once, and then one edit changes both. An edit's run
    /// that is lost comes back in itself, a background run is queued again.
    #[track_caller]
    fn edit_both(&mut self, held: &[usize]) {
        self.wake();
        self.settled();
        self.runs.clear();
        for &n in held {
            self.hold(n);
        }
        self.version += 1;
        for path in self.files {
            write(&self.t, path, self.version);
        }
        self.e.reconcile();
    }
    /// Each file's run waits there.
    fn two_runs(mut self) -> Self {
        self.edit_both(&[0, 1]);
        self.until("two runs", |c| c.opened().len() == 2);
        self
    }
    /// The process that first ran this file alone.
    fn opener(&self, n: usize) -> i64 {
        let opened = self.opened();
        let own = opened.iter().find(|(_, own)| own == self.files[n]);
        own.unwrap().0
    }
    fn step(&mut self) {
        let now = self.origin.elapsed().as_millis() as u64 + self.ahead;
        let e = &mut self.e;
        let mut turn = self.seat.turn(now);
        let stepped = e.step_with(now, 1000 + now as i64, |ask| turn.offer(ask), |_| {});
        turn.finish(e.active_tiers());
        stepped.unwrap();
        let Some((token, write)) = e.pending() else {
            return;
        };
        let result = matches!(write, Write::Results(_));
        e.ack(token).unwrap();
        self.seat.turn(now).interrupted(e.active_tiers());
        if result {
            self.runs.push(e.take_kit_run().unwrap());
        }
    }
    #[track_caller]
    fn until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            self.step();
            assert!(
                Instant::now() < end,
                "{what}: {:?}\n{:?}\n{}",
                self.e.status(),
                self.batches(),
                self.calls()
            );
            std::thread::sleep(Duration::from_millis(3));
        }
    }
    #[track_caller]
    fn settled(&mut self) {
        self.until("settled", |c| {
            let s = c.e.status();
            c.e.control().ready && !s.running && s.files.iter().all(|f| f.current)
        });
    }
    fn batches(&self) -> Vec<&ResultBatch> {
        self.runs.iter().map(|r| &r.committed).collect()
    }
    /// What each run said of a file: its decision, its place, its outcome.
    fn said(&self, n: usize) -> Vec<Said<'_>> {
        let files = self.runs.iter().flat_map(|r| &r.committed.files);
        files
            .filter(|f| f.file.path == self.files[n])
            .map(|f| {
                let outcome = f.states.first().map(|s| s.outcome);
                (f.decision, f.remote.as_deref(), outcome)
            })
            .collect()
    }
    /// The process of a run there ends, and the machine cannot be reached.
    fn lose(&self, pid: i64) {
        self.mark("fail-pass", "");
        let mut kill = Command::new("/bin/kill");
        assert!(
            kill.args(["-9", &pid.to_string()])
                .status()
                .unwrap()
                .success()
        );
    }
}

/// The machine is lost during an edit's run, which then runs here and waits.
fn fallen_back(files: Files) -> Case {
    let mut c = Case::new(files, entry("local"), 5, &[]);
    c.edit_both(&[0]);
    c.until("the run there", |c| !c.opened().is_empty());
    c.lose(c.opened()[0].0);
    c.until("the run here", |c| c.opened().len() == 2);
    assert!(c.runs.is_empty(), "the same run: {:?}", c.batches());
    c
}

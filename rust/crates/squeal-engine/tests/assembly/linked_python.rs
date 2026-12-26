//! 032-925: a pytest project whose environment is a link to a folder outside
//! the worktree.
use super::native::registration;
use super::python::{DEMO, OTHER, plugin, python};
use super::*;
use std::{os::unix::fs::symlink, path::Path};

fn venv(t: &Scratch) -> PathBuf {
    t.0.join("repo/.venv")
}
fn outside(t: &Scratch, name: &str) -> PathBuf {
    t.0.join("envs").join(name)
}
fn link(t: &Scratch, name: &str) {
    let _ = fs::remove_file(venv(t));
    symlink(outside(t, name), venv(t)).unwrap();
}
/// Its environment is now this folder outside, and a link leads there.
pub(super) fn move_out(t: &Scratch, name: &str) {
    fs::create_dir_all(t.0.join("envs")).unwrap();
    fs::rename(venv(t), outside(t, name)).unwrap();
    link(t, name);
}
fn copy(from: &Path, to: &Path) {
    let done = Command::new("cp").arg("-a").args([from, to]).status();
    assert!(done.unwrap().success());
}
/// A project with one test, which needs the plugin `demo` of its environment.
fn project(name: &str) -> Scratch {
    let t = Scratch::new(name);
    python(&t);
    plugin(&t);
    t
}
fn site(env: &Path) -> PathBuf {
    let lib = fs::read_dir(env.join("lib")).unwrap().next().unwrap();
    lib.unwrap().path().join("site-packages")
}
fn append(path: PathBuf, text: &str) {
    let old = fs::read_to_string(&path).unwrap_or_default();
    fs::write(path, format!("{old}{text}")).unwrap();
}

struct Live(WorktreeEngine, Instant, u64);
impl Live {
    fn start(t: &Scratch) -> Self {
        let e = WorktreeEngine::start(registration(t), Seed::default(), 0).unwrap();
        Self(e, Instant::now(), 0)
    }
    fn pump(&mut self) -> Option<ResultBatch> {
        pump(&mut self.0, self.1.elapsed().as_millis() as u64 + self.2)
    }
    /// To the next look at the whole worktree, which git-ignored files need.
    fn pass(&mut self) {
        self.2 += 31_000;
    }
    fn outcome(&self) -> Option<Outcome> {
        let (c, status) = (self.0.control(), self.0.status());
        let [file] = status.files.as_slice() else {
            return None;
        };
        let known = file.known.as_ref()?;
        (c.ready && !c.running && file.current).then(|| known.states[0].outcome)
    }
    #[track_caller]
    fn ends(&mut self, wanted: Outcome) {
        let start = Instant::now();
        while self.outcome() != Some(wanted) {
            self.pump();
            let left = start.elapsed() < Duration::from_secs(20);
            assert!(left, "no {wanted:?}: {:?}", self.0.status());
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    /// A whole look at the worktree and the runs that it brings.
    fn runs_of_a_pass(&mut self) -> usize {
        self.pass();
        let (mut runs, start) = (0, Instant::now());
        while start.elapsed() < Duration::from_secs(2) || self.0.control().running {
            runs += usize::from(self.pump().is_some());
            std::thread::sleep(Duration::from_millis(4));
        }
        runs
    }
    fn key(&self) -> String {
        self.0.status().files[0].key.clone()
    }
}

#[test]
fn it_runs_and_an_unchanged_environment_runs_nothing_again() {
    // Git lists the link when only a folder of this name is ignored.
    for ignored in [".venv/\n", ".venv\n"] {
        let t = project("linked-py");
        t.write(".gitignore", &format!("{ignored}__pycache__/\n"));
        move_out(&t, "one");
        let mut e = Live::start(&t);
        e.ends(Outcome::Pass);
        assert!(e.0.failed_runners().is_empty());
        let key = e.key();
        assert_eq!(e.runs_of_a_pass(), 0, "{ignored:?}");
        assert!(e.0.confirm_inputs(1234).unwrap());
        assert_eq!((e.outcome(), e.key()), (Some(Outcome::Pass), key));
        e.0.shutdown().unwrap();
    }
}

/// Each change is one behind the link: nothing in the worktree moves.
#[test]
fn a_change_behind_the_link_withdraws_the_result_and_runs_again() {
    type Change = fn(&Path);
    let cases: [(&str, Outcome, Change); 7] = [
        ("new package", Outcome::Pass, |env| {
            fs::write(site(env).join("extra.py"), "").unwrap();
        }),
        ("another version", Outcome::Pass, |env| {
            let [old, new] = ["demo-1.dist-info", "demo-2.dist-info"].map(|d| site(env).join(d));
            fs::rename(old, new).unwrap();
        }),
        ("package removed", Outcome::Fail, |env| {
            fs::remove_dir_all(site(env).join("demo-1.dist-info")).unwrap();
        }),
        ("entry point", Outcome::Fail, |env| {
            let entry = site(env).join("demo-1.dist-info/entry_points.txt");
            assert_eq!(fs::read_to_string(&entry).unwrap(), DEMO);
            fs::write(entry, OTHER).unwrap();
        }),
        ("search path", Outcome::Pass, |env| {
            append(site(env).join("more.pth"), "# another\n");
        }),
        ("settings of the environment", Outcome::Pass, |env| {
            append(env.join("pyvenv.cfg"), "prompt = other\n");
        }),
        ("interpreter", Outcome::Pass, |env| {
            let python = env.join("bin/python");
            let real = fs::canonicalize(&python).unwrap();
            fs::remove_file(&python).unwrap();
            fs::copy(real, python).unwrap();
        }),
    ];
    for (name, wanted, change) in cases {
        let t = project("linked-py-changed");
        move_out(&t, "one");
        let mut e = Live::start(&t);
        e.ends(Outcome::Pass);
        let key = e.key();
        change(&outside(&t, "one"));
        assert!(!e.0.confirm_inputs(1234).unwrap(), "{name}");
        assert_eq!(e.outcome(), None, "{name}");
        e.ends(wanted);
        assert_ne!(e.key(), key, "{name}");
        e.0.shutdown().unwrap();
    }
}

/// As conda makes them. Its Python has the packages without that file.
#[test]
fn an_environment_without_settings_runs_until_it_gets_some() {
    let t = project("linked-py-bare");
    move_out(&t, "one");
    let env = outside(&t, "one");
    fs::rename(env.join("pyvenv.cfg"), env.join("off")).unwrap();
    let packages = site(&env);
    t.write("squeal.config.json", &format!(r#"{{"pytest":[{{"name":"py","python":".venv/bin/python","include":["test_sample.py"],"env":{{"PYTHONPATH":{packages:?}}}}}],"env":{{"allowlist":["PATH"]}},"baseline":{{"onStart":"lookup-then-run-missing"}}}}"#));
    let mut e = Live::start(&t);
    e.ends(Outcome::Pass);
    let key = e.key();
    assert_eq!(e.runs_of_a_pass(), 0);
    fs::rename(env.join("off"), env.join("pyvenv.cfg")).unwrap();
    assert!(!e.0.confirm_inputs(1234).unwrap());
    e.ends(Outcome::Pass);
    assert_ne!(e.key(), key);
    e.0.shutdown().unwrap();
}

/// The key follows what is in the environment, not where it is.
#[test]
fn the_link_may_move_break_or_become_a_folder() {
    let t = project("linked-py-moved");
    move_out(&t, "one");
    let [one, same, other] = ["one", "same", "other"].map(|n| outside(&t, n));
    copy(&one, &same);
    copy(&one, &other);
    fs::remove_dir_all(site(&other).join("demo-1.dist-info")).unwrap();
    let mut e = Live::start(&t);
    e.ends(Outcome::Pass);
    let key = e.key();
    // Another environment, and back.
    link(&t, "other");
    assert!(!e.0.confirm_inputs(1234).unwrap());
    e.ends(Outcome::Fail);
    assert_ne!(e.key(), key);
    link(&t, "same");
    assert!(!e.0.confirm_inputs(1234).unwrap());
    e.ends(Outcome::Pass);
    assert_eq!(e.key(), key);
    // A link to nothing leaves no result that stands.
    link(&t, "gone");
    assert!(!e.0.confirm_inputs(1234).unwrap());
    e.runs_of_a_pass();
    assert_eq!(e.outcome(), None);
    link(&t, "other");
    e.pass();
    e.ends(Outcome::Fail);
    // A folder of the worktree itself, and out again.
    fs::remove_file(venv(&t)).unwrap();
    copy(&one, &venv(&t));
    e.pass();
    e.ends(Outcome::Pass);
    fs::remove_dir_all(venv(&t)).unwrap();
    link(&t, "other");
    e.pass();
    e.ends(Outcome::Fail);
    // A link to a folder of the same worktree.
    copy(&one, &t.0.join("repo/.own"));
    t.write(".gitignore", ".venv\n.own/\n__pycache__/\n");
    fs::remove_file(venv(&t)).unwrap();
    symlink(".own", venv(&t)).unwrap();
    e.pass();
    e.ends(Outcome::Pass);
    append(t.0.join("repo/.own/pyvenv.cfg"), "prompt = other\n");
    assert!(!e.0.confirm_inputs(1234).unwrap());
    e.ends(Outcome::Pass);
    e.0.shutdown().unwrap();
}

/// So a worktree with a link takes the results of the one it links to.
#[test]
fn a_link_and_a_folder_with_the_same_environment_have_the_same_key() {
    let t = project("linked-py-same");
    let mut keys = vec![];
    for linked in [false, true] {
        if linked {
            move_out(&t, "one");
        }
        let mut e = Live::start(&t);
        e.ends(Outcome::Pass);
        keys.push(e.key());
        e.0.shutdown().unwrap();
    }
    assert_eq!(keys[0], keys[1]);
}

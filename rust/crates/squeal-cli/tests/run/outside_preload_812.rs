//! 032-1248: a debugger's auto attach sets `NODE_OPTIONS=--require <file>` in each
//! terminal, with a file that is in no worktree. The daemon inherits that. Its
//! listing used to end at that name each time, also after a restart.
use super::repo::Repo;
use std::{
    fs,
    path::Path,
    process::Output,
    time::{Duration, Instant},
};

const TEST: &str = "import {test} from 'node:test';\
    test('t',async()=>{await new Promise(r=>setTimeout(r,globalThis.slow??0));\
    if(globalThis.booted!==1)throw Error('ouch')});";

struct Shell {
    r: Repo,
    options: String,
}
impl Shell {
    fn new(options: String) -> Self {
        let r = Repo::new();
        let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}]}"#;
        r.put("squeal.config.json", config);
        r.put("a.test.mjs", TEST);
        Self { r, options }
    }
    fn code(&self, args: &[&str]) -> (Option<i32>, String) {
        let mut cmd = self.r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = cmd.env("NODE_OPTIONS", &self.options).args(args).output();
        let out = out.unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.code(), String::from_utf8(text).unwrap())
    }
    fn is(&self, args: &[&str], code: i32) {
        let (got, text) = self.code(args);
        assert_eq!(got, Some(code), "{} {args:?}: {text}", self.options);
    }
    fn status(&self, code: i32) {
        self.is(&["status", "--wait", "30000", "a.test.mjs"], code);
    }
    /// The TypeScript program, with which the store of a 0.1 release begins.
    fn stable(&self, args: &[&str]) {
        let out = self.ts(args);
        assert!(out.status.success(), "{args:?}: {out:?}");
    }
    fn ts(&self, args: &[&str]) -> Output {
        let cli = "/../../../plugins/claude-code/stable812/dist/cli/squeal.mjs";
        let cli = [env!("CARGO_MANIFEST_DIR"), cli].concat();
        let mut cmd = self.r.cmd("node");
        let cmd = cmd.env("NODE_OPTIONS", &self.options).arg(cli).args(args);
        cmd.output().unwrap()
    }
    fn stable_passes(&self) {
        self.stable(&["start"]);
        self.stable(&["status", "--wait", "30000", "a.test.mjs"]);
    }
    fn count(&self, from: &str) -> i64 {
        let query = format!("SELECT count(*) FROM {from}");
        self.r.db().query_row(&query, [], |r| r.get(0)).unwrap()
    }
}

/// Not in the temporary folder: what is there counts as made by a test.
fn place() -> tempfile::TempDir {
    place_in(env!("CARGO_TARGET_TMPDIR"))
}
fn place_in(folder: &str) -> tempfile::TempDir {
    let mut place = tempfile::Builder::new();
    let place = place.prefix("two words ").tempdir_in(folder).unwrap();
    for name in ["boot.cjs", "boot.mjs"] {
        fs::write(place.path().join(name), "globalThis.booted=1;").unwrap();
    }
    fs::write(place.path().join("second.cjs"), "globalThis.booted=1;").unwrap();
    let first = "require('./second.cjs');";
    fs::write(place.path().join("first.cjs"), first).unwrap();
    place
}

fn from_the_first_start_and_the_next(options: impl Fn(&Path) -> String) {
    let place = place();
    let s = Shell::new(options(&place.path().canonicalize().unwrap()));
    s.is(&["run", "--all", "--wait", "30000"], 0);
    s.r.stop();
    s.is(&["start"], 0);
    s.status(0);
}

#[test]
fn a_preload_outside_the_worktree_costs_no_result_however_it_is_named() {
    let quoted = |file: &str| {
        let file = file.to_owned();
        move |p: &Path| format!("--require \"{}\"", p.join(&file).display())
    };
    from_the_first_start_and_the_next(quoted("boot.cjs"));
    from_the_first_start_and_the_next(quoted("first.cjs"));
    from_the_first_start_and_the_next(|p| format!("-r \"{}\"", p.join("boot.cjs").display()));
    from_the_first_start_and_the_next(|p| {
        let url = p.join("boot.mjs").display().to_string().replace(' ', "%20");
        format!("--import=file://{url}")
    });
}

#[test]
fn an_edit_of_a_preload_outside_the_worktree_runs_the_tests_again() {
    let place = place();
    let boot = place.path().canonicalize().unwrap().join("boot.cjs");
    let s = Shell::new(format!("--require \"{}\"", boot.display()));
    s.is(&["run", "--all", "--wait", "30000"], 0);
    for (text, code) in [("2", 1), ("1", 0)] {
        fs::write(&boot, format!("globalThis.booted={text};")).unwrap();
        s.status(code);
    }
    // Also while no daemon was there to see it.
    s.r.stop();
    fs::write(&boot, "globalThis.booted=2;").unwrap();
    s.is(&["start"], 0);
    s.status(1);
}

/// 0.1.812 itself did not start with one. The daemon runs, says which runner
/// cannot, and needs no restart once the file is there.
#[test]
fn a_preload_that_is_not_there_is_named_until_it_comes() {
    let place = place();
    let late = place.path().canonicalize().unwrap().join("late.cjs");
    let s = Shell::new(format!("--require \"{}\"", late.display()));
    let (code, text) = s.code(&["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(3), "{text}");
    s.status(3);
    let (_, text) = s.code(&["status"]);
    assert!(text.contains("could not list its test files"), "{text}");
    fs::write(&late, "globalThis.booted=1;").unwrap();
    s.status(0);
}

/// 032-1253: 0.1.812 keeps such a file beside those of the worktree. The daemon
/// did not start on that store, in any shell. `waiting`: its last edit is
/// recorded too, and the test that it runs was not through.
fn from_a_stable_store(waiting: bool, same_shell: bool) {
    // In no other repository: the stable looks for no edits there.
    let place = place_in("/var/tmp");
    let boot = place.path().canonicalize().unwrap().join("boot.cjs");
    let good = fs::read_to_string(&boot).unwrap();
    let mut s = Shell::new(format!("--require \"{}\"", boot.display()));
    s.stable_passes();
    if waiting {
        fs::write(&boot, format!("{good}globalThis.slow=60000;")).unwrap();
        let end = Instant::now() + Duration::from_secs(30);
        while s.count("revisions WHERE changes LIKE '%\"../%boot.cjs\"%'") == 0 {
            let out = s.ts(&["status", "--wait", "500", "a.test.mjs"]);
            assert!(Instant::now() < end, "the stable saw no edit: {out:?}");
        }
    }
    s.stable(&["stop"]);
    fs::write(&boot, &good).unwrap();
    assert_eq!(s.count("file_hashes WHERE path LIKE '../%boot.cjs'"), 1);
    let options = s.options.clone();
    if !same_shell {
        s.options.clear();
    }
    s.is(&["start"], 0);
    s.status(i32::from(!same_shell));
    s.is(&["stop"], 0);
    // The way back, and here again.
    s.options = options;
    s.stable_passes();
    s.stable(&["stop"]);
    s.is(&["start"], 0);
    s.status(0);
}

#[test]
fn a_stable_store_that_names_a_preload_outside_starts_in_the_same_shell() {
    from_a_stable_store(false, true);
}

#[test]
fn a_stable_store_that_names_a_preload_outside_starts_in_another_shell() {
    from_a_stable_store(false, false);
}

#[test]
fn a_stable_store_with_an_unanswered_edit_of_a_preload_outside_starts() {
    from_a_stable_store(true, true);
}

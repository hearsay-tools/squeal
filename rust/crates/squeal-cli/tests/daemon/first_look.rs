//! 032-1051: files change while no daemon runs, and `squeal start` begins one.
//! Until it has compared the disk with what it recorded, a stored pass can be
//! outdated, and no command may call it current. Git holds that look here.
use super::no_watcher::{DOUBT, doubted, project, say, write};
use super::*;
use std::{fs, path::Path, process::Child, process::Stdio, thread};

mod folders;

/// Holds a call that has the word in `<git>.armed`, until that file is gone.
const GIT: &str = r#"#!/bin/sh
if read -r word 2>/dev/null <"$0.armed"; then
    case " $* " in *" $word "*)
        : >"$0.held"
        while [ -e "$0.armed" ]; do /bin/sleep 0.01; done ;;
    esac
fi
exec /usr/bin/git "$@"
"#;
/// Before the daemon has registered the worktree, and after it.
const CUTS: [&str; 2] = ["rev-parse", "ls-files"];
/// A command looks for 2 s, and then says so.
const BOUND: Duration = Duration::from_secs(8);
const LAZY: &str = "import test from 'node:test'; test('a',async()=>{await import('./b.mjs')});";

struct Gate(PathBuf);
impl Gate {
    fn new(repo: &Repo) -> Self {
        let git = repo.runtime.join("gate/git");
        fs::create_dir_all(git.parent().unwrap()).unwrap();
        fs::write(&git, GIT).unwrap();
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
        Self(git)
    }
    /// `squeal start` whose daemon uses this git.
    fn start(&self, repo: &Repo, root: &Path) -> Command {
        let path = std::env::var("PATH").unwrap();
        let mut cmd = repo.cli();
        cmd.arg("start").current_dir(root);
        cmd.env(
            "PATH",
            format!("{}:{path}", self.0.parent().unwrap().display()),
        );
        cmd
    }
    fn arm(&self, word: &str) {
        let _ = fs::remove_file(self.0.with_extension("held"));
        fs::write(self.0.with_extension("armed"), format!("{word}\n")).unwrap();
    }
    fn held(&self) {
        let by = Instant::now() + Duration::from_secs(20);
        while !self.0.with_extension("held").exists() {
            assert!(Instant::now() < by, "nobody asked git");
            thread::sleep(Duration::from_millis(5));
        }
    }
    fn open(&self) {
        let _ = fs::remove_file(self.0.with_extension("armed"));
    }
}
impl Drop for Gate {
    fn drop(&mut self) {
        self.open();
    }
}

fn spawn(mut cmd: Command) -> Child {
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn settle(repo: &Repo, exit: i32) {
    let asked = ["status", "--wait", "20000", "a.test.mjs"];
    let (code, text) = say(&mut repo.cli(), &asked);
    assert_eq!(code, Some(exit), "{text}");
}

/// Ends as after a crash or a loss of power: nothing is written.
fn kill(repo: &Repo) {
    let (layout, owner) = repo.ready();
    let pid = call(&layout, &owner, Request::Stats)["pid"]
        .as_i64()
        .unwrap();
    let kill = Command::new("kill").args(["-9", &pid.to_string()]).status();
    assert!(kill.unwrap().success());
    let by = end();
    while Path::new(&format!("/proc/{pid}/exe")).exists() {
        assert!(Instant::now() < by, "{pid} lives");
        thread::sleep(Duration::from_millis(5));
    }
}

fn stop(repo: &Repo) {
    assert_eq!(say(&mut repo.cli(), &["stop"]).0, Some(0));
}

/// Every command at once, while the daemon looks.
fn all_doubt(repo: &Repo, cut: &str) {
    thread::scope(|all| {
        for (args, exit) in DOUBT {
            // Before the registration a second start waits for the first.
            if args == ["start"] && cut == CUTS[0] {
                continue;
            }
            all.spawn(move || {
                let began = Instant::now();
                let out = repo.cli().args(args).output().unwrap();
                let text = String::from_utf8(out.stdout).unwrap();
                assert_eq!(out.status.code(), Some(exit), "{cut} {args:?}: {text}");
                doubted(args, &text);
                assert!(began.elapsed() < BOUND, "{cut} {args:?}");
            });
        }
    });
}

/// `edit` gets a text that no earlier round had: a result of the same bytes
/// would be known.
fn edited_while_stopped(end: fn(&Repo), before: &str, edit: impl Fn(&Repo, &str)) {
    let repo = project();
    fs::write(repo.root.join(".gitignore"), "ignored.mjs\n").unwrap();
    fs::write(repo.root.join("ignored.mjs"), "").unwrap();
    fs::write(repo.root.join("b.mjs"), "export const b = 1;\n").unwrap();
    fs::write(repo.root.join("a.test.mjs"), before).unwrap();
    let gate = Gate::new(&repo);
    assert!(gate.start(&repo, &repo.root).status().unwrap().success());
    settle(&repo, 0);
    let good = fs::read_to_string(repo.root.join("a.test.mjs")).unwrap();
    for cut in CUTS {
        end(&repo);
        edit(&repo, &format!("throw Error('{cut}')"));
        gate.arm(cut);
        let start = spawn(gate.start(&repo, &repo.root));
        gate.held();
        all_doubt(&repo, cut);
        gate.open();
        let out = start.wait_with_output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        assert_eq!(out.status.code(), Some(0), "{cut}: {text}");
        assert!(!text.contains("file current"), "{cut}: {text}");
        settle(&repo, 1);
        fs::write(repo.root.join("a.test.mjs"), &good).unwrap();
        fs::write(repo.root.join("b.mjs"), "export const b = 1;\n").unwrap();
        fs::write(repo.root.join("ignored.mjs"), "").unwrap();
        settle(&repo, 0);
    }
    // Nothing is held: this start speaks as soon as the first look is saved.
    end(&repo);
    edit(&repo, "throw Error('at once')");
    let (code, text) = say(&mut gate.start(&repo, &repo.root), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(!text.contains("file current"), "{text}");
    settle(&repo, 1);
}

#[test]
fn an_edit_between_stop_and_start_leaves_no_pass_current() {
    let plain = "import test from 'node:test'; test('a',()=>{});";
    edited_while_stopped(stop, plain, write);
}

#[test]
fn an_edit_after_a_killed_daemon_leaves_no_pass_of_a_lazy_import_current() {
    edited_while_stopped(kill, LAZY, |r, text| {
        fs::write(r.root.join("b.mjs"), text).unwrap();
    });
}

#[test]
fn an_edit_of_a_file_that_git_ignores_leaves_no_pass_current() {
    let before = "import './ignored.mjs'; import test from 'node:test'; test('a',()=>{});";
    edited_while_stopped(stop, before, |r, text| {
        fs::write(r.root.join("ignored.mjs"), text).unwrap();
    });
}

/// The daemon notes a little after the result that the run which `--wait` asked
/// for has ended. A stop before that leaves the request, and the next start runs
/// the file once more.
fn answered(repo: &Repo) {
    let db = Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
    let asked = "SELECT value FROM meta WHERE key='retries'";
    let by = end();
    loop {
        let asked: String = db.query_row(asked, [], |r| r.get(0)).unwrap();
        if !asked.contains(r#""end":null"#) {
            return;
        }
        assert!(Instant::now() < by, "{asked}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// The number of runs, and the text of a new start.
fn restarted(repo: &Repo) -> (i64, String) {
    let (code, text) = say(&mut repo.cli(), &["start"]);
    assert_eq!(code, Some(0), "{text}");
    let db = Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
    let runs = db.query_row("SELECT count(*) FROM runs", [], |r| r.get(0));
    (runs.unwrap(), text)
}

#[test]
fn a_start_with_nothing_changed_says_all_current_without_a_run() {
    let repo = project();
    let (code, _) = say(&mut repo.cli(), &["start"]);
    assert_eq!(code, Some(0));
    settle(&repo, 0);
    answered(&repo);
    let mut runs = None;
    for end in [stop, kill, stop] {
        end(&repo);
        let (n, text) = restarted(&repo);
        // Seen once in 96 rounds: one file queued. The next one says why.
        if !text.contains("all 1 test file current") {
            let why = say(&mut repo.cli(), &["why", "a.test.mjs"]).1;
            let full = say(&mut repo.cli(), &["status", "--full"]).1;
            panic!("{text}\n{why}\n{full}");
        }
        let (code, text) = say(&mut repo.cli(), &["status"]);
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains("all 1 test file current"), "{text}");
        assert_eq!(*runs.get_or_insert(n), n, "{text}");
    }
}

/// The first look took longer than an answer of the daemon may, and ended within
/// the time of the command. The question after it has time of its own (032-1439).
/// A look that does not end leaves the command its 2 s, and no more.
#[test]
fn a_start_gives_up_on_a_slow_first_look_only_at_the_end_of_its_time() {
    let repo = project();
    let gate = Gate::new(&repo);
    assert_eq!(say(&mut gate.start(&repo, &repo.root), &[]).0, Some(0));
    settle(&repo, 0);
    answered(&repo);
    for ends in [true, false] {
        stop(&repo);
        gate.arm(CUTS[1]);
        let began = Instant::now();
        let start = spawn(gate.start(&repo, &repo.root));
        gate.held();
        // The daemon has compared the files, and cannot store that yet.
        let db = Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        db.execute_batch("BEGIN IMMEDIATE").unwrap();
        gate.open();
        let out = if ends {
            thread::sleep(Duration::from_millis(1200));
            db.execute_batch("COMMIT").unwrap();
            start.wait_with_output().unwrap()
        } else {
            let out = start.wait_with_output().unwrap();
            db.execute_batch("COMMIT").unwrap();
            out
        };
        let took = began.elapsed();
        let text = String::from_utf8(out.stdout).unwrap();
        let current = text.contains("all 1 test file current");
        // On a slow computer the first look can need all of it, too.
        let whole = took >= Duration::from_secs(2);
        assert!(ends && current || whole, "{ends} {took:?}: {text}");
        assert!(ends || text.contains("No verdict"), "{took:?}: {text}");
        assert!(took < BOUND, "{took:?}");
        println!("{ends} {took:?}");
    }
}

/// What an install of version `n` leaves in a folder that worktrees share.
fn install(at: &Path, n: u8) {
    let dep = at.join("dep");
    fs::create_dir_all(&dep).unwrap();
    fs::write(dep.join("index.js"), format!("export default {n};")).unwrap();
    let manifest = format!(r#"{{"name":"dep","version":"{n}.0.0","type":"module"}}"#);
    fs::write(dep.join("package.json"), manifest).unwrap();
    let lock = format!(r#"{{"packages":{{"node_modules/dep":{{"version":"{n}.0.0"}}}}}}"#);
    fs::write(at.join(".package-lock.json"), lock).unwrap();
}

/// The listing does not look behind a link, so it knows nothing of the lockfile
/// there. That is no news: the fingerprint of the install answers for it.
#[test]
fn a_linked_install_is_current_at_a_start_only_if_it_did_not_change() {
    let repo = project();
    let shared = repo.runtime.join("shared");
    install(&shared, 1);
    std::os::unix::fs::symlink(&shared, repo.root.join("node_modules")).unwrap();
    fs::write(repo.root.join(".gitignore"), "node_modules\n").unwrap();
    let test = "import test from 'node:test'; import n from 'dep'; \
                test('a',()=>{if(n!==1)throw Error('wrong')});";
    fs::write(repo.root.join("a.test.mjs"), test).unwrap();
    assert_eq!(say(&mut repo.cli(), &["start"]).0, Some(0));
    settle(&repo, 0);
    answered(&repo);
    let mut runs = None;
    for end in [stop, kill, stop] {
        end(&repo);
        let (n, text) = restarted(&repo);
        assert!(text.contains("all 1 test file current"), "{text}");
        let (code, text) = say(&mut repo.cli(), &["status"]);
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains("all 1 test file current"), "{text}");
        assert_eq!(*runs.get_or_insert(n), n, "{text}");
    }
    for (n, exit) in [(2, 1), (1, 0), (3, 1)] {
        stop(&repo);
        install(&shared, n);
        let (code, text) = say(&mut repo.cli(), &["start"]);
        assert_eq!(code, Some(0), "{text}");
        // The first version is known, so only then a pass may be told.
        let passes = text.contains("Known failures: 0; all 1 test file current");
        assert!(exit == 0 || !passes, "{n}: {text}");
        settle(&repo, exit);
    }
}

/// Two projects with a linked install each, and a runner host that waits as long
/// as `hold` is there, or ends as long as `fail` is.
struct Linked {
    repo: Repo,
    shared: [PathBuf; 2],
}
impl Linked {
    fn new() -> Self {
        let repo = project();
        let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]},
            {"name":"sub","cwd":"sub","include":["*.test.mjs"]}],"coverage":{"enabled":false}}"#;
        fs::write(repo.root.join("squeal.config.json"), config).unwrap();
        fs::write(repo.root.join(".gitignore"), "node_modules\n").unwrap();
        fs::create_dir(repo.root.join("sub")).unwrap();
        let shared = ["one", "two"].map(|name| repo.runtime.join(name));
        for (at, dir) in shared.iter().zip(["", "sub"]) {
            install(at, 1);
            let dir = repo.root.join(dir);
            std::os::unix::fs::symlink(at, dir.join("node_modules")).unwrap();
            let test = "import test from 'node:test'; import n from 'dep'; \
                        test('a',()=>{if(n!==1)throw Error('wrong')});";
            fs::write(dir.join("a.test.mjs"), test).unwrap();
        }
        let real = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../plugins/claude-code/dist/cli/squeal.mjs")
            .canonicalize()
            .unwrap();
        let (hold, mute) = (repo.runtime.join("hold"), repo.runtime.join("mute"));
        let text = format!(
            "import fs from 'node:fs'; \
             const gone = async (word) => {{ while (fs.existsSync(word)) \
             await new Promise((r) => setTimeout(r, 10)); }}; await gone({hold:?}); \
             const say = process.stdout.write.bind(process.stdout); let last; \
             process.stdout.write = (line) => {{ \
             last = last ? last.then(() => gone({mute:?})) : Promise.resolve(); \
             last = last.then(() => say(line)); return true; }}; \
             process.argv[1] = {real:?}; await import({real:?});"
        );
        fs::write(repo.runtime.join("host.mjs"), text).unwrap();
        let linked = Self { repo, shared };
        linked.start();
        linked.settle(0);
        linked
    }
    fn start(&self) -> String {
        let mut cmd = self.repo.cli();
        cmd.env("SQUEAL_RUNNER_HOST", self.repo.runtime.join("host.mjs"));
        let (code, text) = say(&mut cmd, &["start"]);
        assert_eq!(code, Some(0), "{text}");
        text
    }
    fn settle(&self, exit: i32) {
        let asked = ["status", "--wait", "20000", "a.test.mjs", "sub/a.test.mjs"];
        let (code, text) = say(&mut self.repo.cli(), &asked);
        assert_eq!(code, Some(exit), "{text}");
    }
}

/// No runner answers here before the start does, so the packages are compared
/// without one. Each folder that has its own must be as the keys have it, and
/// a daemon that does not write that row leaves it without a value.
#[test]
fn a_start_compares_linked_installs_before_a_runner_answers() {
    let linked = Linked::new();
    let (repo, shared) = (&linked.repo, &linked.shared);
    let hold = repo.runtime.join("hold");
    let sql = |text: &str| {
        let db = Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
        assert_eq!(db.execute(text, []).unwrap(), 1, "{text}");
    };
    let other = "UPDATE worktrees SET registered_at=registered_at-1";
    let none = "DELETE FROM meta WHERE key LIKE 'dev.ledger.%.installs'";
    let same: &dyn Fn() = &|| {};
    let cases: [(&str, bool, i32, &dyn Fn()); 8] = [
        ("unchanged", true, 0, same),
        ("another daemon in between", false, 0, &|| sql(other)),
        ("no row", false, 0, &|| sql(none)),
        ("unchanged again", true, 0, same),
        ("the first changed", false, 1, &|| install(&shared[0], 2)),
        ("and back", false, 0, &|| install(&shared[0], 1)),
        ("the second changed", false, 1, &|| install(&shared[1], 3)),
        ("a failure is current too", true, 1, same),
    ];
    for (name, current, exit, change) in cases {
        stop(repo);
        change();
        fs::write(&hold, "").unwrap();
        let text = linked.start();
        let all = text.contains("all 2 test files current");
        assert_eq!(all, current, "{name}: {text}");
        assert_eq!(!text.contains("No verdict"), current, "{name}: {text}");
        fs::remove_file(&hold).unwrap();
        linked.settle(exit);
    }
}

/// The runners start and then list nothing, so no inventory reads the install
/// that changes now. The start keeps its word until then, and no longer.
#[test]
fn a_linked_install_that_changes_after_a_start_needs_no_listing_to_be_seen() {
    let linked = Linked::new();
    let repo = &linked.repo;
    let mute = repo.runtime.join("mute");
    stop(repo);
    fs::write(&mute, "").unwrap();
    let all = "all 2 test files current";
    let text = linked.start();
    assert!(text.contains(all), "{text}");
    thread::sleep(Duration::from_millis(1500));
    let status = || say(&mut repo.cli(), &["status"]).1;
    let text = status();
    assert!(text.contains(all), "{text}");
    install(&linked.shared[1], 2);
    let changed = Instant::now();
    while status().contains(all) {
        assert!(changed.elapsed() < BOUND, "{}", status());
        thread::sleep(Duration::from_millis(50));
    }
    fs::remove_file(&mute).unwrap();
    linked.settle(1);
}

#[test]
fn the_first_look_of_one_worktree_silences_no_other() {
    let repo = project();
    let gate = Gate::new(&repo);
    let other = repo.runtime.join("other");
    let add = ["worktree", "add", "--detach", "-q"];
    let added = repo.command("git").args(add).arg(&other).status().unwrap();
    assert!(added.success());
    let at = |root: &Path, args: &[&str]| say(repo.cli().current_dir(root), args);
    assert!(gate.start(&repo, &repo.root).status().unwrap().success());
    settle(&repo, 0);
    assert!(gate.start(&repo, &other).status().unwrap().success());
    let wait = ["status", "--wait", "20000", "a.test.mjs"];
    assert_eq!(at(&other, &wait).0, Some(0));
    assert_eq!(at(&other, &["stop"]).0, Some(0));
    for cut in CUTS {
        gate.arm(cut);
        let start = spawn(gate.start(&repo, &other));
        gate.held();
        let (code, text) = at(&other, &["status"]);
        assert_eq!(code, Some(3), "{cut}: {text}");
        let (code, text) = at(&repo.root, &["status"]);
        assert_eq!(code, Some(0), "{cut}: {text}");
        assert!(text.contains("all 1 test file current"), "{cut}: {text}");
        gate.open();
        assert!(start.wait_with_output().unwrap().status.success());
        assert_eq!(at(&other, &wait).0, Some(0));
        let (code, text) = at(&other, &["status"]);
        assert_eq!(code, Some(0), "{cut}: {text}");
        assert_eq!(at(&other, &["stop"]).0, Some(0));
    }
}

/// Nobody will look any more, so no command waits. The text names the changed
/// file, as it does after every stop.
#[test]
fn a_daemon_killed_before_its_first_look_leaves_no_command_waiting() {
    let repo = project();
    let gate = Gate::new(&repo);
    assert!(gate.start(&repo, &repo.root).status().unwrap().success());
    settle(&repo, 0);
    stop(&repo);
    write(&repo, "throw Error('broken')");
    gate.arm(CUTS[1]);
    let start = spawn(gate.start(&repo, &repo.root));
    gate.held();
    assert!(start.wait_with_output().unwrap().status.success());
    kill(&repo);
    gate.open();
    let began = Instant::now();
    let (code, text) = say(&mut repo.cli(), &["status"]);
    assert_eq!(code, Some(3), "{text}");
    assert!(began.elapsed() < Duration::from_millis(1500), "{text}");
    assert!(text.contains("No daemon is running"), "{text}");
    assert!(text.contains("changes on disk to 1 file"), "{text}");
}

#[test]
fn a_folder_that_cannot_be_read_leaves_no_pass_current_and_no_command_hanging() {
    let repo = project();
    let folder = repo.root.join("lib");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("b.mjs"), "").unwrap();
    let text = "import './lib/b.mjs'; import test from 'node:test'; test('a',()=>{});";
    fs::write(repo.root.join("a.test.mjs"), text).unwrap();
    assert_eq!(say(&mut repo.cli(), &["start"]).0, Some(0));
    settle(&repo, 0);
    stop(&repo);
    let mode = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o000);
    // The daemon goes on without the folder (032-1321).
    let wait = ["status", "--wait", "20000", "a.test.mjs"];
    for (args, exit) in [(&["start"][..], 0), (&["status"], 0), (&wait, 3)] {
        let began = Instant::now();
        let (code, text) = say(&mut repo.cli(), args);
        assert_eq!(code, Some(exit), "{args:?}: {text}");
        assert!(!text.contains("file current"), "{args:?}: {text}");
        assert!(began.elapsed() < BOUND, "{args:?}: {text}");
        let why = "it reads lib/b.mjs, and Squeal may not open a folder on the way";
        assert!(exit == 0 || text.contains(why), "{text}");
    }
    mode(0o755);
    let (code, text) = say(&mut repo.cli(), &wait);
    assert_eq!(code, Some(0), "{text}");
    settle(&repo, 0);
}

/// No stored result is there to doubt, so nobody waits.
#[test]
fn the_first_start_of_a_worktree_owes_no_look() {
    let repo = project();
    let gate = Gate::new(&repo);
    let owes = || {
        let db = Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
        let mark = "SELECT count(*) FROM meta WHERE key GLOB 'dev.ledger.*.unlooked'";
        db.query_row(mark, [], |r| r.get::<_, i64>(0)).unwrap()
    };
    for expected in [0, 1] {
        gate.arm(CUTS[1]);
        let start = spawn(gate.start(&repo, &repo.root));
        gate.held();
        assert_eq!(owes(), expected);
        gate.open();
        assert!(start.wait_with_output().unwrap().status.success());
        settle(&repo, 0);
        assert_eq!(owes(), 0);
        stop(&repo);
    }
}

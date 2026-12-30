//! The original late-Ready schedule (`research/beta-5-r6-start.md`): SessionStart
//! at 0 while the clone is Starting, Ready released at 2.6 s, the first edit
//! at 11 s with no readiness wait, then PostToolBatch only. Fresh worktree,
//! lookup-only, no earlier results. The edited test must run and its failure
//! be told exactly once. Run on Linux, from `rust/`:
//! `cargo test --locked -p squeal-cli --test startup -- --test-threads=4 --nocapture`
use squeal_daemon::{
    scratch::Scratch,
    service,
    socket::{self, Lifecycle, Request},
};
use squeal_json::{Value, object, to_string};
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const RELEASE: Duration = Duration::from_millis(2600);
const EDIT: Duration = Duration::from_secs(11);
/// What a session-start hook has from its entry to its end (`hook::budget`).
const BUDGET: Duration = Duration::from_millis(1800);
const FAILING: &str =
    "import test from 'node:test'; test('edit',()=>{throw Error('intentional')});";

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Interactive,
    Headless,
}

type Gate = Arc<(Mutex<bool>, Condvar)>;

struct Held {
    _temp: tempfile::TempDir,
    root: PathBuf,
    runtime: PathBuf,
    gate: Gate,
    daemon: Option<JoinHandle<std::io::Result<()>>>,
}

impl Held {
    /// A fresh seeded clone whose daemon is bound and held Starting.
    fn new() -> Self {
        Self::seeded().serve()
    }

    /// The seeded clone, no daemon yet.
    fn seeded() -> Self {
        let temp = tempfile::tempdir_in("/tmp").unwrap();
        let runtime = temp.path().canonicalize().unwrap();
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
        let root = runtime.join("repo");
        fs::create_dir(&root).unwrap();
        let held = Self {
            _temp: temp,
            root,
            runtime,
            gate: Arc::default(),
            daemon: None,
        };
        held.git(&["init", "-q"]);
        seed(&held.root);
        held.git(&["add", "."]);
        held.git(&[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-qm",
            "init",
        ]);
        Scratch::ensure_live(&held.root).unwrap();
        held
    }

    /// Bind the in-process daemon and hold it Starting.
    fn serve(self) -> Self {
        self.held(None)
    }

    fn held(mut self, opening: Option<bool>) -> Self {
        let held = &mut self;
        let (root, runtime, gate) = (held.root.clone(), held.runtime.clone(), held.gate.clone());
        held.daemon = Some(thread::spawn(move || {
            let hold = || {
                let (lock, open) = &*gate;
                let mut released = lock.lock().unwrap();
                while !*released {
                    released = open.wait(released).unwrap();
                }
            };
            if let Some(opening) = opening {
                service::serve_live_upgrading(opening, &root, Some(runtime), &hold)
            } else {
                service::serve_live_held(&root, Some(runtime), &hold)
            }
        }));
        let by = Instant::now() + Duration::from_secs(10);
        while held.lifecycle() != Some(Lifecycle::Starting) {
            assert!(Instant::now() < by, "never bound");
            thread::sleep(Duration::from_millis(5));
        }
        self
    }

    fn git(&self, args: &[&str]) {
        let ok = self.command("git", &self.root).args(args).status().unwrap();
        assert!(ok.success(), "git {args:?}");
    }

    fn command(&self, program: &str, cwd: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.runtime)
            .env("TMPDIR", &self.runtime)
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .current_dir(cwd);
        cmd
    }

    fn squeal(&self, cwd: &Path) -> Command {
        self.command(env!("CARGO_BIN_EXE_squeal"), cwd)
    }

    fn scratch(&self) -> Scratch {
        Scratch::open_live_in(&self.root, Some(self.runtime.clone())).unwrap()
    }

    fn lifecycle(&self) -> Option<Lifecycle> {
        let end = Instant::now() + Duration::from_millis(500);
        socket::ping(&self.scratch(), end).ok().map(|p| p.lifecycle)
    }

    fn release(&self) {
        let (lock, open) = &*self.gate;
        *lock.lock().unwrap() = true;
        open.notify_all();
    }

    /// A second worktree of the same clone.
    fn worktree(&self, name: &str) -> PathBuf {
        let path = self.runtime.join(name);
        self.git(&["worktree", "add", "-q", path.to_str().unwrap()]);
        path
    }

    fn hook(&self, at: &Path, form: Form, name: &str, event: &str, extra: Value) -> Output {
        let payload = self.payload(at, event, extra);
        let command = self.squeal(at);
        self.hook_payload(command, form, name, payload)
    }

    fn payload(&self, at: &Path, event: &str, extra: Value) -> Value {
        let mut payload = object! {
            "cwd" => ".",
            "session_id" => format!("s-{}", at.display()),
            "hook_event_name" => event, "source" => "startup", "prompt" => "edit x"
        };
        if let (Value::Object(p), Value::Object(e)) = (&mut payload, extra) {
            for (k, v) in e.iter() {
                p.insert(k.clone(), v.clone());
            }
        }
        payload
    }

    fn hook_payload(&self, mut command: Command, form: Form, name: &str, payload: Value) -> Output {
        if form == Form::Interactive {
            command.env("CLAUDE_CODE_SESSION_ATTENDED", "1");
        }
        let mut child = command
            .args(["hook", "claude-code", name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(to_string(&payload).as_bytes()).unwrap();
        drop(stdin);
        child.wait_with_output().unwrap()
    }

    fn pre_edit(&self, at: &Path, form: Form) {
        let file = at.join("x.test.mjs");
        let extra = object! {
            "tool_name" => "Edit",
            "tool_input" => object! {"file_path" => file.to_str().unwrap()}
        };
        let out = self.hook(at, form, "pre-tool-use", "PreToolUse", extra);
        assert!(out.status.success() && out.stdout.is_empty(), "{out:?}");
    }

    /// Batches 1.5 s apart (two more after the first telling), then Stop.
    fn told(&self, at: &Path, form: Form) -> Vec<String> {
        let edit = object! {"tool_calls" => vec![object! {"tool_name" => "Edit"}]};
        let mut told = vec![];
        let mut last = 9;
        for n in 0..10 {
            thread::sleep(Duration::from_millis(1500));
            let out = self.hook(at, form, "post-tool-batch", "PostToolBatch", edit.clone());
            let text = String::from_utf8_lossy(&out.stdout);
            if text.contains("intentional") {
                told.push(format!("batch {n}: {text}"));
                last = last.min(n + 2);
            }
            if n >= last {
                break;
            }
        }
        let stop = object! {"stop_hook_active" => false};
        let out = self.hook(at, form, "stop", "Stop", stop);
        let text = String::from_utf8_lossy(&out.stdout);
        if text.contains("intentional") {
            told.push(format!("stop: {text}"));
        }
        told
    }

    /// The edited bytes ran in this worktree: a failing result after revision 0.
    fn ran(&self, at: &Path) -> bool {
        let db = rusqlite::Connection::open(self.root.join(".git/squeal/store.sqlite")).unwrap();
        let id = worktree_id_of_real_path(at.to_str().unwrap());
        let sql = "SELECT EXISTS(SELECT 1 FROM results WHERE outcome='fail' AND revision>0 \
                   AND worktree_id=?1)";
        db.query_row(sql, [id], |row| row.get::<_, bool>(0))
            .unwrap()
    }
}

impl Held {
    /// The clone's single root row phase, if any (Stats).
    fn phase(&self) -> Option<String> {
        let end = Instant::now() + Duration::from_secs(8);
        let owner = socket::ping(&self.scratch(), end).ok()?;
        let stats = socket::call(&self.scratch(), &owner, &Request::Stats, end)
            .ok()?
            .ok()?;
        stats["roots"][0]["phase"].as_str().map(str::to_owned)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.release();
        let end = Instant::now() + Duration::from_secs(8);
        if let Ok(owner) = socket::ping(&self.scratch(), end) {
            let _ = socket::call(&self.scratch(), &owner, &Request::Shutdown, end);
        }
        if let Some(daemon) = self.daemon.take() {
            while !daemon.is_finished() && Instant::now() < end + Duration::from_secs(10) {
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

fn seed(root: &Path) {
    fs::write(
        root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    fs::write(
        root.join("x.test.mjs"),
        "import test from 'node:test'; test('pass',()=>{});",
    )
    .unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
}

fn at(t0: Instant, offset: Duration) {
    thread::sleep((t0 + offset).saturating_duration_since(Instant::now()));
}

/// A session start hands over in its last 450 ms. On a machine that stalls,
/// its time can end before that, and then nothing reaches the clone: a known
/// gap (`research/late-session-start.md`), not what these tests are about. Such
/// a set-up is made again in a fresh clone. A start that is lost with time left
/// is a fault, and its test stays red.
fn on_time<T>(mut set_up: impl FnMut() -> Result<T, Duration>) -> T {
    const TRIES: usize = 3;
    for n in 1..=TRIES {
        match set_up() {
            Ok(ready) => return ready,
            Err(took) => {
                eprintln!("set-up {n} of {TRIES}: a session start used up its time ({took:?})")
            }
        }
    }
    panic!("a session start used up its time in each of {TRIES} fresh clones");
}

/// What one SessionStart says, or how long it took if that was all its time.
fn start_says(held: &Held, at: &Path, form: Form, command: Command) -> Result<String, Duration> {
    let payload = held.payload(at, "SessionStart", object! {});
    let began = Instant::now();
    let out = held.hook_payload(command, form, "session-start", payload);
    let took = began.elapsed();
    assert!(out.status.success(), "{took:?} {out:?}");
    if took < BUDGET {
        Ok(String::from_utf8(out.stdout).unwrap())
    } else {
        Err(took)
    }
}

/// Its intent is accepted: nothing to say yet.
fn session_start(held: &Held, at: &Path, form: Form, command: Command) -> Result<(), Duration> {
    let said = start_says(held, at, form, command)?;
    assert!(said.is_empty(), "{said}");
    Ok(())
}

/// SessionStart in each worktree at once while Starting; Ready at 2.6 s.
fn late_start(held: &Held, trees: &[PathBuf], form: Form) -> Result<Instant, Duration> {
    let t0 = Instant::now();
    let starts: Vec<Result<(), Duration>> = thread::scope(|s| {
        let calls: Vec<_> = trees
            .iter()
            .map(|tree| s.spawn(move || session_start(held, tree, form, held.squeal(tree))))
            .collect();
        calls.into_iter().map(|c| c.join().unwrap()).collect()
    });
    starts.into_iter().collect::<Result<(), _>>()?;
    assert_eq!(
        held.lifecycle(),
        Some(Lifecycle::Starting),
        "held through SessionStart"
    );
    at(t0, RELEASE);
    held.release();
    Ok(t0)
}

fn expect_once(held: &Held, tree: &Path, form: Form) {
    let told = held.told(tree, form);
    let ran = held.ran(tree);
    let context = format!("{}: ran {ran}, told {told:#?}", tree.display());
    eprintln!("356 evidence: {context}");
    assert!(ran, "{context}");
    assert_eq!(told.len(), 1, "{context}");
}

#[test]
fn a_late_ready_first_edit_without_a_prompt_runs_and_is_told_once() {
    let (held, a, t0) = on_time(|| {
        let held = Held::new();
        let a = held.root.clone();
        let t0 = late_start(&held, std::slice::from_ref(&a), Form::Interactive)?;
        Ok((held, a, t0))
    });
    at(t0, EDIT);
    held.pre_edit(&a, Form::Interactive);
    fs::write(a.join("x.test.mjs"), FAILING).unwrap();
    expect_once(&held, &a, Form::Interactive);
}

#[test]
fn a_late_ready_first_edit_after_a_headless_prompt_runs_and_is_told_once() {
    let (held, a, t0) = on_time(|| {
        let held = Held::new();
        let a = held.root.clone();
        let t0 = late_start(&held, std::slice::from_ref(&a), Form::Headless)?;
        Ok((held, a, t0))
    });
    at(t0, EDIT);
    let prompt = held.hook(
        &a,
        Form::Headless,
        "user-prompt-submit",
        "UserPromptSubmit",
        object! {},
    );
    assert!(prompt.status.success(), "{prompt:?}");
    held.pre_edit(&a, Form::Headless);
    fs::write(a.join("x.test.mjs"), FAILING).unwrap();
    expect_once(&held, &a, Form::Headless);
}

#[test]
fn a_late_ready_first_edit_without_a_pre_hook_runs_and_is_told_once() {
    let (held, a, t0) = on_time(|| {
        let held = Held::new();
        let a = held.root.clone();
        let t0 = late_start(&held, std::slice::from_ref(&a), Form::Interactive)?;
        Ok((held, a, t0))
    });
    at(t0, EDIT);
    fs::write(a.join("x.test.mjs"), FAILING).unwrap();
    expect_once(&held, &a, Form::Interactive);
}

/// Two worktrees join the same startup: each root starts, each is told once.
#[test]
fn two_worktrees_joining_one_late_start_each_run_and_are_told_once() {
    let (held, trees, t0) = on_time(|| {
        let held = Held::new();
        let trees = [held.root.clone(), held.worktree("b")];
        let t0 = late_start(&held, &trees, Form::Interactive)?;
        Ok((held, trees, t0))
    });
    at(t0, EDIT);
    for (n, tree) in trees.iter().enumerate() {
        held.pre_edit(tree, Form::Interactive);
        // Distinct bytes: an identical file would reuse the other tree's result.
        fs::write(
            tree.join("x.test.mjs"),
            FAILING.replace("intentional", &format!("intentional {n}")),
        )
        .unwrap();
    }
    let held = &held;
    thread::scope(|s| {
        for tree in &trees {
            s.spawn(move || expect_once(held, tree, Form::Interactive));
        }
    });
}

/// Control (restored from `c8e2d409b1`, 032-369): `squeal stop
/// --until-start` issued while the clone is Starting (it waits for Ready)
/// after SessionStart's intent was accepted. Whichever order the stop and
/// the intent take after Ready, nothing runs or is told. Before 369 a stop
/// that read the intent's own `starting` row exited "invalid data" without
/// recording the stop; it now waits for that row and retires what it
/// produced. The two orders are cut deterministically in
/// `lifecycle/native_stop_tests.rs` and daemon `service/intake` tests;
/// the stdout and phase printed here only say which order a run took.
#[test]
fn a_held_stop_after_acceptance_starts_nothing() {
    let (held, a, t0) = on_time(|| {
        let held = Held::new();
        let a = held.root.clone();
        let t0 = Instant::now();
        session_start(&held, &a, Form::Interactive, held.squeal(&a))?;
        Ok((held, a, t0))
    });
    let stop = held
        .command(env!("CARGO_BIN_EXE_squeal"), &a)
        .args(["stop", "--until-start"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    at(t0, RELEASE);
    held.release();
    let stop = stop.wait_with_output().unwrap();
    eprintln!(
        "369 evidence: stop issued while Starting: {stop:?}; phase after: {:?}",
        held.phase()
    );
    assert!(stop.status.success(), "{stop:?}");
    at(t0, EDIT);
    held.pre_edit(&a, Form::Interactive);
    fs::write(a.join("x.test.mjs"), FAILING).unwrap();
    assert!(held.told(&a, Form::Interactive).is_empty());
    assert!(!held.ran(&a));
}

/// Control: the intent started the root, then `squeal stop --until-start`
/// retires it before the edit. Nothing runs or is told. The window between
/// the intent's permission and its effect is cut deterministically in the
/// daemon (`service/intake` tests); a stop issued while the clone is
/// Starting is `a_held_stop_after_acceptance_starts_nothing`.
#[test]
fn a_held_stop_after_the_intent_started_retires_it_and_tells_nothing() {
    let (held, a, t0) = on_time(|| {
        let held = Held::new();
        let a = held.root.clone();
        let t0 = Instant::now();
        session_start(&held, &a, Form::Interactive, held.squeal(&a))?;
        Ok((held, a, t0))
    });
    at(t0, RELEASE);
    held.release();
    let by = Instant::now() + Duration::from_secs(10);
    while held.phase() != Some("active".into()) {
        assert!(Instant::now() < by, "the intent never started the root");
        thread::sleep(Duration::from_millis(10));
    }
    let stop = held
        .command(env!("CARGO_BIN_EXE_squeal"), &a)
        .args(["stop", "--until-start"])
        .output()
        .unwrap();
    eprintln!("356 evidence: stop after the intent started: {stop:?}");
    assert!(stop.status.success(), "{stop:?}");
    assert_eq!(held.phase(), None);
    at(t0, EDIT);
    held.pre_edit(&a, Form::Interactive);
    fs::write(a.join("x.test.mjs"), FAILING).unwrap();
    assert!(held.told(&a, Form::Interactive).is_empty());
    assert!(!held.ran(&a));
}

/// Two SessionStarts for one root disagree while Starting: neither intent
/// starts it. The edit then waits for an ordinary registration.
#[test]
fn conflicting_intents_for_one_root_start_nothing() {
    let (held, a, t0) = on_time(|| {
        let held = Held::new();
        let a = held.root.clone();
        let t0 = Instant::now();
        session_start(&held, &a, Form::Interactive, held.squeal(&a))?;
        let mut other = held.squeal(&a);
        other.env("X356_OTHER", "1");
        let said = start_says(&held, &a, Form::Interactive, other)?;
        assert!(said.contains("No results at this start"), "{said}");
        Ok((held, a, t0))
    });
    at(t0, RELEASE);
    held.release();
    at(t0, EDIT);
    held.pre_edit(&a, Form::Interactive);
    fs::write(a.join("x.test.mjs"), FAILING).unwrap();
    let told = held.told(&a, Form::Interactive);
    eprintln!(
        "356 evidence: conflict: ran {}, told {told:#?}",
        held.ran(&a)
    );
    assert!(told.is_empty() && !held.ran(&a));
}

/// Already stopped: `squeal stop --until-start` before the clone starts.
/// SessionStart still reaches the Starting clone as before 356 (its launch
/// is unchanged); the intent's Preflight reads the held stop after Ready and
/// starts nothing. No root, no run, no telling.
#[test]
fn an_already_held_stop_starts_nothing_through_the_handoff() {
    let held = Held::seeded();
    let stop = held
        .command(env!("CARGO_BIN_EXE_squeal"), &held.root)
        .args(["stop", "--until-start"])
        .output()
        .unwrap();
    eprintln!("356 evidence: stop before start: {stop:?}");
    assert!(stop.status.success(), "{stop:?}");
    let held = held.serve();
    let a = held.root.clone();
    let t0 = Instant::now();
    let start = held.hook(
        &a,
        Form::Interactive,
        "session-start",
        "SessionStart",
        object! {},
    );
    assert!(
        start.status.success() && start.stdout.is_empty(),
        "{start:?}"
    );
    at(t0, RELEASE);
    held.release();
    at(t0, EDIT);
    held.pre_edit(&a, Form::Interactive);
    fs::write(a.join("x.test.mjs"), FAILING).unwrap();
    assert!(held.told(&a, Form::Interactive).is_empty());
    assert!(!held.ran(&a));
    let end = Instant::now() + Duration::from_secs(8);
    let owner = socket::ping(&held.scratch(), end).unwrap();
    let stats = socket::call(&held.scratch(), &owner, &Request::Stats, end)
        .unwrap()
        .unwrap();
    assert_eq!(
        stats["roots"].as_array().map(Vec::len),
        Some(0),
        "{stats:?}"
    );
}

/// The daemon has the wish but is still opening the store. A session that
/// ended in that interval no longer wants a watcher (032-1188).
#[test]
fn a_cold_start_drops_the_ended_session_before_ready() {
    let held = Held::new();
    let root = &held.root;
    session_start(&held, root, Form::Interactive, held.squeal(root)).unwrap();
    let end = held.hook(
        root,
        Form::Interactive,
        "session-end",
        "SessionEnd",
        object! {},
    );
    assert!(end.status.success(), "{end:?}");
    held.release();
    let by = Instant::now() + Duration::from_secs(8);
    while held.lifecycle() != Some(Lifecycle::Ready) {
        assert!(Instant::now() < by);
        thread::sleep(Duration::from_millis(10));
    }
    let scratch = held.scratch();
    let owner = socket::ping(&scratch, by).unwrap();
    let stats = socket::call(&scratch, &owner, &Request::Stats, by)
        .unwrap()
        .unwrap();
    assert_eq!(stats["intents"].as_array().unwrap().len(), 0);
    assert_eq!(stats["roots"].as_array().unwrap().len(), 0);
}

#[path = "cold.rs"]
mod cold;

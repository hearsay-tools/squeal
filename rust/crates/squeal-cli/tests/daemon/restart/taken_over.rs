//! 032-996: a hook speaks to a worktree that rests, and `squeal start` gives
//! that worktree an engine before the hook is done. The daemon then refuses
//! the next step of the hook. A Stop ended without a word about the failure,
//! and a failure whose vote came too late was told a second time.
use super::*;
use std::{
    io::{self, Read},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
        mpsc::{Receiver, Sender, channel},
    },
};

const SOON: Duration = Duration::from_secs(20);
const HARNESSES: [&str; 2] = ["claude-code", "codex"];

fn frame(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
    let mut frame = vec![0; 4];
    stream.read_exact(&mut frame)?;
    let len = u32::from_be_bytes(frame[..].try_into().unwrap()) as usize;
    frame.resize(4 + len, 0);
    stream.read_exact(&mut frame[4..])?;
    Ok(frame)
}

/// Holds the first request that contains `step` until the test lets it go.
struct Gate {
    real: PathBuf,
    step: &'static str,
    used: AtomicBool,
    done: AtomicBool,
    arrived: Mutex<Sender<()>>,
    release: Mutex<Receiver<()>>,
}

impl Gate {
    fn pass(&self, mut client: UnixStream) -> io::Result<()> {
        let mut up = UnixStream::connect(&self.real)?;
        client.write_all(&frame(&mut up)?)?;
        let request = frame(&mut client)?;
        if String::from_utf8_lossy(&request).contains(self.step) && !self.used.swap(true, SeqCst) {
            self.arrived.lock().unwrap().send(()).unwrap();
            let _ = self.release.lock().unwrap().recv_timeout(SOON);
        }
        up.write_all(&request)?;
        client.write_all(&frame(&mut up)?)
    }
}

/// In place of the daemon's socket, so that every hook goes through it.
struct Relay {
    path: PathBuf,
    gate: Arc<Gate>,
    arrived: Receiver<()>,
    release: Sender<()>,
}

impl Relay {
    fn new(repo: &Repo, step: &'static str) -> Self {
        let layout = Scratch::open_live_in(&repo.root, Some(repo.runtime.clone())).unwrap();
        let path = layout.socket().unwrap();
        let (arrived_tx, arrived) = channel();
        let (release, release_rx) = channel();
        let gate = Arc::new(Gate {
            real: path.with_extension("real"),
            step,
            used: false.into(),
            done: false.into(),
            arrived: arrived_tx.into(),
            release: release_rx.into(),
        });
        let stage = path.with_extension("stage");
        let listener = UnixListener::bind(&stage).unwrap();
        fs::set_permissions(&stage, fs::Permissions::from_mode(0o600)).unwrap();
        fs::hard_link(&path, &gate.real).unwrap();
        fs::rename(&stage, &path).unwrap();
        let relay = gate.clone();
        thread::spawn(move || {
            for client in listener.incoming().flatten() {
                if relay.done.load(SeqCst) {
                    break;
                }
                let relay = relay.clone();
                thread::spawn(move || relay.pass(client));
            }
        });
        Self {
            path,
            gate,
            arrived,
            release,
        }
    }

    fn reached(&self) {
        self.arrived.recv_timeout(SOON).expect("the held step");
    }

    fn go(&self) {
        self.release.send(()).unwrap();
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.gate.done.store(true, SeqCst);
        let _ = UnixStream::connect(&self.path);
        let _ = fs::rename(&self.gate.real, &self.path);
    }
}

fn hook(repo: &Repo, harness: &str, name: &str, event: &str) -> Output {
    let extra = object! {
        "stop_hook_active" => false,
        "turn_id" => "t1",
        "model" => "m",
        "tool_name" => "Edit",
        "tool_calls" => vec![object! {"tool_name" => "Edit"}]
    };
    let mut child = repo
        .cli()
        .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
        .env("SQUEAL_HOOK_DEBUG", "1")
        .args(["hook", harness, name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let payload = claude_payload(event, extra);
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(payload.as_bytes()).unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{name}: {output:?}");
    output
}

fn failures(out: &Output) -> usize {
    usize::from(text(out).contains("intentional"))
}

fn start(repo: &Repo) {
    let out = repo.cli().arg("start").output().unwrap();
    assert!(out.status.success(), "{out:?}");
}

/// The worktree rests with a failure that the session was not told. Its daemon
/// serves another worktree, so that it stays.
fn resting(harness: &str) -> Fixture {
    let repo = repo(None, ORIGINAL);
    let two = repo.runtime.join("two");
    let path = two.to_str().unwrap();
    git(&repo, &["worktree", "add", "-q", "--detach", path]);
    repo.roots.borrow_mut().push(two.clone());
    hook(&repo, harness, "session-start", "SessionStart");
    start(&repo);
    hook(&repo, harness, "user-prompt-submit", "UserPromptSubmit");
    saved(&repo);
    fs::write(repo.root.join("x.test.mjs"), FAILING).unwrap();
    until("the failure", &repo, || {
        let failed = |r: &(String, String, String, i64)| r.2 == "fail";
        results(&repo, "x.test.mjs").iter().any(failed)
    });
    let out = repo.cli().arg("start").arg(&two).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let out = repo.cli().args(["stop", "--until-start"]).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(serving(&repo) && !registered(&repo));
    repo
}

/// The hooks that can still tell the failure after the Stop.
fn later(repo: &Repo, harness: &str) -> usize {
    let tool = match harness {
        "codex" => ("post-tool-use", "PostToolUse"),
        _ => ("post-tool-batch", "PostToolBatch"),
    };
    let calls = [("user-prompt-submit", "UserPromptSubmit"), tool, tool];
    let told = calls.map(|(name, event)| failures(&hook(repo, harness, name, event)));
    told.iter().sum()
}

/// Whichever step of the Stop meets the start.
#[test]
fn a_stop_goes_on_with_the_engine_that_took_over() {
    for harness in HARNESSES {
        for step in [r#"["preflight","#, r#"["admit","#] {
            let fixture = resting(harness);
            let repo: &Repo = &fixture;
            let relay = Relay::new(repo, step);
            let out = thread::scope(|s| {
                let stop = s.spawn(|| hook(repo, harness, "stop", "Stop"));
                relay.reached();
                // The Stop has less than two seconds in all.
                let started = s.spawn(|| start(repo));
                until("the new engine", repo, || registered(repo));
                relay.go();
                started.join().unwrap();
                stop.join().unwrap()
            });
            drop(relay);
            assert_eq!(failures(&out), 1, "{harness} {step}: {out:?}");
            assert_eq!(later(repo, harness), 0, "{harness} {step}: told twice");
        }
    }
}

/// The report was printed at the resting root, its vote is on the way.
#[test]
fn a_start_waits_for_the_vote_on_a_printed_failure() {
    for harness in HARNESSES {
        let fixture = resting(harness);
        let repo: &Repo = &fixture;
        let relay = Relay::new(repo, r#"["verdict","#);
        let out = thread::scope(|s| {
            let stop = s.spawn(|| hook(repo, harness, "stop", "Stop"));
            relay.reached();
            let started = s.spawn(|| start(repo));
            thread::sleep(Duration::from_millis(100));
            relay.go();
            started.join().unwrap();
            stop.join().unwrap()
        });
        drop(relay);
        assert_eq!(failures(&out), 1, "{harness}: {out:?}");
        assert_eq!(later(repo, harness), 0, "{harness}: told twice");
    }
}

/// The hook that printed is gone, so its vote never comes.
#[test]
fn a_start_does_not_wait_long_for_a_vote_that_never_comes() {
    let fixture = resting("claude-code");
    let repo: &Repo = &fixture;
    let relay = Relay::new(repo, r#"["verdict","#);
    thread::scope(|s| {
        s.spawn(|| hook(repo, "claude-code", "stop", "Stop"));
        relay.reached();
        let began = Instant::now();
        start(repo);
        assert!(registered(repo));
        assert!(began.elapsed() < Duration::from_secs(5), "{began:?}");
        relay.go();
    });
}

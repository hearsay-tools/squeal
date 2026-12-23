//! A tool call that starts around the late end, held at each step of it. The
//! tool still runs when the test fails: no wake, the next batch tells it.
use super::relay::frame;
use super::*;
use std::{
    io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
        mpsc::{Receiver, Sender, channel},
    },
};

mod keeper;

const SOON: Duration = Duration::from_secs(20);

#[derive(Clone, Copy)]
enum At {
    /// The late end, sent after its look at the mark, not yet at the daemon.
    Admission,
    /// The daemon's wake, not yet at the waiter.
    Wake,
    /// The same, and then the waiter's refusal of it, not yet at the daemon.
    Refusal,
    /// The same, but the refusal is committed and only its reply is held.
    RefusalReply,
}

struct Hold {
    at: At,
    real: PathBuf,
    done: AtomicBool,
    used: AtomicBool,
    refused: AtomicBool,
    arrived: Mutex<Sender<()>>,
    release: Mutex<Receiver<()>>,
}

impl Hold {
    fn once(&self, used: &AtomicBool, frame: &[u8], what: &str) {
        let hit = String::from_utf8_lossy(frame).contains(what);
        if hit && !used.swap(true, SeqCst) {
            self.arrived.lock().unwrap().send(()).unwrap();
            let _ = self.release.lock().unwrap().recv_timeout(SOON);
        }
    }

    fn pass(&self, mut client: UnixStream) -> io::Result<()> {
        let mut up = UnixStream::connect(&self.real)?;
        client.write_all(&frame(&mut up)?)?;
        let request = frame(&mut client)?;
        if matches!(self.at, At::Admission) {
            self.once(&self.used, &request, r#"["endTurn","#);
        }
        if matches!(self.at, At::Refusal) {
            self.once(&self.refused, &request, r#"["verdict","#);
        }
        up.write_all(&request)?;
        let reply = frame(&mut up)?;
        if matches!(self.at, At::RefusalReply) {
            self.once(&self.refused, &request, r#"["verdict","#);
        }
        if !matches!(self.at, At::Admission) {
            self.once(&self.used, &reply, r#"["wake","#);
        }
        client.write_all(&reply)
    }
}

/// In place of the daemon's socket, so every hook shares the daemon's marks.
struct Barrier {
    path: PathBuf,
    hold: Arc<Hold>,
    arrived: Receiver<()>,
    release: Sender<()>,
}

impl Barrier {
    fn new(layout: &Scratch, at: At) -> Self {
        let path = layout.socket().unwrap();
        let (arrived_tx, arrived) = channel();
        let (release, release_rx) = channel();
        let hold = Arc::new(Hold {
            at,
            real: path.with_extension("real"),
            done: false.into(),
            used: false.into(),
            refused: false.into(),
            arrived: arrived_tx.into(),
            release: release_rx.into(),
        });
        let stage = path.with_extension("stage");
        let listener = UnixListener::bind(&stage).unwrap();
        fs::set_permissions(&stage, fs::Permissions::from_mode(0o600)).unwrap();
        fs::hard_link(&path, &hold.real).unwrap();
        fs::rename(&stage, &path).unwrap();
        let relay = hold.clone();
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
            hold,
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

impl Drop for Barrier {
    fn drop(&mut self) {
        self.hold.done.store(true, SeqCst);
        let _ = UnixStream::connect(&self.path);
        fs::rename(&self.hold.real, &self.path).unwrap();
    }
}

fn tool(repo: &Repo) {
    let input = object! {"command" => "sleep 20"};
    let extra = object! {"tool_name" => "Bash", "tool_input" => input};
    let out = claude(repo, "pre-tool-use", "PreToolUse", extra);
    assert!(out.stdout.is_empty(), "{out:?}");
}

/// The same beside a frozen daemon, and killed once it left its mark. One
/// that gets through ends an idle turn in the store by itself.
fn lost_tool(s: &Idle) {
    let dir = s.layout.socket().unwrap().parent().unwrap().to_owned();
    let going = || {
        let mut files = fs::read_dir(&dir).unwrap().map(|e| e.unwrap());
        let mark = files.find(|e| e.path().extension().is_some_and(|x| x == "going"));
        mark.unwrap().metadata().unwrap().modified().unwrap()
    };
    let before = going();
    let extra = object! {"tool_name" => "Bash", "tool_input" => object! {"command" => "sleep 20"}};
    let hook = Waiter::hook(&s.repo, "pre-tool-use", "PreToolUse", LONG, extra);
    until("the tool's mark", &s.repo, || going() != before);
    drop(hook);
}

impl Idle {
    /// The test fails under the running tool, which then ends.
    fn tells_only_the_next_batch(&mut self) {
        self.fails();
        let by = Instant::now() + LATE;
        while Instant::now() < by && alive(&mut self.waiter) {
            thread::sleep(Duration::from_millis(50));
        }
        if !alive(&mut self.waiter) {
            quiet(finish(&mut self.waiter));
        }
        assert!(text(&batch(&self.repo)).contains(NEWS));
        self.told_no_more();
    }
}

#[test]
fn a_tool_call_before_the_admission_refuses_the_late_end() {
    let mut s = open();
    let barrier = Barrier::new(&s.layout, At::Admission);
    barrier.reached();
    tool(&s.repo);
    barrier.go();
    s.stays_open();
    s.tells_only_the_next_batch();
}

#[test]
fn a_tool_call_before_the_commit_refuses_the_late_end() {
    let mut s = open();
    let barrier = Barrier::new(&s.layout, At::Admission);
    barrier.reached();
    // The end waits in the frozen daemon's socket: sent, not committed.
    let frozen = Frozen::new(&s.repo);
    barrier.go();
    thread::sleep(Duration::from_millis(100));
    lost_tool(&s);
    drop(frozen);
    s.stays_open();
    s.tells_only_the_next_batch();
}

#[test]
fn a_tool_call_after_the_commit_is_not_woken() {
    // The Stop's own waiter, or the prompt's that still holds the lock.
    for event in ["Stop", "UserPromptSubmit"] {
        let (repo, layout, key) = session();
        let (listener, gate, _) = gated(&repo, &key);
        let waiter = Waiter::parked_for(&repo, event, LONG);
        let gate = Some(gate);
        let mut s = Idle {
            repo,
            layout,
            key,
            listener,
            gate,
            waiter,
        };
        if event != "Stop" {
            quiet(Waiter::start(&s.repo, "Stop", LONG).output());
        }
        s.ends_late();
        s.waiter.pause(&s.repo);
        let frozen = Frozen::new(&s.repo);
        lost_tool(&s);
        drop(frozen);
        assert!(s.ended());
        s.fails();
        s.waiter.signal("-CONT");
        s.tells_only_the_next_batch();
    }
}

#[test]
fn a_tool_call_while_the_wake_is_on_its_way_is_not_woken() {
    let mut s = open();
    s.ends_late();
    let barrier = Barrier::new(&s.layout, At::Wake);
    s.gate = None;
    barrier.reached();
    tool(&s.repo);
    barrier.go();
    s.tells_only_the_next_batch();
}

#[test]
fn a_held_late_end_or_wake_without_a_tool_call_wakes_once() {
    for at in [At::Admission, At::Wake] {
        let mut s = open();
        let barrier = Barrier::new(&s.layout, at);
        if matches!(at, At::Wake) {
            s.ends_late();
            s.gate = None;
        }
        barrier.reached();
        barrier.go();
        s.ends_late();
        s.wakes();
    }
}

/// Started now, but its first line runs only once `go` exists.
fn slow_waiter(repo: &Repo, go: &Path) -> Waiter {
    let mut child = repo
        .command("sh")
        .args(["-c", r#"until [ -e "$0" ]; do sleep 0.05; done; exec "$@""#])
        .args([go.as_os_str(), env!("CARGO_BIN_EXE_squeal").as_ref()])
        .args(["hook", "claude-code", "waiter"])
        .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
        .env("SQUEAL_WAITER_TIMEOUT_MS", LONG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let payload = claude_payload("Stop", object! {});
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(payload.as_bytes()).unwrap();
    Waiter(Some(child))
}

/// Started with the Stop, but so slowly that the tool call came first.
#[test]
fn a_waiter_that_starts_after_the_tool_call_records_no_end() {
    let (repo, layout, key) = session();
    let (listener, gate, _) = gated(&repo, &key);
    let go = repo.runtime.join("go");
    let waiter = slow_waiter(&repo, &go);
    tool(&repo);
    fs::write(go, "").unwrap();
    let gate = Some(gate);
    let mut s = Idle {
        repo,
        layout,
        key,
        listener,
        gate,
        waiter,
    };
    s.stays_open();
    s.tells_only_the_next_batch();
}

//! Independent, throwaway review probe. Inject as a child of lifecycle/native.rs.
//! No assertion in the matrix: preserve every drawn outcome on base and head.
use super::*;
use std::{
    io::{BufRead, BufReader},
    os::unix::fs::PermissionsExt,
    process::{Child, Command, Stdio},
};

// A real process serves the clone greeting and consumes the entire request.
// Closing time comes from the request's encoded epoch deadline, just as in the
// real protocol. `dead` uses SIGKILL, so EOF comes from process death, whereas
// alive modes retain the listener and continue serving identity pings.
const STAND_IN: &str = r#"
import json, os, signal, socket, struct, sys, time
path, version, clone, token, mode, early, countfile, copyfile = sys.argv[1:]
early = int(early)
os.umask(0o077)
listener = socket.socket(socket.AF_UNIX)
listener.bind(path)
os.chmod(path, 0o600)
listener.listen(16)
hello = json.dumps([1, version, clone, token, 'ready'], separators=(',', ':')).encode()
count = 0
copied = 0

def record(path, n):
    # Atomic replacement lets Rust read a complete integer while we write.
    with open(path + '.next', 'w') as f:
        f.write(str(n))
    os.replace(path + '.next', path)

def tick():
    global copied
    if mode == 'alive-copy-moving':
        copied += 1
        record(copyfile, copied)

def exact(stream, n):
    out = b''
    while len(out) < n:
        part = stream.recv(n - len(out))
        if not part:
            return None
        out += part
    return out

def greet(stream):
    stream.sendall(struct.pack('>I', len(hello)) + hello)

record(countfile, 0)
record(copyfile, 0)
print('ready', flush=True)
stream, _ = listener.accept()
greet(stream)
n = exact(stream, 4)
if n is None:
    raise RuntimeError('caller did not send a request')
request = exact(stream, struct.unpack('>I', n)[0])
if request is None:
    raise RuntimeError('incomplete request')
count += 1
record(countfile, count)
# Command packet = one tag byte, then [1,version,clone,token,expires,params].
envelope = json.loads(request[1:])
target = envelope[4] / 1000 - early / 1000
while True:
    left = target - time.time()
    if left <= 0:
        break
    tick()
    time.sleep(min(left, 0.001))
if mode == 'dead':
    os.kill(os.getpid(), signal.SIGKILL)
stream.close()
listener.settimeout(0.005)
while True:
    tick()
    try:
        more, _ = listener.accept()
    except socket.timeout:
        continue
    with more:
        greet(more)
        n = exact(more, 4)
        if n is not None:
            body = exact(more, struct.unpack('>I', n)[0])
            if body is not None:
                count += 1
                record(countfile, count)
"#;

#[derive(Debug)]
struct Outcome {
    mode: &'static str,
    drawn_early_ms: u64,
    elapsed_us: u128,
    observed_early_us: i128,
    left: bool,
    timeout: bool,
    class: &'static str,
    accepted_requests: usize,
    alive_at_answer: bool,
    alive_after_settle: bool,
    copied_before: usize,
    copied_after: usize,
    error: String,
}

fn integer(path: &std::path::Path) -> usize {
    fs::read_to_string(path).unwrap().parse().unwrap()
}

fn finish(child: &mut Child) {
    if child.try_wait().unwrap().is_none() {
        child.kill().unwrap();
    }
    let _ = child.wait().unwrap();
}

fn draw(mode: &'static str, early_ms: u64) -> Outcome {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    let git = Command::new("/bin/sh")
        .args(["-c", "umask 077; exec git init -q"])
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(git.success(), "probe setup: git init");
    let scratch = Scratch::initialize(&root).unwrap();
    let owner = Pong {
        version: squeal_daemon::VERSION.into(),
        clone_id: scratch.clone_id().into(),
        incarnation: "a".repeat(32),
        lifecycle: Lifecycle::Ready,
    };
    let path = scratch.socket().unwrap();
    let countfile = root.join("accepted");
    let copyfile = root.join("copy-progress");
    let mut child = Command::new("python3")
        .arg("-c")
        .arg(STAND_IN)
        .arg(&path)
        .arg(&owner.version)
        .arg(&owner.clone_id)
        .arg(&owner.incarnation)
        .arg(mode)
        .arg(early_ms.to_string())
        .arg(&countfile)
        .arg(&copyfile)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let mut ready = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    assert_eq!(ready.trim(), "ready", "probe stand-in setup");
    let copied_before = integer(&copyfile);
    let began = Instant::now();
    let end = began + Duration::from_millis(300);
    let result = ask(&scratch, &owner, &Request::Stats, end);
    let elapsed_us = began.elapsed().as_micros();
    let alive_at_answer = child.try_wait().unwrap().is_none();
    let error = match result {
        Err(error) => error,
        Ok(reply) => {
            finish(&mut child);
            panic!("stand-in returned a reply unexpectedly: {reply:?}")
        }
    };
    let left = error.is::<Left>();
    let timeout = timed_out(error.as_ref());
    let class = if left { "Left" } else if timeout { "TimedOut" } else { "Other" };
    // Reap a dying child without charging that delay to ask's return time.
    if mode == "dead" {
        let settle = Instant::now() + Duration::from_millis(100);
        while child.try_wait().unwrap().is_none() && Instant::now() < settle {
            thread::sleep(Duration::from_micros(100));
        }
    }
    let alive_after_settle = child.try_wait().unwrap().is_none();
    let outcome = Outcome {
        mode,
        drawn_early_ms: early_ms,
        elapsed_us,
        observed_early_us: 300_000 - elapsed_us as i128,
        left,
        timeout,
        class,
        accepted_requests: integer(&countfile),
        alive_at_answer,
        alive_after_settle,
        copied_before,
        copied_after: integer(&copyfile),
        error: error.to_string(),
    };
    finish(&mut child);
    outcome
}

fn record(o: &Outcome) {
    let row = squeal_json::object! {
        "mode" => o.mode,
        "drawnEarlyMs" => o.drawn_early_ms as i64,
        "elapsedUs" => o.elapsed_us as i64,
        "observedEarlyUs" => o.observed_early_us as i64,
        "class" => o.class,
        "acceptedRequests" => o.accepted_requests as i64,
        "aliveAtAnswer" => o.alive_at_answer,
        "aliveAfterSettle" => o.alive_after_settle,
        "copiedBefore" => o.copied_before as i64,
        "copiedAfter" => o.copied_after as i64,
        "error" => o.error.clone()
    };
    println!("REVIEW1072 {}", squeal_json::to_string(&row));
}

#[test]
fn review1072_sixty_three_drawn_closes() {
    let early = [0, 1, 2, 3, 4, 5, 6, 8, 10, 15, 20, 30, 40, 50, 60, 80, 100, 125, 150, 175, 200];
    for mode in ["alive-copy-moving", "alive-copy-still", "dead"] {
        for ms in early {
            record(&draw(mode, ms));
        }
    }
}

#[test]
fn review1072_late_dead_is_left() {
    let o = draw("dead", 2);
    record(&o);
    assert!(!o.alive_after_settle, "stand-in did not exit: {o:?}");
    assert_eq!(o.accepted_requests, 1, "{o:?}");
    // A heavily delayed caller would test an expired wait, not late EOF.
    assert!(o.observed_early_us > 0, "probe missed its timing window: {o:?}");
    assert!(o.left, "real process death near the deadline lost its identity: {o:?}");
}

#[test]
fn review1072_live_close_times_out() {
    let o = draw("alive-copy-moving", 2);
    record(&o);
    assert!(o.alive_at_answer && o.alive_after_settle, "stand-in died: {o:?}");
    assert_eq!(o.accepted_requests, 1, "{o:?}");
    assert!(o.copied_after > o.copied_before, "copy stand-in did not move: {o:?}");
    assert!(o.observed_early_us > 0, "probe missed its timing window: {o:?}");
    assert!(o.timeout, "live deadline close did not become timeout: {o:?}");
}

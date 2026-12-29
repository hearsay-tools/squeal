//! 032-769: the daemon of the stable Squeal still serves this worktree when the
//! first session of this one starts: an open stable session brought it back
//! after the update. It leaves only for a newer plain version, and never two
//! daemons record results.
use super::*;
use rusqlite::params;
use squeal_json::{Value, object, parse, to_string};
use std::{
    io::{BufRead, BufReader},
    os::unix::net::{UnixListener, UnixStream},
    sync::mpsc::{Receiver, Sender, channel},
    thread::{self, JoinHandle},
    time::{SystemTime, UNIX_EPOCH},
};

/// Older than this Squeal, also in a checkout that carries the stable version.
const STABLE: &str = "0.1.811";

/// What a stand-in for the stable's daemon does with a step-down.
#[derive(Clone, Copy, PartialEq)]
enum Does {
    /// Leaves so long after it was asked.
    Leaves(Duration),
    /// Stopped, or too busy to answer.
    Hangs,
    /// Is not older than this Squeal.
    Stays,
}
const LATER: &str = "0.3.0";

struct Stable {
    over: Sender<()>,
    daemon: Option<JoinHandle<Vec<String>>>,
}
impl Stable {
    fn new(r: &Repo, does: Does) -> Self {
        r.run(&["stop", "--until-start"], 0);
        fs::remove_file(r.mark()).unwrap();
        let version = if does == Does::Stays { LATER } else { STABLE };
        let path = r
            .root
            .parent()
            .unwrap()
            .join(format!("squeal-{}.sock", r.id));
        let db = r.db();
        db.execute("INSERT OR IGNORE INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES (?,?,?,1,1)", params![r.id, r.root.to_str(), r.dir.parent().unwrap().to_str()]).unwrap();
        let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let at = at.as_millis() as i64;
        db.execute("UPDATE worktrees SET daemon_socket=?,daemon_started_at=?,daemon_version=?,daemon_heartbeat_at=?,daemon_heartbeat_interval_ms=5000", params![path.to_str(), at, version, at]).unwrap();
        let lock = Connection::open(r.dir.join(format!("locks/{}.sqlite", r.id))).unwrap();
        lock.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")
            .unwrap();
        let listener = UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let ping = object! {"type"=>"ping","ok"=>true,"root"=>r.root.to_str().unwrap(),"worktreeId"=>&r.id,"pid"=>111,"phase"=>"ready","startedAt"=>at,"squealVersion"=>version};
        let (over, ended) = channel();
        let daemon = thread::spawn(move || serve(listener, &path, &db, lock, &ping, does, &ended));
        Self {
            over,
            daemon: Some(daemon),
        }
    }
    /// The requests that it got.
    fn asked(mut self) -> Vec<String> {
        let _ = self.over.send(());
        self.daemon.take().unwrap().join().unwrap()
    }
}

fn serve(
    listener: UnixListener,
    path: &std::path::Path,
    db: &Connection,
    lock: Connection,
    ping: &Value,
    does: Does,
    over: &Receiver<()>,
) -> Vec<String> {
    let mut asked = vec![];
    let mut hung = vec![];
    while over.try_recv().is_err() {
        let Ok((stream, _)) = listener.accept() else {
            thread::sleep(Duration::from_millis(1));
            continue;
        };
        stream.set_nonblocking(false).unwrap();
        if does == Does::Hangs {
            hung.push(stream);
            continue;
        }
        let (kind, leaves) = answer(stream, ping);
        asked.push(kind);
        if let Does::Leaves(after) = does
            && leaves
        {
            // As the stable's: no record and no socket while it ends its work.
            db.execute(
                "UPDATE worktrees SET daemon_socket=NULL,daemon_heartbeat_interval_ms=NULL",
                [],
            )
            .unwrap();
            // Its `stop` comes on a connection of its own.
            while let Ok((stream, _)) = listener.accept() {
                stream.set_nonblocking(false).unwrap();
                asked.push(answer(stream, ping).0);
            }
            drop(listener);
            fs::remove_file(path).unwrap();
            thread::sleep(after);
            drop(lock);
            return asked;
        }
    }
    let _ = fs::remove_file(path);
    asked
}

/// The stable's rule, `isNewerVersion`: only a plain and greater version.
fn answer(mut stream: UnixStream, ping: &Value) -> (String, bool) {
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).unwrap();
    let request = parse(&line).unwrap();
    let kind = request["type"].as_str().unwrap().to_owned();
    let plain = |v: &str| -> Option<Vec<u32>> { v.split('.').map(|p| p.parse().ok()).collect() };
    let own = plain(ping["squealVersion"].as_str().unwrap()).unwrap();
    let newer = request["version"]
        .as_str()
        .and_then(plain)
        .is_some_and(|p| p.len() == 3 && p > own);
    let reply = match &*kind {
        "ping" => ping.clone(),
        "step-down" => object! {"type"=>"step-down","ok"=>true,"steppingDown"=>newer},
        _ => object! {"type"=>&*kind,"ok"=>true},
    };
    let _ = writeln!(stream, "{}", to_string(&reply));
    (kind, newer)
}

/// What a hook of `event` says, and how long it took.
fn told(r: &Repo, event: &str, name: &str) -> (String, Duration) {
    let input = object! {
        "hook_event_name" => event, "source" => "startup", "session_id" => "s",
        "tool_calls" => squeal_json::array![], "cwd" => r.root.to_str().unwrap()
    };
    let path = r.temp.path().join("input");
    fs::write(&path, to_string(&input)).unwrap();
    let began = Instant::now();
    let out = r
        .cli()
        .args(["hook", "claude-code", name])
        .stdin(fs::File::open(path).unwrap())
        .output()
        .unwrap();
    let took = began.elapsed();
    assert!(
        out.status.success() && took < Duration::from_secs(2),
        "{took:?} {out:?}"
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let said = parse(&text).map_or(String::new(), |v| {
        let said = v["hookSpecificOutput"]["additionalContext"].as_str();
        said.unwrap_or_default().to_owned()
    });
    (said, took)
}
pub(super) fn session_start(r: &Repo) -> String {
    told(r, "SessionStart", "session-start").0
}

/// Whether this worktree is registered with the clone's own daemon.
fn serves(r: &Repo) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    let layout = r.layout().unwrap();
    let Ok(owner) = socket::ping(&layout, end) else {
        return false;
    };
    let stats = socket::call(&layout, &owner, &Request::Stats, end);
    let stats = stats.unwrap().unwrap();
    let rows = stats["roots"].as_array().unwrap();
    rows.iter()
        .any(|row| row["worktree"].as_str() == Some(&r.id))
}

#[test]
fn a_session_start_takes_the_worktree_over() {
    for after in [0, 400] {
        let r = Repo::new();
        let stable = Stable::new(&r, Does::Leaves(Duration::from_millis(after)));
        let said = session_start(&r);
        assert!(said.starts_with("SQUEAL · registered"), "{after}: {said}");
        assert!(serves(&r), "{after}");
        let asked = stable.asked();
        assert!(
            asked.starts_with(&["ping".into(), "step-down".into()]),
            "{asked:?}"
        );
    }
}

#[test]
fn one_that_needs_longer_is_told_and_the_next_tool_call_goes_on() {
    let r = Repo::new();
    let stable = Stable::new(&r, Does::Leaves(Duration::from_secs(3)));
    assert_eq!(
        session_start(&r),
        format!(
            "SQUEAL · not running: the daemon of Squeal {STABLE} is still ending its work here; your next tool call after that starts this one"
        )
    );
    assert!(!serves(&r));
    stable.asked();
    told(&r, "PostToolBatch", "post-tool-batch");
    assert!(serves(&r));
}

#[test]
fn one_that_does_not_answer_is_told_once_and_holds_no_tool_call_up() {
    let r = Repo::new();
    let stable = Stable::new(&r, Does::Hangs);
    assert_eq!(
        session_start(&r),
        format!(
            "SQUEAL · not running: the daemon of Squeal {STABLE} runs here and does not answer; `squeal start` tries again and shows the error"
        )
    );
    let (said, took) = told(&r, "PostToolBatch", "post-tool-batch");
    assert_eq!(said, "");
    assert!(took < Duration::from_millis(700), "{took:?}");
    assert!(!serves(&r), "two daemons for one worktree");
    stable.asked();
}

#[test]
fn a_start_takes_the_worktree_over() {
    let r = Repo::new();
    let stable = Stable::new(&r, Does::Leaves(Duration::from_millis(400)));
    let out = r.run(&["start"], 0);
    let text = String::from_utf8(out.stdout).unwrap();
    let head = format!(
        "Squeal daemon started for {}, after the {STABLE} daemon handed over in ",
        r.root.display()
    );
    assert!(text.starts_with(&head), "{text}");
    assert!(serves(&r));
    stable.asked();
}

#[test]
fn one_that_is_not_older_stays_and_is_named_at_once() {
    let r = Repo::new();
    let stable = Stable::new(&r, Does::Stays);
    let (said, took) = told(&r, "SessionStart", "session-start");
    assert_eq!(
        said,
        format!(
            "SQUEAL · not running: the daemon of Squeal {LATER} runs here and is not older; run `squeal stop`, then `squeal start`"
        )
    );
    assert!(took < Duration::from_millis(1200), "{took:?}");
    assert!(!serves(&r), "two daemons for one worktree");
    assert_eq!(stable.asked(), ["ping"]);
}

/// A hook leaves nothing behind that the next one must clear.
#[test]
fn a_hook_that_dies_while_it_waits_costs_only_itself() {
    let r = Repo::new();
    let stable = Stable::new(&r, Does::Leaves(Duration::from_secs(1)));
    let input = object! {
        "hook_event_name" => "SessionStart", "source" => "startup",
        "session_id" => "dead",
        "cwd" => r.root.to_str().unwrap()
    };
    let path = r.temp.path().join("dead");
    fs::write(&path, to_string(&input)).unwrap();
    let mut hook = r
        .cli()
        .args(["hook", "claude-code", "session-start"])
        .stdin(fs::File::open(path).unwrap())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let leaving = || {
        let query = "SELECT daemon_socket IS NULL FROM worktrees";
        r.db()
            .query_row(query, [], |row| row.get::<_, bool>(0))
            .unwrap()
    };
    let end = Instant::now() + Duration::from_secs(5);
    while !leaving() {
        assert!(Instant::now() < end, "never asked to leave");
        thread::sleep(Duration::from_millis(1));
    }
    hook.kill().unwrap();
    assert!(!hook.wait().unwrap().success(), "it ended before the kill");
    stable.asked();
    let said = session_start(&r);
    assert!(said.starts_with("SQUEAL · registered"), "{said}");
    assert!(serves(&r));
}

//! 011-304: real SQLite, independent socket files, no timing interleavings.
//! The lookup, decision and confirmation pings are barriers. A stop is
//! recorded at the listener that actually received its bytes.
use super::*;
use squeal_json::{Value, object, to_string};
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    process::Stdio,
    time::{SystemTime, UNIX_EPOCH},
};

struct Schedule<'a> {
    repo: &'a Repo,
    db: Connection,
    path: PathBuf,
    old_at: i64,
    next_at: i64,
    old_version: &'a str,
    now: i64,
}
const VERSION: &str = env!("SQUEAL_VERSION");
impl Schedule<'_> {
    fn register(&self, old: bool) {
        let (token, at, version) = if old {
            ("old", self.old_at, self.old_version)
        } else {
            ("new", self.next_at, VERSION)
        };
        let tx = self.db.unchecked_transaction().unwrap();
        tx.execute("UPDATE worktrees SET daemon_socket=?,daemon_started_at=?, daemon_version=?,daemon_heartbeat_at=?,daemon_heartbeat_interval_ms=5000",(self.path.to_str(),at,version,self.now)).unwrap();
        let token = object! {"startedAt"=>at,"squealVersion"=>version,"token"=>token};
        tx.execute(
            "INSERT OR REPLACE INTO meta VALUES (?,?)",
            (format!("daemon-token:{}", self.repo.id), to_string(&token)),
        )
        .unwrap();
        tx.execute(
            "DELETE FROM meta WHERE key LIKE 'daemon-exit:%' OR key LIKE 'daemon-handoff:%'",
            [],
        )
        .unwrap();
        tx.commit().unwrap();
    }
    fn answer(&self, old: bool, phase: &str) -> Value {
        object! {"type"=>"ping","ok"=>true,"root"=>self.repo.root.to_str().unwrap(),"worktreeId"=>&self.repo.id,"pid"=>if old{111}else{222},"phase"=>phase,"startedAt"=>if old{self.old_at}else{self.next_at},"squealVersion"=>if old{self.old_version}else{VERSION}}
    }
    fn setup(&self, retained: bool) {
        let schema = include_str!("../../../../../test/contracts/store/schema.sql")
            .split("\n-- database: ")
            .nth(1)
            .unwrap()
            .split_once('\n')
            .unwrap()
            .1;
        self.db.execute_batch("PRAGMA journal_mode=WAL").unwrap();
        self.db.execute_batch(schema).unwrap();
        self.db.execute("INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES (?,?,?,1,?)",(&self.repo.id,self.repo.root.to_str(),self.repo.dir.parent().unwrap().to_str(),self.old_at)).unwrap();
        if retained {
            self.register(true);
        }
        let from = format!("{}@{}#old", self.old_version, self.old_at);
        let claim = object! {"from"=>&from,"to"=>VERSION,"at"=>self.now,"boundAt"=>self.now+130000,"attempt"=>"hook"};
        for (key, value) in [("daemon-exit", from), ("daemon-handoff", to_string(&claim))] {
            self.db
                .execute(
                    "INSERT INTO meta VALUES (?,?)",
                    (format!("{key}:{}", self.repo.id), value),
                )
                .unwrap();
        }
        // Catch even a transient replacement claim, not just a residual one.
        self.db.execute_batch("CREATE TRIGGER no_second_waiter BEFORE INSERT ON meta WHEN NEW.key LIKE 'daemon-handoff:%' BEGIN SELECT RAISE(ABORT,'second waiter'); END;").unwrap();
    }
}
fn listen(p: &std::path::Path) -> UnixListener {
    let l = UnixListener::bind(p).unwrap();
    l.set_nonblocking(true).unwrap();
    l
}
fn request(stream: &UnixStream) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    squeal_json::parse(&line).unwrap()["type"]
        .as_str()
        .unwrap()
        .into()
}
#[test]
fn all_twelve_public_start_handoffs() {
    let cases = squeal_json::parse(include_str!(
        "../../../../../test/contracts/start-handoff/cases.json"
    ))
    .unwrap();
    let cases = cases.as_array().unwrap();
    assert_eq!(cases.len(), 12);
    for case in cases {
        replay(case);
    }
}
fn replay(case: &Value) {
    let repo = Repo::new();
    fs::create_dir_all(repo.dir.join("locks")).unwrap();
    let path = repo
        .root
        .parent()
        .unwrap()
        .join(format!("squeal-{}.sock", repo.id));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let old_at = now - 60000;
    let schedule = Schedule {
        repo: &repo,
        db: repo.db(),
        path: path.clone(),
        now,
        old_at,
        next_at: if case["identity"] == "distinct" {
            now - 1000
        } else {
            old_at
        },
        old_version: if case["identity"] == "same-time-version" {
            VERSION
        } else {
            "0.1.0"
        },
    };
    schedule.setup(!case["record"].is_null());
    let lock = Connection::open(repo.dir.join(format!("locks/{}.sqlite", repo.id))).unwrap();
    lock.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")
        .unwrap();
    let prior = case["listener"] != "successor";
    let next = if prior {
        path.with_extension("new")
    } else {
        path.clone()
    };
    let successor = listen(&next);
    let predecessor = prior.then(|| listen(&path));
    let mut child = repo
        .cli()
        .arg("start")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stops = vec![];
    let mut pings = 0;
    let mut registered = false;
    let mut waiting = 0;
    let end = Instant::now() + Duration::from_secs(8);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "{}: timeout after {pings} pings, stops {stops:?}",
                case["name"].as_str().unwrap()
            );
        }
        for (old, listener) in [(true, predecessor.as_ref()), (false, Some(&successor))] {
            let Some(listener) = listener else { continue };
            let Ok((mut stream, _)) = listener.accept() else {
                continue;
            };
            stream.set_nonblocking(false).unwrap();
            let kind = request(&stream);
            let mut answer = object! {"type"=>&kind,"ok"=>true};
            if kind == "stop" {
                stops.push(if old { "predecessor" } else { "successor" });
            }
            if kind == "ping" {
                pings += 1;
                if waiting > 0 && !old {
                    waiting -= 1;
                    if waiting == 0 {
                        schedule.register(false);
                        registered = true;
                    }
                }
                let phase = if old && case["listener"] != "predecessor-ready" {
                    "stopping"
                } else if old || registered {
                    "ready"
                } else {
                    "starting"
                };
                answer = schedule.answer(old, phase);
            }
            let replace = match case["register"].as_str().unwrap() {
                "on-stop" => kind == "stop" && old,
                "during-stopping-ping" => kind == "ping" && pings == 2,
                "after-liveness" | "during-wait" => kind == "ping" && pings == 3,
                _ => unreachable!(),
            };
            if replace {
                if prior {
                    fs::rename(&next, &path).unwrap();
                }
                if case["register"] == "during-wait" {
                    waiting = 2;
                } else {
                    schedule.register(false);
                    registered = true;
                }
            }
            writeln!(stream, "{}", to_string(&answer)).unwrap();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let out = child.wait_with_output().unwrap();
    let expected = &case["expected"];
    assert_eq!(
        out.status.code().unwrap() as i64,
        expected["exit"].as_i64().unwrap(),
        "{case:?} {out:?}"
    );
    assert!(out.stderr.is_empty(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    let prefix = format!(
        "Squeal daemon started for {}, after the {} daemon handed over in ",
        repo.root.display(),
        schedule.old_version
    );
    let elapsed = text
        .strip_prefix(&prefix)
        .and_then(|s| s.split_once(" s\n\nRevision:"))
        .unwrap_or_else(|| panic!("{case:?}: {text}"));
    assert!(elapsed.0.parse::<f64>().unwrap() >= 0.0 && !text.contains("handing over"));
    assert_eq!(Value::from(stops), expected["stops"]);
    assert!(registered && waiting == 0);
    let db = &schedule.db;
    let (version,at,token):(String,i64,String)=db.query_row("SELECT daemon_version,daemon_started_at,(SELECT value FROM meta WHERE key LIKE 'daemon-token:%') FROM worktrees",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
    assert_eq!((version.as_str(), at), (VERSION, schedule.next_at));
    assert_eq!(squeal_json::parse(&token).unwrap()["token"], "new");
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM meta WHERE key LIKE 'daemon-handoff:%'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert!(expected["claim"].is_null());
    assert_eq!(
        i64::from(repo.dir.join("daemon-launch.lock").exists()),
        expected["newWaiters"].as_i64().unwrap()
    );
    if expected["newWaiters"] == 0 {
        // A healthy stable handoff needs no native files or recovery notice.
        for name in [
            "daemon-lifetime.lock",
            "code.sqlite",
            "lint.sqlite",
            "locks/store-recovery.sqlite",
        ] {
            assert!(!repo.dir.join(name).exists(), "unexpected {name}");
        }
        assert!(
            !text.contains("recover") && !text.contains("baseline was lost"),
            "{text}"
        );
    }
    // Prove the real listening endpoint survived. The predecessor did not.
    let mut client = UnixStream::connect(&path).unwrap();
    let (mut stream, _) = successor.accept().unwrap();
    stream.set_nonblocking(false).unwrap();
    writeln!(client, "{{\"type\":\"ping\"}}").unwrap();
    assert_eq!(request(&stream), "ping");
    writeln!(stream, "{}", to_string(&schedule.answer(false, "ready"))).unwrap();
    let mut line = String::new();
    BufReader::new(&client).read_line(&mut line).unwrap();
    let v = squeal_json::parse(&line).unwrap();
    assert!(v["pid"] == 222 && v["phase"] == "ready" && expected["serving"] == "successor");
}

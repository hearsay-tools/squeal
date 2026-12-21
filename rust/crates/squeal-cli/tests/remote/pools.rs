mod help;
mod live;
mod native;
use squeal_json::{Value, object, parse, to_string};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::Shutdown,
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    process::Command,
    thread,
    time::Duration,
};

struct User {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: String,
}
impl User {
    fn new() -> Self {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let home = dir.path().canonicalize().unwrap();
        let root = home.join("work").display().to_string();
        fs::create_dir_all(home.join("work/src")).unwrap();
        fs::create_dir(home.join("squeal")).unwrap();
        fs::write(home.join("squeal/pools.json"),r#"{
            "pools":{"local":{"provider":"local","maxLeases":2},
            "cloud":{"provider":"command","keep":1,"keepHours":2,"providerConfig":{
              "acquire":["unused"],"sleep":["/bin/sh","-c","echo sleep:$SQUEAL_MACHINE_ID >> $HOME/log"],
              "release":["/bin/sh","-c","echo release:$SQUEAL_RELEASE_REASON >> $HOME/log"]}}},
            "repositories":{"/repo":{"stack":["local","cloud"]}}}"#).unwrap();
        Self {
            _dir: dir,
            home,
            root,
        }
    }
    fn registry(&self) -> PathBuf {
        self.home.join("squeal/remote-machines.json")
    }
    fn write(&self, rows: Vec<Value>) {
        fs::write(
            self.registry(),
            to_string(&object!("v"=>1, "machines"=>rows)),
        )
        .unwrap();
    }
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_squeal"));
        command
            .env_clear()
            .current_dir(self.home.join("work/src"))
            .env("PATH", "/bin:/usr/bin")
            .env("SQUEAL_TEST_NOW_MS", "7200000")
            .envs(
                [
                    "HOME",
                    "XDG_CONFIG_HOME",
                    "XDG_STATE_HOME",
                    "XDG_RUNTIME_DIR",
                    "TMPDIR",
                ]
                .map(|key| (key, &self.home)),
            );
        command
    }
    fn run(&self, args: &[&str], code: i32) -> (String, String) {
        let output = self.command().args(args).output().unwrap();
        let err = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(code), "{err}");
        (String::from_utf8(output.stdout).unwrap(), err)
    }
}
fn row(root: &str, provider: &str, id: &str, pool: &str, held: bool) -> Value {
    let lease = held.then(
        || object!("worktreeId"=>id,"worktreeRoot"=>root,"scope"=>"other","leaseSeenAt"=>7188000),
    );
    object!("scope"=>squeal_remote::presence::machine_scope(),"provider"=>provider,"id"=>id,"worktreeId"=>id,"worktreeRoot"=>root,"repositoryKey"=>"/repo",
    "pool"=>pool,"slotIndex"=>0,"template"=>"vm","destination"=>"host","sshArgs"=>Vec::<Value>::new(),"places"=>object!(),
    "capabilities"=>object!("sleepOnIdle"=>provider=="command"),"status"=>if held {"awake"}else{"detached"},
    "createdAt"=>0,"lastUsedAt"=>3600000,"lease"=>lease)
}

#[test]
fn pools_split_slots_machines_and_orphans_and_count_only_private_removals() {
    let user = User::new();
    let gone = format!("{}/gone", user.home.display());
    user.write(vec![
        row(&user.root, "slot", "slot:local:0", "local", true),
        row(&user.root, "command", "cmd:up", "cloud", true),
        row(&gone, "command", "cmd:idle", "cloud", false),
        row(&gone, "ssh", "old", "gone", false),
    ]);
    let (out, err) = user.run(&["remote", "list"], 0);
    assert_eq!(
        err,
        "squeal remote is deprecated: use squeal pools, which gives the same answer.\n"
    );
    for needle in [
        "pool local (local): leased 1 / 2",
        "  slot 0 ",
        "(other), heartbeat 12 s ago",
        "pool cloud (command): leased 1 / no maxLeases",
        "template vm  leased by",
        "no daemon for 1 h 0 min  template vm  unleased, kept 1 of keep 1, 1 h 0 min left of keepHours 2",
        "pool gone: orphaned",
        "1 machine of removed worktrees; `squeal pools prune` releases it.",
    ] {
        assert!(out.contains(needle), "{needle}: {out}");
    }
    let (json, err) = user.run(&["remote", "list", "--json"], 0);
    assert!(err.is_empty());
    let v = parse(&json).unwrap();
    assert_eq!(v["machines"].as_array().unwrap().len(), 3);
    assert_eq!(v["machines"][1]["keepHoursLeftMs"], Value::Int(3600000));
    assert_eq!(v["machines"][2]["orphaned"], Value::Bool(true));
    assert_eq!(v["slots"][0]["heartbeatAgeMs"], Value::Int(12000));
    assert_eq!(
        v["pools"]["cloud"],
        object!("provider"=>"command","maxLeases"=>Value::Null,"leased"=>1,"keep"=>1,"kept"=>1,"orphaned"=>false)
    );
    assert_eq!(json, user.run(&["pools", "list", "--json"], 0).0);
}

#[test]
fn no_daemon_sleeps_the_longest_match_but_not_its_slot_or_static_host() {
    let u = User::new();
    u.write(vec![
        row(
            &u.home.display().to_string(),
            "command",
            "cmd:parent",
            "cloud",
            true,
        ),
        row(&u.root, "slot", "slot:local:0", "local", true),
        row(&u.root, "command", "cmd:x", "cloud", true),
        row(&u.root, "ssh", "static", "gone", true),
    ]);
    assert_eq!(
        u.run(&["pools", "sleep"], 0).0,
        "cmd:x: asked to sleep\nstatic: always on; nothing to sleep\n"
    );
    assert_eq!(fs::read_to_string(u.home.join("log")).unwrap(), "sleep:x\n");
    let rows = parse(&fs::read_to_string(u.registry()).unwrap()).unwrap();
    assert_eq!(rows["machines"][2]["status"], "sleeping");
    assert_eq!(rows["machines"][3]["status"], "awake");
}

#[test]
fn daemon_owns_sleep_until_settled_and_only_none_falls_back() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::net::UnixListener,
    };
    let u = User::new();
    u.write(vec![row(&u.root, "command", "cmd:x", "cloud", true)]);
    let id = squeal_store::layout::worktree_id_for(std::path::Path::new(&u.root)).unwrap();
    let socket = UnixListener::bind(u.home.join(format!("squeal-{id}.sock"))).unwrap();
    let peer = std::thread::spawn(move || {
        for kind in ["busy", "slept", "none"] {
            for settled in [false, true] {
                let (mut stream, _) = socket.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let request = if settled {
                    object!("type"=>"remote-sleep-status","requestId"=>"s1")
                } else {
                    object!("type"=>"remote-sleep")
                };
                assert_eq!(parse(&line).unwrap(), request);
                let reply = object!("ok"=>true,"type"=>"remote-sleep","requestId"=>"s1","settled"=>settled,"outcome"=>settled.then(||object!("kind"=>kind,"provider"=>"command","reason"=>"run in progress")));
                writeln!(stream, "{}", to_string(&reply)).unwrap();
            }
        }
    });
    let args = ["pools", "sleep", &u.root];
    assert_eq!(u.run(&args, 1).1, "cmd:x: not slept: run in progress\n");
    assert_eq!(u.run(&args, 0).0, "cmd:x: asked to sleep\n");
    assert!(!u.home.join("log").exists());
    assert_eq!(u.run(&args, 0).0, "cmd:x: asked to sleep\n");
    assert_eq!(fs::read_to_string(u.home.join("log")).unwrap(), "sleep:x\n");
    peer.join().unwrap();
}

const SLEPT: &str = r#"{"ok":true,"type":"remote-sleep","settled":true,"outcome":{"kind":"slept","provider":"command"}}"#;

fn daemon_reply(code: i32, reply: impl FnOnce(UnixStream) + Send + 'static) -> String {
    let u = User::new();
    u.write(vec![row(&u.root, "command", "cmd:x", "cloud", true)]);
    let id = squeal_store::layout::worktree_id_for(std::path::Path::new(&u.root)).unwrap();
    let socket = UnixListener::bind(u.home.join(format!("squeal-{id}.sock"))).unwrap();
    let peer = thread::spawn(move || {
        let (stream, _) = socket.accept().unwrap();
        drop(socket);
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        assert_eq!(parse(&line).unwrap(), object!("type"=>"remote-sleep"));
        reply(stream);
    });
    let (out, err) = u.run(&["pools", "sleep"], code);
    peer.join().unwrap();
    assert!(!u.home.join("log").exists(), "provider replayed sleep");
    if code == 0 {
        assert_eq!(out, "cmd:x: asked to sleep\n");
        assert!(err.is_empty(), "{err}");
    } else {
        assert!(out.is_empty(), "{out}");
    }
    err
}

#[test]
fn daemon_sleep_drains_immediate_close() {
    daemon_reply(0, |mut s| writeln!(s, "{SLEPT}").unwrap());
}

#[test]
fn daemon_sleep_drains_half_close() {
    daemon_reply(0, |mut s| {
        writeln!(s, "{SLEPT}").unwrap();
        s.shutdown(Shutdown::Write).unwrap();
        assert_eq!(s.read(&mut [0]).unwrap(), 0);
    });
}

#[test]
fn daemon_sleep_assembles_fragments_before_newline() {
    daemon_reply(0, |mut s| {
        // Force multiple reads even when the kernel coalesces the writes.
        s.write_all(&[b' '; 4096]).unwrap();
        for chunk in SLEPT.as_bytes().chunks(7) {
            s.write_all(chunk).unwrap();
        }
        s.write_all(b"\n").unwrap();
    });
}

#[test]
fn daemon_sleep_ambiguous_owner_does_not_replay() {
    for outcome in [
        br#"{"kind":"slept"}"#.as_slice(),
        b"{\"kind\":\"slept\",\"provider\":\"comm\xffnd\"}",
    ] {
        let err = daemon_reply(1, move |mut s| {
            s.write_all(br#"{"ok":true,"type":"remote-sleep","settled":true,"outcome":"#)
                .unwrap();
            s.write_all(outcome).unwrap();
            s.write_all(b"}\n").unwrap();
        });
        assert!(err.contains("malformed answer"), "{err}");
    }
}

#[test]
fn daemon_sleep_waits_for_delayed_reply() {
    daemon_reply(0, |mut s| {
        thread::sleep(Duration::from_millis(100));
        writeln!(s, "{SLEPT}").unwrap();
    });
}

#[test]
fn daemon_sleep_timeout_does_not_restart_on_progress_or_replay() {
    let err = daemon_reply(1, |mut s| {
        // Each gap fits separately. A fresh timeout per read would accept the late newline.
        thread::sleep(Duration::from_millis(1200));
        s.write_all(SLEPT.as_bytes()).unwrap();
        thread::sleep(Duration::from_millis(1200));
        let _ = s.write_all(b"\n"); // The client should have closed by now.
    });
    assert!(
        err.contains("no answer from") && err.contains("in 2000 ms"),
        "{err}"
    );
    assert!(
        err.contains("remote-sleep poll_read") && err.contains("0 ms remaining"),
        "{err}"
    );
}

#[test]
fn daemon_sleep_premature_eof_does_not_replay_even_with_valid_json() {
    let err = daemon_reply(1, |mut s| s.write_all(SLEPT.as_bytes()).unwrap());
    assert!(err.contains("closed without an answer"), "{err}");
    assert!(
        err.contains("remote-sleep read") && err.contains("ms remaining"),
        "{err}"
    );
}

#[test]
fn prune_reports_dry_run_and_releases_only_excess_kept_machines() {
    let u = User::new();
    let gone = format!("{}/gone", u.home.display());
    u.write(vec![
        row(&gone, "command", "cmd:first", "cloud", false),
        row(&u.root, "command", "cmd:other", "cloud", false),
        row(&gone, "slot", "slot:local:0", "local", false),
        row(&gone, "ssh", "old", "gone", false),
    ]);
    let dry = u.run(&["pools", "prune", "--dry-run"], 0).0;
    assert!(
        dry.contains("would release cmd:first (command) of removed worktree")
            && dry.contains("over keep 1")
            && dry.contains("would remove lease slot 0 of pool local")
            && dry.contains("kept old (ssh)"),
        "{dry}"
    );
    assert!(!u.home.join("log").exists());
    let live = u.run(&["pools", "prune"], 0).0;
    assert_eq!(
        live,
        dry.replace("would release", "released")
            .replace("would remove", "removed")
    );
    assert_eq!(
        fs::read_to_string(u.home.join("log"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    let rows = parse(&fs::read_to_string(u.registry()).unwrap()).unwrap();
    assert_eq!(rows["machines"].as_array().unwrap().len(), 2);
}

#[test]
fn prune_distinguishes_removed_and_unused_and_keeps_failed_releases() {
    let u = User::new();
    let gone = format!("{}/gone", u.home.display());
    let private = |root: &str, id: &str| {
        let Value::Object(mut v) = row(root, "command", id, "cloud", false) else {
            unreachable!()
        };
        v.insert("capabilities", object!("sleepOnIdle"=>false));
        v.insert("lastUsedAt", 0);
        Value::Object(v)
    };
    u.write(vec![
        private(&gone, "cmd:gone"),
        private(&u.root, "cmd:unused"),
    ]);
    let dry = u.run(&["pools", "prune", "--dry-run"], 0).0;
    assert!(
        dry.contains("cmd:gone (command) of removed worktree")
            && dry.contains("no daemon for 2 h 0 min"),
        "{dry}"
    );
    let config = u.home.join("squeal/pools.json");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("echo release:", "exit 1; echo release:"),
    )
    .unwrap();
    let (out, err) = u.run(&["pools", "prune"], 1);
    assert!(out.is_empty());
    assert_eq!(
        err.matches("not released, still tracked").count(),
        2,
        "{err}"
    );
    let rows = parse(&fs::read_to_string(u.registry()).unwrap()).unwrap();
    assert_eq!(rows["machines"].as_array().unwrap().len(), 2);
}

#[test]
fn usage_and_corrupt_registry_only_print_to_stderr() {
    let u = User::new();
    fs::write(u.registry(), "broken").unwrap();
    for sub in ["list", "sleep", "prune"] {
        let (out, err) = u.run(&["pools", sub], 1);
        assert!(out.is_empty() && err.ends_with("is not a remote machines file\n"));
        let (out, err) = u.run(&["pools", sub, "--bad"], 2);
        assert!(out.is_empty() && err.starts_with("usage: squeal pools"));
    }
}

#[test]
fn older_daemon_and_broken_reply_never_trigger_direct_sleep() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::net::UnixListener,
    };
    let u = User::new();
    u.write(vec![row(&u.root, "command", "cmd:x", "cloud", true)]);
    let id = squeal_store::layout::worktree_id_for(std::path::Path::new(&u.root)).unwrap();
    let socket = UnixListener::bind(u.home.join(format!("squeal-{id}.sock"))).unwrap();
    let peer = std::thread::spawn(move || {
        for reply in [r#"{"ok":false,"error":"unsupported"}"#, "not JSON"] {
            let (mut stream, _) = socket.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            writeln!(stream, "{reply}").unwrap();
        }
    });
    let args = ["pools", "sleep"];
    assert!(
        u.run(&args, 1)
            .1
            .contains("(unsupported); run `squeal stop` there first")
    );
    assert!(u.run(&args, 1).1.contains("malformed answer"));
    assert!(!u.home.join("log").exists());
    peer.join().unwrap();
}

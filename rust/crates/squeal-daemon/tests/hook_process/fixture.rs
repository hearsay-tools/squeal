#[path = "history/start.rs"]
mod start;
use super::{
    children::{self, Family},
    command::{self, Call, DEV, Launcher},
    git,
    layout::{home, sentinels, settings},
    producer::{self, Root, Server},
};
use squeal_daemon::{
    VERSION,
    consumers::Key,
    launch::ServerGuard,
    scratch::Scratch,
    socket::{self, Lifecycle, Pong, Refusal, Request},
};
use squeal_hooks::Harness;
use squeal_json::{Value, array, object, to_string};
use squeal_store::{StoreKind, layout::worktree_id_for, repos::TestFileRef};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::{Duration, Instant},
};

// Family is a process-wide Linux subreaper. Even a git child must be exclusive.
static CHILDREN: Mutex<()> = Mutex::new(());

pub struct Pair<'a> {
    pub scratch: &'a Scratch,
    pub roots: [Root; 2],
    pub launcher: Launcher,
    family: Family<'a>,
    settings: [PathBuf; 2],
    starts: [Mutex<Option<start::Attempt>>; 2],
}

pub fn with_clone(test: impl FnOnce(&mut Pair<'_>)) {
    // Byte-for-byte test-runner transcripts must not depend on whether the
    // independent code producer finished before the first registration.
    with_analysis(|pair| {
        for root in &pair.roots {
            let path = root.path.join("squeal.config.json");
            let config = fs::read_to_string(&path).unwrap();
            fs::write(
                path,
                config.replacen('{', r#"{"complexity":{"enabled":false},"#, 1),
            )
            .unwrap();
        }
        test(pair);
    });
}

pub fn with_analysis(test: impl FnOnce(&mut Pair<'_>)) {
    // Family must see the unwind to reap descendants and restore the old
    // subreaper. Release the process-wide lock only then, outside the panic.
    let guard = CHILDREN.lock().unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| with_family(test)));
    drop(guard);
    if let Err(payload) = result {
        std::panic::resume_unwind(payload);
    }
}

fn with_family(test: impl FnOnce(&mut Pair<'_>)) {
    let tmp = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in("/tmp")
        .unwrap();
    let base = tmp.path().canonicalize().unwrap();
    for key in ["SQUEAL_NODE", "SQUEAL_PEER_NODE"] {
        command::executable(key);
    }
    git(&base, &["init", "-q", "repo"]);
    let roots = producer::linked(&base);
    let [a, b] = &roots;
    sentinels(a, true);
    let init = producer::invoke(&a.path, "init", &[], "", 0);
    let s = Scratch::open(&a.path).unwrap();
    assert_eq!(init["clone"], s.clone_id());
    s.validate_root(&b.path).unwrap();
    let family = Family::new(&s, tmp);
    let launcher = Launcher::new(&base);
    let settings = settings(&base, &roots, &launcher.path);
    let mut pair = Pair {
        scratch: &s,
        roots,
        launcher,
        family,
        settings,
        starts: Default::default(),
    };
    test(&mut pair);
    children::no_children();
    pair.stopped();
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(10)
}

pub struct Live {
    pub server: Server,
    owner: Pong,
    launches: Vec<i64>,
    /// The test starts engines that cannot run, such as with broken settings.
    pub engines_fail: bool,
}

impl Pair<'_> {
    pub fn key(&self, i: usize, session: &str, agent: &str) -> Key {
        Key::new(
            &worktree_id_for(&self.roots[i].path).unwrap(),
            session,
            agent,
        )
        .unwrap()
    }
    pub fn native(
        &self,
        i: usize,
        host: Harness,
        entry: &str,
        payload: Value,
        sink: command::Sink,
    ) -> Call {
        let flag = if matches!(entry, "session-start" | "user-prompt-submit") {
            let attempt = start::Attempt::new(&self.settings[i]);
            let flag = format!("--scratch-probe={}", attempt.number);
            *self.starts[i].lock().unwrap() = Some(attempt);
            flag
        } else {
            "--scratch".into()
        };
        self.spawn(i, host, entry, payload, sink, &flag)
    }
    fn spawn(
        &self,
        i: usize,
        host: Harness,
        entry: &str,
        payload: Value,
        sink: command::Sink,
        flag: &str,
    ) -> Call {
        Call::spawn(
            Command::new(DEV)
                .current_dir(&self.roots[i].path)
                .args(["hook", flag])
                .arg(&self.settings[i])
                .args([host.name(), entry]),
            &to_string(&payload),
            sink,
            Some(&home(&self.roots[i])),
        )
    }
    pub fn hook(&self, d: &Live, hook: squeal_hooks::Hook) -> Result<squeal_hooks::Reply, Refusal> {
        let request = Request::Hook {
            root: self.roots[0].path.clone(),
            registration: self.roots[0].reg.clone(),
            hook,
        };
        let value = socket::call(self.scratch, &d.owner, &request, deadline()).unwrap()?;
        Ok(squeal_hooks::Reply::decode(&value).unwrap())
    }
    pub fn connect(&mut self, n: usize, root: usize) -> Live {
        self.connect_with(root, |attempt, pair| attempt.registered(pair, n, root))
    }
    /// Pristine `empty_start` only: also a SessionStart intent (032-455).
    pub fn connect_started(&mut self, n: usize, root: usize) -> Live {
        self.connect_with(root, |attempt, pair| attempt.started(pair, n, root))
    }
    fn connect_with(
        &mut self,
        root: usize,
        settle: impl FnOnce(start::Attempt, &Self) -> Result<(Live, String), String>,
    ) -> Live {
        let attempt = self.starts[root]
            .lock()
            .unwrap()
            .take()
            .expect("no start attempt");
        let (live, registration) = settle(attempt, self).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            ServerGuard::acquire(self.scratch).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        assert_eq!(
            fs::read_link(children::process(live.server.pid).join("exe")).unwrap(),
            Path::new(DEV).canonicalize().unwrap()
        );
        self.bind(&live, root);
        assert_eq!(self.roots[root].reg, registration);
        live
    }
    pub fn stats(&self, d: &Live) -> Value {
        let stats = socket::call(self.scratch, &d.owner, &Request::Stats, deadline())
            .unwrap()
            .unwrap();
        assert_eq!(stats["server"], d.server.id.as_str());
        assert_eq!(children::pid(&stats["pid"]), d.server.pid);
        assert_eq!(self.launcher.launches(), d.launches);
        assert!(d.engines_fail || stats["ownerFailures"] == 0);
        assert_eq!(
            stats["cleanupFailures"], 0,
            "cleanup: {:?}",
            stats["cleanupFailureDetails"]
        );
        for name in ["main", "code", "lint"] {
            for k in ["failures", "ambiguous", "full", "maintenanceErrors"] {
                assert_eq!(stats["writers"][name][k], 0, "{name} {k}");
            }
        }
        stats
    }
    pub fn bind(&mut self, d: &Live, i: usize) {
        let id = worktree_id_for(&self.roots[i].path).unwrap();
        let stats = self.stats(d);
        let rows: Vec<_> = stats["roots"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["worktree"] == id.as_str())
            .collect();
        let [row] = rows.as_slice() else {
            panic!("expected one engine for root {i}")
        };
        assert_eq!(row["phase"], "active");
        let reg = row["registration"].as_str().unwrap();
        assert_eq!(reg.len(), 32);
        let root = &mut self.roots[i];
        assert_ne!(root.reg, reg);
        root.reg = reg.into();
    }
    /// The only subagent has changed something: it hears everything (032-900).
    /// Its turn stays as its start left it.
    pub fn child_edited(&self) {
        let path = self.scratch.database(StoreKind::Main).unwrap();
        let db = rusqlite::Connection::open(path).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        let rows = db.execute("DELETE FROM meta WHERE key GLOB 'reader:*'", []);
        assert_eq!(rows.unwrap(), 1);
    }
    /// Asks for the check of `edit`, which is the first one. The agent is in
    /// its turn, so a check for the Stop does not start by itself (032-903).
    pub fn asked(&self, d: &Live, i: usize) {
        let r = &self.roots[i];
        r.until(&d.server, |v| {
            v["observation"]["revision"] == 1 && v["observation"]["ready"].as_bool() == Some(true)
        });
        let run = Request::Run {
            root: r.path.clone(),
            registration: r.reg.clone(),
            files: vec![TestFileRef::new("app", "x.test.mjs")],
            promote_ms: 5000,
        };
        crate::poll::until(deadline(), 10, || {
            match socket::call(self.scratch, &d.owner, &run, deadline()).unwrap() {
                Err(Refusal::Busy) => false,
                reply => reply.is_ok() || panic!("{:?}", reply.err()),
            }
        });
    }
    pub fn produced(&self, d: &Live, i: usize, revision: i64, fail: i64) {
        let r = &self.roots[i];
        let v = r.until(&d.server, |v| {
            v["observation"]["revision"] == revision
                && v["files"][0]["current"].as_bool() == Some(true)
                // A new failure stands at once, and the file runs once more.
                && v["files"][0]["looksAgain"].as_bool().is_none()
        });
        assert_eq!(v["files"].as_array().unwrap().len(), 1);
        assert_eq!(v["files"][0]["path"], "x.test.mjs");
        let known = &v["files"][0]["known"];
        assert_eq!(known["fail"], fail);
        assert_eq!(known["pass"], 2 - fail);
        assert_eq!(known["revision"], revision);
        assert!(
            known["runId"]
                .as_str()
                .unwrap()
                .starts_with(&format!("{}-", r.reg))
        );
        let tmp = r.temp(&self.family.owners);
        let identity = fs::read_to_string(tmp.join("identity")).unwrap();
        assert_eq!(
            squeal_json::parse(&identity).unwrap(),
            array![r.name(), &r.version, tmp.to_str().unwrap()]
        );
        children::host(children::pid(&v["hostPids"][0]), d.server.pid, &r.node);
    }
    pub fn unregister(&self, d: &Live, i: usize) {
        let r = &self.roots[i];
        let before = self.stats(d);
        let result = socket::call(
            self.scratch,
            &d.owner,
            &Request::Unregister {
                root: r.path.clone(),
                registration: r.reg.clone(),
            },
            deadline(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            result,
            object! {"registration"=>&r.reg,"failed"=>false,"cleanupFailed"=>false}
        );
        assert!(!r.temp(&self.family.owners).try_exists().unwrap());
        let stale = Request::Status {
            root: r.path.clone(),
            registration: r.reg.clone(),
            files: false,
        };
        assert_eq!(
            socket::call(self.scratch, &d.owner, &stale, deadline()).unwrap(),
            Err(Refusal::NotRegistered)
        );
        let after = self.stats(d);
        for name in ["main", "code", "lint"] {
            assert!(
                after["writers"][name]["fences"].as_i64().unwrap()
                    > before["writers"][name]["fences"].as_i64().unwrap()
            );
        }
    }
    fn stopped(&self) {
        let _guard = ServerGuard::acquire(self.scratch).unwrap();
        assert!(!self.scratch.socket().unwrap().try_exists().unwrap());
        assert!(!self.family.owners.try_exists().unwrap());
        sentinels(&self.roots[0], false);
    }
    pub fn shutdown(&self, d: Live) {
        self.stats(&d);
        socket::call(self.scratch, &d.owner, &Request::Shutdown, deadline())
            .unwrap()
            .unwrap();
        assert_eq!(children::reap(d.server.pid).exit_status(), Some(0));
        children::no_children();
        self.stopped();
    }
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn a_panicking_family_does_not_fail_the_next_clone() {
    let panic = std::panic::catch_unwind(|| {
        with_clone(|_| panic!("fixture unwind"));
    })
    .unwrap_err();
    assert_eq!(panic.downcast_ref::<&str>(), Some(&"fixture unwind"));
    with_clone(|_| children::no_children());
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn hook_owner_reports_commit_before_visibility_and_final_drain() {
    with_clone(|pair| {
        let d = crate::empty_start(pair);
        let stats = pair.stats(&d);
        let root = &stats["roots"][0];
        let t = &root["trace"];
        let times = [
            "registeredMs",
            "firstInventoryAckMs",
            "firstPublicationMs",
            "firstResultCommitMs",
            "firstFreshVisibilityMs",
        ]
        .map(|name| t[name].as_i64().unwrap());
        assert!(times.is_sorted(), "{t:?}");
        assert_eq!(t["executedFiles"], 1);
        assert_eq!(t["inheritedFiles"], 0);
        assert!(!root["hostPids"].as_array().unwrap().is_empty());
        let r = &pair.roots[0];
        let fake_home = home(r);
        assert!(!fake_home.join(".squeal").exists());
        let out = Command::new(DEV)
            .env_clear()
            .env("HOME", &fake_home)
            .args([
                "bench-status",
                r.name(),
                &d.owner.incarnation,
                r.name(),
                &r.reg,
                "--wait",
                "10000",
                "--json",
            ])
            .output()
            .unwrap();
        let snapshot = squeal_json::parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
        assert_eq!(out.status.code(), Some(0), "{snapshot:?}");
        assert_eq!(snapshot["status"]["daemon"]["state"], "alive");
        assert!(!fake_home.join(".squeal").exists());
        sentinels(r, false);
        let drain = socket::call(pair.scratch, &d.owner, &Request::Shutdown, deadline())
            .unwrap()
            .unwrap();
        assert!(
            drain["writers"]["main"]["committedChanges"]
                .as_i64()
                .unwrap()
                > 0
        );
        assert_eq!(drain["writers"]["main"]["closed"].as_bool(), Some(true));
        assert_eq!(children::reap(d.server.pid).exit_status(), Some(0));
    });
}

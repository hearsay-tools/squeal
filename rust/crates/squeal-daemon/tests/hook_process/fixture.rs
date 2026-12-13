use super::{
    children::{self, Family},
    command::{self, Call, DEV, Launcher},
    git,
    producer::{self, Root, Server},
    run,
};
use squeal_daemon::{
    VERSION,
    consumers::Key,
    launch::ServerGuard,
    scratch::Scratch,
    socket::{self, Lifecycle, Pong, Request},
};
use squeal_hooks::Harness;
use squeal_json::{Value, array, object, to_string};
use squeal_store::{StoreKind, layout::worktree_id_for};
use std::{
    fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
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
    cli: PathBuf,
    settings: [PathBuf; 2],
}

pub fn with_clone(test: impl FnOnce(&mut Pair<'_>)) {
    let _guard = CHILDREN.lock().unwrap();
    let tmp = tempfile::tempdir_in("/tmp").unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let cli = command::executable("SQUEAL_BIN");
    assert_eq!(
        run(Command::new(&cli).current_dir(&base).arg("--version"), ""),
        (0, format!("{VERSION}\n"))
    );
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
        cli,
        settings,
    };
    test(&mut pair);
    children::no_children();
    pair.stopped();
}

fn sentinels(a: &Root, init: bool) {
    let live = a.path.join(".git/squeal");
    if init {
        fs::DirBuilder::new().mode(0o700).create(&live).unwrap();
    }
    for kind in StoreKind::ALL {
        let file = live.join(kind.file_name());
        if init {
            fs::write(&file, kind.file_name()).unwrap();
        }
        assert_eq!(fs::read_to_string(file).unwrap(), kind.file_name());
    }
    assert_eq!(fs::read_dir(live).unwrap().count(), 3);
}

fn text(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn settings(base: &Path, roots: &[Root; 2], launcher: &Path) -> [PathBuf; 2] {
    let sessions = base.join("sessions");
    fs::DirBuilder::new().mode(0o700).create(&sessions).unwrap();
    let bundle = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/claude-code/dist/cli/squeal.mjs")
        .canonicalize()
        .unwrap();
    let entries = [0, 1].map(|i| {
        let r = &roots[i];
        let home = base.join(if i == 0 { "main-home" } else { "linked-home" });
        assert!(home.is_dir());
        let session = &roots[1 - i].node;
        let path = format!("{}:{}:/usr/bin:/bin",
            text(session.parent().unwrap()), text(r.node.parent().unwrap()));
        object! {"anchor"=>roots[0].name(),"root"=>r.name(),"home"=>text(&home),"git"=>"/usr/bin/git",
            "node"=>text(session),"bundle"=>text(&bundle),"env"=>object!{
            "PATH"=>path,"HOME"=>text(&home),"GIT_NO_REPLACE_OBJECTS"=>"1", "GIT_CONFIG_NOSYSTEM"=>"1",
            "LIVE_NODE"=>text(&r.node),"LIVE_ROOT"=>r.name()}}
    });
    [0, 1].map(|i| {
        let facts = object! {"version"=>VERSION,"cwd"=>roots[i].name(),"sessions"=>text(&sessions),"dev"=>text(launcher),
            "command"=>"squeal","skill"=>Value::Null,"process"=>array![i64::from(std::process::id())],
            "env"=>object! {"CLAUDE_CODE_SESSION_ATTENDED"=>"1"},"roots"=>entries.to_vec()};
        let file = base.join(format!("settings-{i}"));
        fs::OpenOptions::new().write(true).create_new(true).mode(0o600)
            .open(&file).unwrap().write_all(to_string(&facts).as_bytes()).unwrap();
        file
    })
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(10)
}

pub struct Live {
    pub server: Server,
    owner: Pong,
    launches: Vec<i64>,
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
    pub fn native(&self, i: usize, host: Harness, entry: &str, payload: Value, lose: bool) -> Call {
        Call::spawn(
            Command::new(&self.cli)
                .current_dir(&self.roots[i].path)
                .args(["hook", "--scratch"])
                .arg(&self.settings[i])
                .args([host.name(), entry]),
            &to_string(&payload),
            lose,
        )
    }
    pub fn connect(&mut self, n: usize, root: usize) -> Live {
        let owner = socket::ping(self.scratch, deadline()).unwrap();
        assert_eq!(owner.lifecycle, Lifecycle::Ready);
        assert_eq!(owner.clone_id, self.scratch.clone_id());
        assert_eq!(owner.version, VERSION);
        let launches = self.launcher.launches();
        assert_eq!(launches.len(), n);
        let stats = socket::call(self.scratch, &owner, &Request::Stats, deadline())
            .unwrap()
            .unwrap();
        let pid = children::pid(&stats["pid"]);
        assert_eq!(stats["pid"], launches[n - 1]);
        assert_eq!(
            fs::read_link(children::process(pid).join("exe")).unwrap(),
            Path::new(DEV).canonicalize().unwrap()
        );
        let server = Server {
            id: owner.incarnation.clone(),
            pid,
        };
        let live = Live {
            server,
            owner,
            launches,
        };
        self.bind(&live, root);
        live
    }
    pub fn stats(&self, d: &Live) -> Value {
        let stats = socket::call(self.scratch, &d.owner, &Request::Stats, deadline())
            .unwrap()
            .unwrap();
        assert_eq!(stats["server"], d.server.id.as_str());
        assert_eq!(children::pid(&stats["pid"]), d.server.pid);
        assert_eq!(self.launcher.launches(), d.launches);
        assert_eq!(stats["ownerFailures"], 0);
        assert_eq!(stats["cleanupFailures"], 0);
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
    pub fn produced(&self, d: &Live, i: usize, revision: i64, fail: i64) {
        let r = &self.roots[i];
        let v = r.until(&d.server, |v| {
            v["observation"]["revision"] == revision
                && v["files"][0]["current"].as_bool() == Some(true)
        });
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
            array![r.name(), &r.version, text(&tmp)]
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

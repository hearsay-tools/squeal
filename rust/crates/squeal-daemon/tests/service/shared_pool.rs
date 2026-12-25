//! Row 032-556: background tests of every clone on one computer share one
//! pool in the production daemon. Every pool directory here is the test's own.
use super::*;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use squeal_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod alone;
#[path = "../host_pool/common.rs"]
#[allow(dead_code)]
mod hp;
mod shared;

fn epoch_ms() -> i64 {
    let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    at.as_millis() as i64
}

/// A clone with node:test files, and the environment of its registrations.
pub struct Clone {
    tmp: tempfile::TempDir,
    pub root: PathBuf,
    env: Vec<(String, String)>,
}

impl Clone {
    pub fn new(runtime: &Path, baseline: &str, files: &[(String, String)]) -> Self {
        let tmp = repo();
        let root = tmp.path().join("repo").canonicalize().unwrap();
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let policy = format!(
            r#"{{"baseline":{{"onStart":"{baseline}"}},
              "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
              "coverage":{{"enabled":false}},"lint":{{"enabled":false}}}}"#
        );
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        for (name, text) in files {
            fs::write(root.join(name), text).unwrap();
        }
        let env = vec![(
            "XDG_RUNTIME_DIR".to_owned(),
            runtime.to_str().unwrap().to_owned(),
        )];
        Self { tmp, root, env }
    }
    pub fn dir(&self) -> PathBuf {
        self.tmp.path().canonicalize().unwrap()
    }
    pub fn set(&mut self, name: &str, value: &str) {
        self.env.retain(|(n, _)| n != name);
        self.env.push((name.into(), value.into()));
    }
    /// Registers the clone's own root; `old` replaces that registration.
    pub fn register(&self, d: &Daemon, old: Option<&str>) -> Value {
        self.register_at(&self.root, d, old)
    }
    /// A linked worktree whose tests differ, so no result is shared.
    fn linked(&self, name: &str) -> PathBuf {
        let at = self.dir().join(name);
        let path = at.to_str().unwrap();
        git(&self.root, &["worktree", "add", "-q", "--detach", path]);
        fs::create_dir(at.join("node_modules")).unwrap();
        for file in fs::read_dir(&at).unwrap().map(|f| f.unwrap().path()) {
            if file.to_str().unwrap().ends_with(".test.mjs") {
                let text = fs::read_to_string(&file).unwrap();
                fs::write(&file, format!("{text}//{name}")).unwrap();
            }
        }
        at
    }
    fn commit(&self) {
        git(&self.root, &["add", "."]);
        git(&self.root, &["commit", "-qm", "tests"]);
    }
    fn register_at(&self, root: &Path, d: &Daemon, old: Option<&str>) -> Value {
        let node = std::env::var("SQUEAL_NODE").unwrap();
        let home = self.dir().join("home");
        fs::create_dir_all(&home).unwrap();
        let mut args = vec![
            d.server.as_str(),
            root.to_str().unwrap(),
            home.to_str().unwrap(),
            "/usr/bin/git",
            node.as_str(),
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            ),
        ];
        args.extend(old);
        let bin = Path::new(&node).parent().unwrap().display();
        let mut input = format!("PATH={bin}:/usr/bin:/bin\0GIT_NO_REPLACE_OBJECTS=1\0");
        for (name, value) in &self.env {
            input.push_str(&format!("{name}={value}\0"));
        }
        client(&self.root, "register", &args, &input)
    }
    pub fn status(&self, d: &Daemon, id: &str) -> Value {
        d.call("status", &[self.root.to_str().unwrap(), id])
    }
}

/// Test files that say in `log` when they start and end. None ends while the
/// file `log.hold` exists.
fn timed(log: &Path, name: &str, n: usize, ms: u64) -> Vec<(String, String)> {
    (0..n)
        .map(|i| {
            (
                format!("{i}.test.mjs"),
                logged(log, &format!("{name}{i}"), ms),
            )
        })
        .collect()
}
fn logged(log: &Path, name: &str, ms: u64) -> String {
    format!(
        "import test from 'node:test';import {{appendFileSync,existsSync}} from 'node:fs';
const say = c => appendFileSync({log:?}, c+' {name} '+Date.now()+'\\n');
const ms = n => new Promise(r=>setTimeout(r,n));
say('S');test('x',async()=>{{while(existsSync({hold:?}))await ms(20);await ms({ms});say('E')}});",
        hold = log.with_extension("hold")
    )
}
fn text(log: &Path) -> String {
    fs::read_to_string(log).unwrap_or_default()
}
fn starts(log: &Path) -> usize {
    text(log).lines().filter(|l| l.starts_with("S ")).count()
}
fn ends(log: &Path) -> usize {
    text(log).lines().filter(|l| l.starts_with("E ")).count()
}
/// The most test files that ran at one time. The log's order is the order of
/// the writes, so no clock is compared.
fn peak(log: &Path) -> usize {
    let (mut now, mut most) = (0_usize, 0);
    for line in text(log).lines() {
        if line.starts_with("S ") {
            now += 1;
            most = most.max(now);
        } else {
            now = now.saturating_sub(1);
        }
    }
    most
}

/// A pool directory and a user config with `slots`, both the test's own.
struct Host(tempfile::TempDir);
impl Host {
    fn new(slots: usize) -> Self {
        let host = Self(tempfile::tempdir().unwrap());
        host.slots("config", slots);
        host
    }
    fn path(&self) -> PathBuf {
        self.0.path().canonicalize().unwrap()
    }
    fn log(&self) -> PathBuf {
        self.path().join("log")
    }
    /// Writes the user config `name` with `slots` and names its directory.
    fn slots(&self, name: &str, slots: usize) -> String {
        let dir = self.path().join(name);
        fs::create_dir_all(dir.join("squeal")).unwrap();
        let text = format!(r#"{{"capacity":{{"hostSlots":{slots}}}}}"#);
        fs::write(dir.join("squeal/config.json"), text).unwrap();
        dir.to_str().unwrap().to_owned()
    }
    /// A clone that runs all its files at start, with this host's settings.
    fn clone(&self, files: &[(String, String)]) -> Clone {
        let mut clone = Clone::new(&self.path(), "lookup-then-run-missing", files);
        clone.set(
            "XDG_CONFIG_HOME",
            self.path().join("config").to_str().unwrap(),
        );
        clone
    }
    /// Stable's own pool in the same directory.
    fn stable(&self, slots: usize) -> hp::Child {
        let dir = self.path().join("squeal");
        let slots = slots.to_string();
        let mut child = hp::Child::ts(&[dir.to_str().unwrap(), "stable", &slots, "16"]);
        child.expect("ready");
        child
    }
}

impl Clone {
    fn meta(&self, d: &Daemon, prefix: &str) -> Option<String> {
        let store = d.scratch.database(squeal_store::StoreKind::Main).unwrap();
        let db = Connection::open_with_flags(store, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let sql = "SELECT value FROM meta WHERE key LIKE ?||'%'";
        db.query_row(sql, [prefix], |r| r.get(0))
            .optional()
            .unwrap()
    }
    /// The lanes that wait for CPU, as status reads them.
    fn waits(&self, d: &Daemon) -> Option<Value> {
        let row = self.meta(d, "pool-wait:")?;
        Some(squeal_json::parse(&row).unwrap()["lanes"].clone())
    }
    /// The text of `squeal status`.
    fn said(&self, d: &Daemon) -> String {
        let now = epoch_ms();
        let request = squeal_status::Request {
            cwd: &self.root,
            now: now as f64,
            wall_ms: now as f64,
            env: &|_| None,
            home_dir: &String::new,
            pinned_node: &|_| Err(std::io::ErrorKind::Unsupported.into()),
            uid: rustix::process::getuid().as_raw(),
            version: squeal_daemon::VERSION,
        };
        let text = squeal_status::TextRequest {
            full: false,
            all_notes: false,
            exe: Path::new("squeal"),
        };
        let stores = |kind| d.scratch.database(kind);
        let said = squeal_status::scratch::status(&request, stores, now, Some(&text));
        said.unwrap().1.unwrap()
    }
    fn trouble(&self, d: &Daemon) -> bool {
        (self.meta(d, "notes.")).is_some_and(|n| n.contains("cannot share test slots"))
    }
}

/// Not a check: the time from an edit of a test to the start of its run, with
/// nothing else in the pool. Numbers are in host_pool/NOTES.md.
#[test]
#[ignore = "a measurement; requires paired Node executables"]
fn measure_edit_to_start() {
    let own = tempfile::tempdir().unwrap();
    let runtime = own.path().canonicalize().unwrap();
    let body = |log: &Path, i: usize| {
        format!(
            "import test from 'node:test';import {{appendFileSync}} from 'node:fs';
appendFileSync({log:?},'{i} '+Date.now()+'\\n');test('x',()=>{{}});"
        )
    };
    let clone = Clone::new(&runtime, "lookup-only", &[]);
    let log = clone.dir().join("starts");
    let file = clone.root.join("x.test.mjs");
    fs::write(&file, body(&log, 0)).unwrap();
    let d = Daemon::init(&clone.root);
    let reg = clone.register(&d, None);
    let id = reg["registration"].as_str().unwrap();
    wait(|| clone.status(&d, id)["observation"]["ready"].as_bool() == Some(true));
    let mut took = Vec::new();
    for i in 1..=15 {
        std::thread::sleep(Duration::from_millis(400));
        let at = epoch_ms();
        fs::write(&file, body(&log, i)).unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        let started = loop {
            let text = fs::read_to_string(&log).unwrap_or_default();
            let line = text.lines().find(|l| l.starts_with(&format!("{i} ")));
            if let Some(line) = line {
                break line.split_once(' ').unwrap().1.parse::<i64>().unwrap();
            }
            assert!(Instant::now() < end, "edit {i} never ran");
            std::thread::sleep(Duration::from_millis(5));
        };
        took.push(started - at);
    }
    took.sort_unstable();
    println!("edit to start, ms: median {} of {took:?}", took[7]);
    d.shutdown();
}

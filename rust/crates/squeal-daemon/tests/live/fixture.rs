use super::{children, git};
use rustix::process::Pid;
use squeal_daemon::{launch::ServerGuard, scratch::Scratch};
use squeal_json::Value;
use std::{
    env, fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const CONFIG: &str = r#"{
  "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
  "baseline":{"onStart":"lookup-then-run-missing"},
  "observe":{"runtimeInputs":false},"coverage":{"enabled":false}
}"#;
const TEST: &str = r#"
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { tmpdir } from 'node:os';
import { setTimeout } from 'node:timers/promises';
import value from './helper.mjs';

test('linked', async () => {
  assert.equal(process.cwd(), process.env.LIVE_ROOT);
  assert.equal(process.execPath, process.env.LIVE_NODE);
  assert.equal(process.env.GIT_NO_REPLACE_OBJECTS, '1');
  const mark = name => tmpdir() + '/' + name;
  fs.writeFileSync(mark('identity'), JSON.stringify([process.cwd(), process.version, tmpdir()]));
  if (value === 'crash' || value === 'stale') {
    fs.writeFileSync(mark(value), String(process.pid));
    const limit = Date.now() + 45000;
    while (!fs.existsSync(mark('release-' + value))) {
      if (Date.now() > limit) throw Error('gate timeout');
      await setTimeout(10);
    }
    // The old imported value passes. Change the selected bytes before reporting.
    fs.writeFileSync('helper.mjs', "export default 'broken'; // newer");
    fs.writeFileSync(mark('old-passed'), value);
  }
  if (value === 'broken') throw Error('fixed diagnostic');
});
"#;
#[path = "../common/dev.rs"]
mod dev;
use dev::BIN;

#[track_caller]
pub fn invoke(anchor: &Path, op: &str, args: &[&str], input: &str, code: i32) -> Value {
    let (exit, reply) = dev::client(anchor, op, args, input, |cmd, data| {
        super::run(cmd.current_dir(anchor), data)
    });
    assert_eq!(exit, code, "{op} {args:?}: {reply:?}");
    assert_eq!(reply.get("error").is_some(), code == 1);
    reply
}

pub struct Server {
    pub id: String,
    pub pid: Pid,
}

impl Server {
    pub fn ensure(roots: [&Root; 2], s: &Scratch) -> Self {
        let replies = thread::scope(|scope| {
            let clients = [0, 1, 0, 1].map(|i| {
                let (go, gate) = mpsc::channel();
                let worker = scope.spawn(move || {
                    gate.recv_timeout(Duration::from_secs(5)).unwrap();
                    invoke(&roots[i].path, "ensure", &[], "", 0)
                });
                (go, worker)
            });
            for (go, _) in &clients {
                go.send(()).unwrap();
            }
            clients.map(|(_, c)| c.join().unwrap())
        });
        let first = &replies[0]["server"];
        assert!(replies.iter().all(|r| &r["server"] == first));
        assert_eq!(
            replies.iter().filter(|r| !r["launched"].is_null()).count(),
            1
        );
        let id = first.as_str().unwrap().to_owned();
        for root in roots {
            let ping = invoke(&root.path, "ping", &[], "", 0);
            assert_eq!(ping["lifecycle"], "ready");
            assert_eq!(ping["server"], id.as_str());
            assert_eq!(ping["clone"], s.clone_id());
            assert_eq!(
                Scratch::open(&root.path).unwrap().socket().unwrap(),
                s.socket().unwrap()
            );
        }
        assert_eq!(
            ServerGuard::acquire(s).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        let stats = invoke(&roots[0].path, "stats", &[&id], "", 0);
        assert_eq!(stats["roots"].as_array().unwrap().len(), 0);
        let pid = children::pid(&stats["pid"]);
        assert_eq!(
            fs::read_link(children::process(pid).join("exe")).unwrap(),
            Path::new(BIN).canonicalize().unwrap()
        );
        Self { id, pid }
    }
}

pub struct Root {
    pub path: PathBuf,
    pub node: PathBuf,
    pub version: String,
    pub reg: String,
    session: PathBuf,
    home: PathBuf,
}

#[allow(dead_code, reason = "Only hook_process uses the default exit policy")]
pub fn linked(tmp: &Path) -> [Root; 2] {
    linked_with_config(tmp, CONFIG)
}

pub fn linked_short_exit(tmp: &Path) -> [Root; 2] {
    let config = CONFIG.replacen('{', r#"{"daemon":{"unusedExitMinutes":0.05},"#, 1);
    linked_with_config(tmp, &config)
}

fn linked_with_config(tmp: &Path, config: &str) -> [Root; 2] {
    let base = tmp.canonicalize().unwrap();
    let seed = base.join("repo");
    fs::write(seed.join("squeal.config.json"), config).unwrap();
    fs::write(seed.join("x.test.mjs"), TEST).unwrap();
    fs::write(seed.join("helper.mjs"), "export default 'good';").unwrap();
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "-qm", "app"]);
    git(&base, &["clone", "--no-local", "-q", "repo", "main"]);
    git(
        &base.join("main"),
        &["worktree", "add", "-q", "--detach", "../linked"],
    );
    let nodes = ["SQUEAL_NODE", "SQUEAL_PEER_NODE"].map(|k| {
        PathBuf::from(env::var_os(k).expect(k))
            .canonicalize()
            .unwrap()
    });
    let versions = nodes.each_ref().map(|n| {
        let (code, text) = super::run(Command::new(n).arg("--version"), "");
        assert_eq!(code, 0);
        text.trim().to_owned()
    });
    assert_ne!(versions[0], versions[1]);
    [(0, "main"), (1, "linked")].map(|(i, name)| {
        let path = base.join(name);
        let home = base.join(format!("{name}-home"));
        for dir in [&home, &path.join("node_modules")] {
            fs::DirBuilder::new().mode(0o700).create(dir).unwrap();
        }
        let version = versions[i].clone();
        assert!(matches!(version.as_str(), "v22.19.0" | "v26.13.0"));
        fs::write(path.join(".node-version"), &version).unwrap();
        Root {
            path,
            node: nodes[i].clone(),
            version,
            reg: String::new(),
            session: nodes[1 - i].clone(),
            home,
        }
    })
}

impl Root {
    pub fn name(&self) -> &str {
        self.path.to_str().unwrap()
    }
    pub fn temp(&self, parent: &Path) -> PathBuf {
        parent.join(format!("registration-{}", self.reg))
    }
    pub fn edit(&self, value: &str, tag: &str) {
        fs::write(
            self.path.join("helper.mjs"),
            format!("export default '{value}'; // {tag}"),
        )
        .unwrap();
    }
    pub fn register(&mut self, d: &Server, replace: bool) {
        let bundle = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../plugins/claude-code/dist/cli/squeal.mjs")
            .canonicalize()
            .unwrap();
        let mut args = vec![
            d.id.as_str(),
            self.name(),
            self.home.to_str().unwrap(),
            "/usr/bin/git",
            self.session.to_str().unwrap(),
            bundle.to_str().unwrap(),
        ];
        if replace {
            args.push(&self.reg);
        }
        // Both the session and the first PATH hit disagree with the project pin.
        let input = format!(
            "PATH={}:{}:/usr/bin:/bin\0HOME={}\0GIT_NO_REPLACE_OBJECTS=1\0LIVE_NODE={}\0LIVE_ROOT={}\0CHANGED={replace}\0",
            self.session.parent().unwrap().display(),
            self.node.parent().unwrap().display(),
            self.home.display(),
            self.node.display(),
            self.name()
        );
        let reply = invoke(&self.path, "register", &args, &input, 0);
        if !replace {
            assert_eq!(reply, invoke(&self.path, "register", &args, &input, 0));
        }
        let reg = reply["registration"].as_str().unwrap();
        assert_ne!(reg, self.reg);
        self.reg = reg.into();
    }
    pub fn snapshot(&self, d: &Server, op: &str) -> Value {
        let reply = invoke(
            &self.path,
            op,
            &[&d.id, self.name(), &self.reg, "files"],
            "",
            0,
        );
        assert_eq!(reply["registration"], self.reg.as_str());
        assert_eq!(reply["fresh"].as_bool(), Some(op == "refresh"));
        reply
    }
    #[track_caller]
    pub fn until(&self, d: &Server, done: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let v = self.snapshot(d, "status");
            if done(&v) {
                return v;
            }
            assert!(Instant::now() < end, "{}: {v:?}", self.name());
            thread::sleep(Duration::from_millis(30));
        }
    }
}

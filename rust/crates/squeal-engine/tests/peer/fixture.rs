use squeal_engine::assembly::{Registration, Seed, WorktreeEngine, Write};
use squeal_json::{Value, object};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

pub struct Scratch(pub PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

const TEST: &str = r#"import test from 'node:test';
import path from 'node:path';
test('loads', async () => {
  const name = path.basename(process.cwd());
  await import('./' + name + '.mjs');
});"#;

impl Scratch {
    pub fn new(runtime: bool) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "peer-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let t = Self(root.canonicalize().unwrap());
        let w = t.0.join("w");
        fs::DirBuilder::new().mode(0o700).create(&w).unwrap();
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let policy = format!(
            r#"{{
          "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
          "baseline":{{"onStart":"lookup-then-run-missing"}},
          "observe":{{"runtimeInputs":{runtime}}},
          "coverage":{{"enabled":false}}
        }}"#
        );
        fs::write(w.join("squeal.config.json"), policy).unwrap();
        fs::write(w.join("a.test.mjs"), TEST).unwrap();
        for name in ["w.mjs", "p.mjs"] {
            fs::write(w.join(name), "export default 1;").unwrap();
        }
        let init = "umask 077
            git init -q
            git add .
            git -c user.name=test -c user.email=test@example.org commit -qm init
            git worktree add -q --detach ../p";
        assert!(
            Command::new("/bin/sh")
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .current_dir(w)
                .args(["-ec", init])
                .status()
                .unwrap()
                .success()
        );
        t
    }
    pub fn start(&self, name: &str, incarnation: &str, seed: Seed) -> WorktreeEngine {
        let tmp = self.0.join(incarnation);
        fs::DirBuilder::new().mode(0o700).create(&tmp).unwrap();
        let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
        let env = WorktreeEnv::new(
            self.0.join(name),
            tmp,
            self.0.clone(),
            "/usr/bin/git".into(),
            Some(node.clone()),
            [(
                "PATH".into(),
                squeal_worktree::path_first(&node, None).unwrap(),
            )]
            .into(),
        )
        .unwrap();
        let reg = Registration::new(
            env,
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            )
            .into(),
            incarnation.into(),
        );
        WorktreeEngine::start(reg, seed, 0).unwrap()
    }
}

pub fn until(mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(12));
        std::thread::sleep(Duration::from_millis(3));
    }
}

pub fn step(e: &mut WorktreeEngine) {
    e.step_granted(1, 1000).unwrap();
    assert!(e.control().last_loss.is_none(), "{:?}", e.status());
}

pub fn ready(e: &mut WorktreeEngine) -> bool {
    step(e);
    if let Some((token, write)) = e.pending() {
        assert!(!matches!(write, Write::Results(_)));
        e.ack(token).unwrap();
    }
    assert!(!e.control().running);
    e.control().ready
}

pub fn settle(e: &mut WorktreeEngine) -> Value {
    let mut report = None;
    until(|| {
        step(e);
        if let Some((token, write)) = e.pending() {
            if matches!(write, Write::Results(_)) {
                report = e.learned().cloned();
            }
            e.ack(token).unwrap();
        }
        e.control().ready && e.status().files[0].current
    });
    report.unwrap()
}

pub fn union(a: Value, b: Value) -> Value {
    let rows = |field: &str| {
        Value::Array(
            [&a, &b]
                .into_iter()
                .flat_map(|v| v[field].as_array().into_iter().flatten().cloned())
                .collect(),
        )
    };
    object! {"observed" => rows("observed"), "environmentObserved" => rows("environmentObserved")}
}

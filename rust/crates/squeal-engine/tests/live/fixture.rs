use squeal_engine::assembly::{Registration, Seed, WorktreeEngine};
use squeal_worktree::{WorktreeEnv, path_first};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

const CONFIG: &str = r#"{
  "nodeTest": [{"name": "app", "include": ["**/*.test.mjs"]}],
  "baseline": {"onStart": "lookup-then-run-missing"},
  "coverage": {"enabled": false}
}"#;

// Register the release listener before signaling entry. The old module value
// stays captured even after Rust overwrites the helper and observes the edit.
const TEST: &str = r#"
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { basename } from 'node:path';
import { tmpdir } from 'node:os';
import value from './helper.mjs';

test('dependent', async () => {
  const root = basename(process.cwd());
  assert.equal(process.env.LIVE_ROOT, root);
  assert.equal(basename(tmpdir()), root + '-temp');
  assert.equal(process.execPath, process.env.LIVE_NODE);
  fs.writeFileSync(tmpdir() + '/version', process.version);
  if (value === 'gate') {
    await new Promise((resolve, reject) => {
      const watcher = fs.watch(tmpdir(), () => {
        if (fs.existsSync(tmpdir() + '/release')) {
          watcher.close();
          clearTimeout(timer);
          resolve();
        }
      });
      const timer = setTimeout(() => {
        watcher.close();
        reject(Error('test gate not released'));
      }, 15000);
      fs.writeFileSync(tmpdir() + '/entered', value);
    });
    fs.writeFileSync(tmpdir() + '/passed', value);
  }
  if (value === 'broken') throw Error('helper broken');
});
"#;

const OTHER: &str = r#"
import test from 'node:test';
import { appendFileSync } from 'node:fs';
test('other', () => appendFileSync(process.env.TMPDIR + '/other', 'x'));
"#;

fn git(dir: &Path, args: &[&str]) {
    let mut child = Command::new("/usr/bin/git")
        .current_dir(dir)
        .env_clear()
        .args([
            "-c",
            "user.name=live",
            "-c",
            "user.email=live@example.invalid",
        ])
        .args(args)
        .spawn()
        .unwrap();
    // A Mac of the CI can keep every new process waiting for 5 s.
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(exit) = child.try_wait().unwrap() {
            assert!(exit.success(), "git {args:?}: {exit}");
            return;
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            std::thread::spawn(move || child.wait());
            panic!("git {args:?} timed out");
        }
        std::thread::park_timeout(Duration::from_millis(2));
    }
}

pub struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

impl Scratch {
    pub fn new() -> Self {
        let dir =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("live-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let scratch = Self(dir.canonicalize().unwrap());
        let root = scratch.0.join("main");
        git(&scratch.0, &["init", "-q", "main"]);
        for (path, data) in [
            ("squeal.config.json", CONFIG),
            ("helper.mjs", "export default 'ok';"),
            ("dependent.test.mjs", TEST),
            ("other.test.mjs", OTHER),
        ] {
            fs::write(root.join(path), data).unwrap();
        }
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "baseline"]);
        git(&root, &["worktree", "add", "-q", "--detach", "../linked"]);
        scratch
    }

    pub fn start(&self, name: &str, variable: &str) -> Root {
        let node = PathBuf::from(std::env::var_os(variable).expect(variable))
            .canonicalize()
            .unwrap();
        let root = self.0.join(name);
        let temp = self.0.join(format!("{name}-temp"));
        fs::create_dir(&temp).unwrap();
        let env = WorktreeEnv::new(
            root.clone(),
            temp.clone(),
            temp.clone(),
            "/usr/bin/git".into(),
            Some(node.clone()),
            [
                ("PATH".into(), path_first(&node, None).unwrap()),
                ("LIVE_NODE".into(), node.into()),
                ("LIVE_ROOT".into(), name.into()),
            ]
            .into(),
        )
        .unwrap();
        let cli = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        );
        let reg = Registration::new(env, cli.into(), name.into());
        let engine = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        Root {
            root,
            temp,
            engine,
            version: String::new(),
            results: vec![],
        }
    }
}

pub struct Root {
    pub root: PathBuf,
    pub temp: PathBuf,
    pub engine: WorktreeEngine,
    pub version: String,
    pub results: Vec<squeal_engine::outcomes::ResultBatch>,
}

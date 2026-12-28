use squeal_engine::assembly::{Registration, Seed, WorktreeEngine, Write};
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

const BLOCK: &str = r#"import test from 'node:test';
import fs from 'node:fs';
test('hold', async () => {
  const name = 'runtime';
  await import('./' + name + '.mjs');
  const p = process.env.TMPDIR;
  fs.writeFileSync(p + '/graph', process.env.SQUEAL_NODE_TEST_GRAPH);
  fs.writeFileSync(p + '/started', fs.realpathSync(process.execPath));
  for (let i=0; i<1000 && !fs.existsSync(p + '/done'); ++i)
    await new Promise(r => setTimeout(r, 10));
});"#;

impl Scratch {
    pub fn new() -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "terminal-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        for dir in [&root, &root.join("tmp"), &root.join("repo")] {
            fs::DirBuilder::new().mode(0o700).create(dir).unwrap();
        }
        let t = Self(root.canonicalize().unwrap());
        t.git("git init -q");
        let repo = t.0.join("repo");
        let peer = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let policy = format!(
            r#"{{
          "nodeTest":[{{"name":"app","node":"{peer}","include":["**/*.test.mjs"]}}],
          "baseline":{{"onStart":"lookup-then-run-missing"}},
          "coverage":{{"enabled":false}}
        }}"#
        );
        fs::write(repo.join("squeal.config.json"), policy).unwrap();
        fs::write(repo.join("blocked.test.mjs"), BLOCK).unwrap();
        fs::write(repo.join("runtime.mjs"), "export default 1;").unwrap();
        t
    }
    fn git(&self, script: &str) {
        let output = Command::new("/bin/sh")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .current_dir(self.0.join("repo"))
            .args(["-ec", &format!("umask 077; {script}")])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    pub fn conflict(&self) {
        self.git(r#"a=$(git hash-object -w runtime.mjs)
            b=$(git hash-object -w blocked.test.mjs)
            printf '100644 %s 2\tother\n100644 %s 3\tother\n' "$a" "$b" | git update-index --index-info"#);
    }
    pub fn resolve(&self) {
        self.git("git update-index --force-remove -- other");
    }
    pub fn block(&self) -> WorktreeEngine {
        let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
        let env = WorktreeEnv::new(
            self.0.join("repo"),
            self.0.join("tmp"),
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
            "terminal".into(),
        );
        let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        let started = self.0.join("tmp/started");
        until(|| {
            e.step_granted(0, 1000).unwrap();
            assert!(e.control().problem.is_none(), "{:?}", e.status());
            if let Some((token, write)) = e.pending() {
                assert!(!matches!(write, Write::Results(_)));
                e.ack(token).unwrap();
            }
            fs::read_to_string(&started).is_ok_and(|s| !s.is_empty())
        });
        assert_eq!(
            PathBuf::from(fs::read_to_string(started).unwrap()),
            PathBuf::from(std::env::var_os("SQUEAL_PEER_NODE").unwrap())
                .canonicalize()
                .unwrap()
        );
        assert!(e.control().executing);
        e
    }
    pub fn logs(&self) -> PathBuf {
        let logs: Vec<_> = fs::read_dir(self.0.join("tmp"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.is_dir()
                    && path
                        .file_name()
                        .unwrap()
                        .as_encoded_bytes()
                        .starts_with(b"run-")
            })
            .collect();
        assert_eq!(logs.len(), 1);
        logs.into_iter().next().unwrap()
    }
    pub fn release(&self) {
        fs::write(self.0.join("tmp/done"), "").unwrap();
    }
}

pub fn until(mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(8));
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub fn terminal(e: &mut WorktreeEngine) -> u64 {
    until(|| {
        let wake = e
            .step_with(2, 3000, |_| panic!("unexpected admission"), |_| {})
            .unwrap();
        if let Some((token, write)) = e.pending() {
            if matches!(write, Write::Results(_)) {
                return true;
            }
            e.ack(token).unwrap();
        } else {
            let c = e.control();
            assert!(
                c.executing || !c.conflict || wake == 2,
                "terminal blocked: {c:?}"
            );
        }
        false
    });
    e.pending().unwrap().0
}

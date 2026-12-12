use squeal_engine::assembly::{Registration, Seed, WorktreeEngine, Write};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
impl Scratch {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "assembly-{}-{}-{name}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        let t = Self(dir.canonicalize().unwrap());
        fs::create_dir(t.0.join("tmp")).unwrap();
        assert!(
            Command::new("/usr/bin/git")
                .env_clear()
                .args(["init", "-q"])
                .arg(t.0.join("repo"))
                .status()
                .unwrap()
                .success()
        );
        t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
        t.write("a.test.mjs","import test from 'node:test';import n from './n.mjs';test('works',()=>{if(n!==1)throw Error('wrong')})");
        t.write("n.mjs", "export default 1;");
        t
    }
    fn write(&self, path: &str, data: &str) {
        fs::write(self.0.join("repo").join(path), data).unwrap();
    }
    fn reg(&self) -> Registration {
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
        Registration::new(
            env,
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            )
            .into(),
            "test".into(),
        )
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn writes_do_not_publish_before_ack() {
    let t = Scratch::new("one");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let started = Instant::now();
    loop {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            e.status()
        );
        e.step(started.elapsed().as_millis() as u64, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            let results = matches!(write, Write::Results(_));
            assert!(e.ack(token + 1).is_err());
            assert_eq!(e.pending().unwrap().0, token);
            if results {
                assert!(!e.status().files[0].current);
            }
            e.ack(token).unwrap();
            if results {
                assert!(e.status().files[0].current, "{:?}", e.status());
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    e.shutdown().unwrap();
}

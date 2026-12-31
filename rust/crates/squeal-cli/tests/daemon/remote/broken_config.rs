//! 032-1276. Beside a remote the reason of a failed runner named the call that
//! failed. The live host fails at one call and the retry in a new host at
//! another, so a session heard of one broken config twice. What the config
//! itself says is told and shown in full, whatever it looks like.
use super::*;

const SETTINGS: &str = r#"{"nodeTest":[{"name":"app","include":["*.fixture.mjs"]}],"coverage":{"enabled":false},"complexity":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#;
const GOOD: &str = "export default {test:{cache:false,include:['*.spec.mjs']}};";
const FILES: [&str; 5] = ["status", "--wait", "20000", "v.spec.mjs", "n.fixture.mjs"];
const NEWS: &str = "the vitest runner could not list its test files: ";

struct Scene {
    repo: Repo,
    path: std::ffi::OsString,
}
impl Scene {
    /// A live Vitest host here and a healthy node:test project, with a remote or without.
    fn new(remote: bool) -> Self {
        let repo = Repo::new();
        let path = if remote {
            seed(&repo.root, &repo.runtime);
            configure(&repo.root, &repo.runtime, "local")
        } else {
            std::env::var_os("PATH").unwrap()
        };
        let scene = Self { repo, path };
        scene.put("squeal.config.json", SETTINGS);
        scene.put("vitest.config.mjs", GOOD);
        scene.put("v.spec.mjs", "import {it} from 'vitest';it('v',()=>{});");
        let node = "import test from 'node:test';test('n',()=>{});";
        scene.put("n.fixture.mjs", node);
        let modules = scene.repo.root.join("node_modules");
        fs::create_dir_all(&modules).unwrap();
        for name in ["vitest", "@vitest"] {
            let real = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/");
            let real = fs::canonicalize(format!("{real}{name}")).unwrap();
            std::os::unix::fs::symlink(real, modules.join(name)).unwrap();
        }
        scene.hook("session-start", "SessionStart");
        scene.current();
        scene.tools(3);
        scene
    }
    fn put(&self, name: &str, text: &str) {
        fs::write(self.repo.root.join(name), text).unwrap();
    }
    fn throw(&self, why: &str) {
        self.put("vitest.config.mjs", &format!("throw Error('{why}');{GOOD}"));
    }
    fn hook(&self, name: &str, event: &str) -> String {
        let env = [("PATH", self.path.to_str().unwrap())];
        let out = self
            .repo
            .hook_output("claude-code", "one", name, event, &env);
        String::from_utf8(out.stdout).unwrap()
    }
    fn status(&self, args: &[&str]) -> std::process::Output {
        let mut cli = self.repo.cli();
        cli.env("PATH", &self.path).args(args).output().unwrap()
    }
    fn current(&self) {
        let out = self.status(&FILES);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
    }
    fn tools(&self, count: usize) -> String {
        let mut said = String::new();
        for _ in 0..count {
            said += &self.hook("post-tool-batch", "PostToolBatch");
            std::thread::sleep(Duration::from_millis(400));
        }
        said
    }
    /// Until the session hears of it, and as long as the next host needs to fail too.
    fn heard(&self) -> String {
        let mut said = String::new();
        for _ in 0..50 {
            said += &self.tools(1);
            if said.contains(NEWS) {
                return said + &self.tools(6);
            }
        }
        panic!("not told: {said}");
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn a_config_that_breaks_beside_a_remote_is_told_once() {
    let scene = Scene::new(true);
    for n in 0..3 {
        scene.throw("config is broken");
        let said = scene.tools(10);
        assert_eq!(said.matches(NEWS).count(), 1, "{n}: {said}");
        let line = format!("{NEWS}config is broken. ");
        assert!(said.contains(&line), "{said}");
        scene.put("vitest.config.mjs", GOOD);
        scene.current();
        let said = scene.tools(2);
        assert!(!said.contains(NEWS), "{said}");
    }
}

/// The words of a config are no call of ours, no lost call and no protocol.
fn each_is_told(remote: bool) {
    let scene = Scene::new(remote);
    for why in [
        "database query timed out: alpha",
        "database query timed out: beta",
        "service lookup timed out: cache",
        "setup: missing credential",
        "install: missing credential",
        "missing credential",
        "testFiles: missing credential",
        "runner host: missing credential",
        "runner host: testFiles: missing credential",
    ] {
        scene.throw(why);
        let said = scene.heard();
        assert_eq!(said.matches(NEWS).count(), 1, "{why}: {said}");
        let line = format!("{NEWS}{why}");
        assert!(said.contains(&format!("{line}. ")), "{why}: {said}");
        let status = String::from_utf8(scene.status(&["status"]).stdout).unwrap();
        assert!(status.contains(&format!("{line}\n")), "{why}: {status}");
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn what_a_broken_config_says_is_told_in_full() {
    each_is_told(false);
}

#[test]
#[ignore = "requires pnpm install"]
fn what_a_broken_config_says_beside_a_remote_is_told_in_full() {
    each_is_told(true);
}

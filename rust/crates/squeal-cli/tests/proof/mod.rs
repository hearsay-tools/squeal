use squeal_json::Value;
use std::{env, fs, path::Path, process::Command};

pub(super) struct Repo(tempfile::TempDir);
impl Repo {
    pub fn new() -> Self {
        let d = Self(tempfile::tempdir().unwrap());
        for p in ["home", "tmp", "run", "repo"] {
            fs::create_dir(d.0.path().join(p)).unwrap();
        }
        d.git(&["init", "-q"]);
        d.put(
            "squeal.config.json",
            r#"{"nodeTest":[{"name":"node","include":["*.test.cjs"]}]}"#,
        );
        d
    }
    fn command(&self, exe: &str) -> Command {
        let mut c = Command::new(exe);
        let root = self.0.path();
        let cli = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../plugins/claude-code/dist/cli/squeal.mjs");
        c.env_clear()
            .env("PATH", env::var_os("PATH").unwrap())
            .env("HOME", root.join("home"))
            .env("TMPDIR", root.join("tmp"))
            .env("XDG_RUNTIME_DIR", root.join("run"))
            .env("SQUEAL_RUNNER_HOST", cli)
            .current_dir(root.join("repo"));
        c
    }
    fn git(&self, args: &[&str]) {
        let out = self.command("git").args(args).output().unwrap();
        assert!(out.status.success(), "{out:?}");
    }
    pub fn put(&self, file: &str, text: &str) {
        fs::write(self.0.path().join("repo").join(file), text).unwrap();
    }
    pub fn commit(&self) {
        self.git(&["add", "."]);
        self.git(&[
            "-c",
            "user.email=a@b",
            "-c",
            "user.name=a",
            "commit",
            "-qm",
            "test",
        ]);
    }
    pub fn run(&self, args: &[&str], code: i32) -> String {
        let out = self
            .command(env!("CARGO_BIN_EXE_squeal"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?}: {out:?}");
        if code == 2 {
            assert!(out.stdout.is_empty());
            String::from_utf8(out.stderr).unwrap()
        } else {
            String::from_utf8(out.stdout).unwrap()
        }
    }
    pub fn json(&self, args: &[&str], code: i32) -> Value {
        let text = self.run(&[args, &["--json"]].concat(), code);
        squeal_json::parse(&text).unwrap()
    }
}

#[test]
fn proves_commits_not_dirty_tree() {
    let r = Repo::new();
    r.put("x.cjs", "module.exports=1");
    r.commit();
    r.put("x.cjs", "module.exports=2");
    r.put(
        "x.test.cjs",
        "require('node:test')('value',()=>require('node:assert').equal(require('./x.cjs'),2))",
    );
    r.commit();
    r.put("x.cjs", "module.exports=3");
    let v = r.json(
        &["proof", "x.test.cjs", "--base", "HEAD^", "--case", "source"],
        0,
    );
    assert_eq!(v["version"], "squeal-proof/1");
    assert_eq!(v["counts"]["proven"].as_i64(), Some(1));
    assert_eq!(v["runs"].as_i64(), Some(2));
    assert_eq!(v["dirty"].as_array().unwrap()[0], "x.cjs");
}
#[test]
fn dependency_proof_hides_only_in_temporary_trees_and_runs_control() {
    let r = Repo::new();
    r.put("setting", "on");
    r.put("x.test.cjs","require('node:test')('setting',()=>{if(!require('node:fs').existsSync('setting'))throw new TypeError('no setting')})");
    r.commit();
    r.put("x.test.cjs","require('node:test')('setting',()=>{require('node:assert').equal(process.env.SETTING,'on')})");
    r.commit();
    let args = [
        "proof",
        "x.test.cjs",
        "--base=HEAD^",
        "--case=dependency",
        "--without",
        "setting",
        "--env",
        "SETTING=on",
    ];
    let v = r.json(&args, 3);
    assert_eq!(v["files"][0]["verdict"], "red for another reason");
    let v = r.json(
        &[&args[..], &["--repeat=2", "--red-error", "no setting"]].concat(),
        0,
    );
    assert_eq!(v["files"][0]["evidence"], "thrown");
    assert_eq!(
        v["files"][0]["controlReading"],
        "red only under the conditions"
    );
    assert_eq!(v["files"][0]["green"]["runs"], 2);
    assert!(r.0.path().join("repo/setting").exists());
}
#[test]
fn refuses_ambiguous_helpers_and_reports_not_red_and_not_green() {
    let r = Repo::new();
    r.put("helper.cjs", "module.exports=1");
    r.put(
        "x.test.cjs",
        "require('node:test')('value',()=>require('node:assert').equal(require('./helper.cjs'),3))",
    );
    r.commit();
    r.put("helper.cjs", "module.exports=2");
    r.commit();
    let a = ["proof", "x.test.cjs", "--base", "HEAD^"];
    let v = r.json(&a, 3);
    assert_eq!(v["runs"], 0);
    assert!(
        v["sourceRerun"]
            .as_str()
            .unwrap()
            .contains("--source helper.cjs")
    );
    assert!(
        r.run(&[&a[..], &["--source", "helper.cjs"]].concat(), 1)
            .contains("not green")
    );
    r.put("x.test.cjs", "require('node:test')('ok',()=>{})");
    r.commit();
    assert!(
        r.run(&[&a[..], &["--case", "source"]].concat(), 1)
            .contains("not red")
    );
    assert!(
        r.run(&[&a[..], &["--case", "dependency"]].concat(), 2)
            .contains("needs a condition")
    );
    assert!(
        r.run(&[&a[..], &["--without", ".git"]].concat(), 2)
            .contains("cannot be hidden")
    );
}

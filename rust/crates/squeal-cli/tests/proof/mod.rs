#[cfg(unix)]
mod repairs;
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
    pub fn root(&self) -> std::path::PathBuf {
        self.0.path().join("repo")
    }
    pub fn command(&self, exe: &str) -> Command {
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
    let sub = r.root().join("sub");
    fs::create_dir(&sub).unwrap();
    let run = |args: &[&str], code| {
        let out = r
            .command(env!("CARGO_BIN_EXE_squeal"))
            .current_dir(&sub)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let text = run(&["proof", "../x.test.cjs", "--base=HEAD^"], 0);
    assert!(text.contains("the new test fails on the old code"));
    assert!(text.contains("not the uncommitted change to x.cjs"));
    let at = run(&["status", "--at", "HEAD^", "../x.test.cjs", "--json"], 3);
    let v = squeal_json::parse(&at).unwrap();
    let file = &v["files"][0];
    assert_eq!(file["path"], "x.test.cjs", "{v}");
    assert!(text.contains(" ../x.test.cjs --run`"), "{text}");
    assert!(
        file["proof"]
            .as_str()
            .unwrap()
            .starts_with("squeal proof ../x.test.cjs --base "),
        "{v}"
    );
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

#[test]
fn case_test_reuses_stored_red_and_green_and_forces_repeats() {
    let r = Repo::new();
    let writer = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/claude-code/dist/cli/squeal.mjs");
    for (n, expected) in [(1, 3), (2, 0)] {
        r.put(
            "x.test.cjs",
            &format!("require('node:test')('value',()=>require('node:assert').equal({n},2))"),
        );
        r.commit();
        let out = r
            .command("node")
            .arg(&writer)
            .args(["code", "--base", "HEAD", "--test=x.test.cjs", "--json"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(expected), "{out:?}");
    }
    let a = ["proof", "x.test.cjs", "--base=HEAD^", "--case=test"];
    let v = r.json(&a, 0);
    assert_eq!(v["runs"], 0, "{}", squeal_json::to_string(&v));
    for side in ["red", "green"] {
        assert_eq!(v["files"][0][side]["from"], "store")
    }
    let v = r.json(&[&a[..], &["--repeat=2"]].concat(), 0);
    assert_eq!(v["runs"], 3);
    // Expire before dispatch, not at a machine-dependent point inside a repeat.
    let timed = [&a[..], &["--repeat=2", "--timeout=1"]].concat();
    #[cfg(unix)]
    let v = repairs::report(
        r.command(env!("CARGO_BIN_EXE_squeal"))
            .env("SQUEAL_NODE", repairs::delayed_node(&r))
            .args(timed)
            .arg("--json"),
        3,
    );
    #[cfg(not(unix))]
    let v = r.json(&timed, 3);
    assert_eq!(v["notRun"], 1);
}

#[test]
fn home_keep_copies_only_named_paths() {
    let r = Repo::new();
    let home = r.0.path().join("home");
    let visible = home.join("visible");
    let hidden = home.join("hidden");
    fs::write(&visible, "yes").unwrap();
    fs::write(&hidden, "yes").unwrap();
    r.put("x.test.cjs", "require('node:test')('old',()=>require('node:assert').ok(require('node:fs').existsSync(process.env.HOME+'/hidden')))");
    r.commit();
    r.put("x.test.cjs", "require('node:test')('new',()=>{let fs=require('node:fs');let assert=require('node:assert');assert(!fs.existsSync(process.env.HOME+'/hidden'));assert.equal(fs.readFileSync(process.env.HOME+'/visible','utf8'),'yes')})");
    r.commit();
    let a = [
        "proof",
        "x.test.cjs",
        "--base=HEAD^",
        "--case=dependency",
        "--without",
        hidden.to_str().unwrap(),
        "--home-keep",
        visible.to_str().unwrap(),
    ];
    let v = r.json(&a, 0);
    assert_eq!(
        v["files"][0]["controlReading"],
        "red only under the conditions"
    );
    assert!(hidden.exists());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&hidden, home.join("linked")).unwrap();
        assert!(
            r.run(
                &[&a[..7], &[home.join("linked").to_str().unwrap()]].concat(),
                2
            )
            .contains("is a link")
        );
    }
}

#[test]
fn a_mutated_checkout_or_missing_product_import_cannot_prove_red() {
    let r = Repo::new();
    r.commit();
    r.put("added.cjs", "module.exports=2");
    r.put(
        "x.test.cjs",
        "require('node:test')('new',()=>require('node:assert').equal(require('./added.cjs'),2))",
    );
    r.commit();
    let args = ["proof", "x.test.cjs", "--base=HEAD^", "--case=source"];
    let v = r.json(&args, 3);
    assert_eq!(
        v["files"][0]["verdict"],
        "not comparable",
        "{}",
        squeal_json::to_string(&v)
    );
    assert!(
        v["files"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("absent at")
    );
    r.put("added.cjs", "module.exports=3");
    r.put("x.test.cjs","require('node:test')('new',()=>{require('node:fs').writeFileSync('added.cjs','');require('node:assert').fail()})");
    r.commit();
    let v = r.json(&args, 3);
    assert_eq!(v["files"][0]["verdict"], "not comparable");
    assert_eq!(
        fs::read_to_string(r.root().join("added.cjs")).unwrap(),
        "module.exports=3"
    );
}

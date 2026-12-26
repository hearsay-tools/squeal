//! Scratch commits and real gzip bundles. Set SQUEAL_SELECT_ORACLE to the
//! matching Node executable for byte comparisons with the shipped TS CLI.
use squeal_ci::{
    codec::gzip,
    select::{read_manifest, run_cli},
    versions,
};
use squeal_json::{Value, array, object, to_string};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub(in crate::ci) fn run(cwd: &Path, args: &[&str]) -> (i32, String, String) {
    let actual = run_cli(
        &args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>(),
        cwd,
    );
    if let Some(node) = std::env::var_os("SQUEAL_SELECT_ORACLE") {
        let cli = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        );
        let expected = Command::new(node)
            .current_dir(cwd)
            .args(["--disable-warning=ExperimentalWarning", cli, "ci", "select"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            actual.2,
            String::from_utf8_lossy(&expected.stderr),
            "{args:?}"
        );
        assert_eq!(
            actual.1,
            String::from_utf8_lossy(&expected.stdout),
            "{args:?}"
        );
        assert_eq!(Some(actual.0), expected.status.code(), "{args:?}");
    }
    actual
}

pub(in crate::ci) fn git(cwd: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(cwd)
        .args([
            "-c",
            "user.name=squeal",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgSign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().into()
}

pub(in crate::ci) struct Repo {
    _tmp: tempfile::TempDir,
    pub root: PathBuf,
    pub base: String,
}
impl Repo {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("work");
        fs::create_dir(&root).unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
        let mut repo = Self {
            _tmp: tmp,
            root,
            base: String::new(),
        };
        repo.base = repo.commit(files);
        repo
    }
    pub fn git(&self, args: &[&str]) -> String {
        git(&self.root, args)
    }
    pub fn commit(&self, files: &[(&str, &str)]) -> String {
        for (path, data) in files {
            let dest = self.root.join(path);
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::write(dest, data).unwrap();
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "--allow-empty", "-qm", "c"]);
        self.git(&["rev-parse", "HEAD"])
    }
    pub fn write(&self, file: &str, bundle: &Value) {
        fs::write(self.root.join(file), gzip(to_string(bundle).as_bytes())).unwrap();
    }
    pub fn run(&self, args: &[&str]) -> (i32, String, String) {
        let mut argv = vec!["--base", self.base.as_str(), "--export", "../export.gz"];
        argv.extend(args);
        run(&self.root, &argv)
    }
    pub fn plan(&self, args: &[&str]) -> Value {
        let (code, out, err) = self.run(args);
        assert_eq!(code, 0, "{err}");
        read_manifest(&out).unwrap()
    }
    pub fn export(&self, b: &Value) {
        self.write("../export.gz", b);
    }
}

pub(in crate::ci) fn set(value: &mut Value, key: &str, v: impl Into<Value>) {
    let Value::Object(o) = value else {
        panic!("expected object")
    };
    o.insert(key, v);
}
/// What the Rust export alone says of its sets (032-719).
pub(in crate::ci) fn whole(bundle: &mut Value) {
    let mut header = bundle["header"].clone();
    set(&mut header, squeal_store::result_set::WHOLE_SETS, true);
    set(bundle, "header", header);
}
pub(in crate::ci) fn environment(project: &str, runner: &str, include: &str) -> Value {
    let version = match runner {
        "vitest" => versions::VITEST,
        "node-test" => versions::NODE_TEST,
        "jest" => versions::JEST,
        "pytest" => versions::PYTEST,
        other => panic!("no adapter version for {other}"),
    };
    object! {
        "project"=>project,"hash"=>"h",
        "descriptor"=>object!{"runnerName"=>runner,"adapterVersion"=>version,"files"=>array![array!["runner.ts","h"]],"nodeVersion"=>"v26.13.0","platform"=>"linux","arch"=>"x64"},
        "testPatterns"=>object!{"include"=>array![include]},
    }
}
pub(in crate::ci) fn file(path: &str, reads: &[&str]) -> Value {
    object! {"project"=>"unit","path"=>path,"key"=>"k","observed"=>object!{},
    "closure"=>object!{"complete"=>false,"method"=>"m","paths"=>reads.iter().map(|s|s.to_string()).collect::<Vec<_>>()}}
}
pub(in crate::ci) fn result(path: &str, ms: f64) -> Value {
    object! {"project"=>"unit","testPath"=>path,"kind"=>"file","fullName"=>Value::Null,"location"=>Value::Null,"key"=>"k","outcome"=>"pass","durationMs"=>ms}
}
pub(in crate::ci) fn header(commit: &str) -> Value {
    object! {"squealVersion"=>"0.1.812","keyFormat"=>21_i64,"commit"=>commit,"dirty"=>true,"source"=>object!{"kind"=>"github"},"createdAt"=>100_i64}
}
pub(in crate::ci) fn bundle(commit: &str, files: Vec<Value>) -> Value {
    let results = files
        .iter()
        .enumerate()
        .map(|(i, f)| result(f["path"].as_str().unwrap(), 100.0 * (i + 1) as f64))
        .collect::<Vec<_>>();
    object! {"format"=>"squeal-results/1","header"=>header(commit),
    "environments"=>array![environment("unit","vitest","**/*.test.ts")],
    "testFiles"=>files,"observedStartup"=>array![],"results"=>results}
}

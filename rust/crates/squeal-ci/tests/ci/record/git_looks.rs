//! 032-1270, from the real Vitest and its recorder to the export.
use super::*;

const LOOKS: [(&str, &str); 4] = [
    ("config", "fs.readFileSync('.git/config')"),
    ("head", "fs.statSync('.git');fs.readFileSync('.git/HEAD')"),
    ("kind", "fs.existsSync('.git')"),
    ("none", "0"),
];

#[test]
fn an_export_says_which_tests_looked_into_git() {
    let bin = std::env::current_exe().unwrap();
    if std::env::var_os("SQUEAL_TEST_RECORD_SUBPROCESS").is_none() {
        let name = "ci::record::git_looks::an_export_says_which_tests_looked_into_git";
        let mut own = Command::new(bin);
        own.args(["--exact", name, "--nocapture"]);
        own.env("CI", "true")
            .env("SQUEAL_TEST_SETTLED_MS", "-Infinity");
        own.env("SQUEAL_TEST_RECORD_SUBPROCESS", "yes");
        assert!(own.status().unwrap().success());
        return;
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let modules = repo.canonicalize().unwrap().join("node_modules");
    if !modules.join("vitest").exists() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().canonicalize().unwrap();
    let root = cwd.join("job");
    fs::create_dir_all(root.join("node_modules")).unwrap();
    std::os::unix::fs::symlink(modules.join("vitest"), root.join("node_modules/vitest")).unwrap();
    for (name, look) in LOOKS {
        let text = format!(
            "import fs from 'node:fs';import {{test}} from 'vitest';test('{name}',()=>{{{look}}});"
        );
        fs::write(root.join(format!("{name}.test.mjs")), text).unwrap();
    }
    let package = r#"{"name":"fixture","private":true,"type":"module"}"#;
    fs::write(root.join("package.json"), package).unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "fixture"]);
    let entry = "ci::record::endpoint_entry --nocapture --quiet | sed -n '/^{/p'";
    let exe = script(&cwd, &format!("\"{}\" --exact {entry}", bin.display()));
    let vitest = modules.join("vitest/vitest.mjs");
    let mut a = args(&["--shard=1/1", "--out", "../parts", "--", "node"]);
    a.extend([vitest.to_str().unwrap().into(), "run".into()]);
    let (code, _, err) = run_with_exe(&a, &root, &exe);
    assert_eq!(code, 0, "{err}");
    let a = args(&["--parts", "../parts", "--out", "../out.gz"]);
    let (code, _, err) = export::run_cli(&a, &root);
    assert_eq!(code, 0, "{err}");
    let bundle = squeal_ci::codec::read_bundle(&fs::read(cwd.join("out.gz")).unwrap()).unwrap();
    let files = bundle["testFiles"].as_array().unwrap();
    assert_eq!(files.len(), LOOKS.len(), "{err}");
    let of = |name: &str| {
        let path = format!("{name}.test.mjs");
        let file = files.iter().find(|f| f["path"] == path.as_str()).unwrap();
        let paths = file["closure"]["paths"].as_array().unwrap().iter();
        let git = paths
            .filter_map(|p| p.as_str())
            .filter(|p| p.starts_with(".git"));
        let git: Vec<_> = git.map(str::to_owned).collect();
        (git, file["gitKind"].as_bool())
    };
    let git = |names: &[&str]| names.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(of("config"), (git(&[".git/HEAD", ".git/config"]), None));
    assert_eq!(of("head"), (git(&[".git", ".git/HEAD"]), None));
    assert_eq!(of("kind"), (git(&[".git"]), Some(true)));
    assert_eq!(of("none"), (git(&[]), None));
}

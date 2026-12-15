use super::{fs, git, run_cli};
use std::{path::Path, process::Command};

fn save(root: &Path) {
    git(root, &["add", "."]).unwrap();
    git(
        root,
        &[
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@b",
            "commit",
            "-qm",
            "save",
        ],
    )
    .unwrap();
}

fn oracle(root: &Path) -> Command {
    let mut node = Command::new("node");
    node.current_dir(root)
        .env("CI", "true")
        .env("SQUEAL_TEST_SETTLED_MS", "-Infinity")
        .args([
            "--disable-warning=ExperimentalWarning",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            ),
            "ci",
        ]);
    node
}

// Keep GITHUB_OUTPUT private to the subprocess, including under parallel libtest.
#[test]
fn proof_process() {
    if let Ok(args) = std::env::var("SQUEAL_TEST_PROOF_ARGS") {
        let (code, out, err) = run_cli(
            &args
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
            Path::new("."),
        );
        fs::write("../stdout", out).unwrap();
        fs::write("../stderr", err).unwrap();
        std::process::exit(code);
    }
}

fn refused(root: &Path, flags: &str, count: usize) -> String {
    let args = format!("--against HEAD~ --head HEAD {flags} --json --exit-code --github-output");
    let expected = oracle(root)
        .env("GITHUB_OUTPUT", "../expected")
        .arg("proof")
        .args(args.split_whitespace())
        .output()
        .unwrap();
    assert_eq!(expected.status.code(), Some(1), "{expected:?}");
    let actual = Command::new(std::env::current_exe().unwrap())
        .current_dir(root)
        .args(["--exact", "ci::proof::evidence::proof_process"])
        .env("GITHUB_OUTPUT", "../actual")
        .env("SQUEAL_TEST_PROOF_ARGS", &args)
        .output()
        .unwrap();
    let out = fs::read_to_string(root.join("../stdout")).unwrap();
    assert_eq!(out, String::from_utf8(expected.stdout).unwrap());
    assert_eq!(fs::read(root.join("../stderr")).unwrap(), expected.stderr);
    assert_eq!(actual.status.code(), Some(1));
    let github = fs::read_to_string(root.join("../actual")).unwrap();
    assert_eq!(
        github,
        fs::read_to_string(root.join("../expected")).unwrap()
    );
    assert_eq!(
        github,
        format!("proven=false\nmatched_commit=\ndiff_count={count}\n")
    );
    assert_eq!(
        squeal_json::parse(&out).unwrap()["proven"].as_bool(),
        Some(false)
    );
    out
}

#[test]
fn committed_config_keeps_non_json_whitespace() {
    for invalid in ["{}\u{a0}", "\u{85}{}"] {
        for (base, head) in [(invalid, invalid), (invalid, "{}"), ("{}", invalid)] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().join("checkout");
            fs::create_dir(&root).unwrap();
            git(&root, &["init", "-q"]).unwrap();
            let config = root.join("squeal.config.json");
            fs::write(&config, base).unwrap();
            save(&root);
            fs::write(&config, head).unwrap();
            fs::write(root.join("x"), "x").unwrap();
            save(&root);
            assert!(refused(&root, "--ignore **", 0).contains("not valid JSON"));
        }
    }
}

#[test]
fn multipart_export_protects_observed_read() {
    let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules");
    if !modules.join("vitest").exists() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("checkout");
    fs::create_dir(&root).unwrap();
    git(&root, &["init", "-q"]).unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
    std::os::unix::fs::symlink(modules.join("vitest"), root.join("node_modules/vitest")).unwrap();
    fs::write(
        root.join("package.json"),
        r#"{"name":"fixture","type":"module"}"#,
    )
    .unwrap();
    fs::write(
        root.join("squeal.config.json"),
        r#"{"ci":{"proof":{"ignore":["*.txt"]}},"inputs":["extra/**"]}"#,
    )
    .unwrap();
    fs::write(root.join("a.test.mjs"), "import {test} from 'vitest'; import fs from 'node:fs'; test('read',()=>{fs.readFileSync('data.txt')});").unwrap();
    fs::write(root.join("data.txt"), "before").unwrap();
    save(&root);
    for args in [
        &[
            "record",
            "--out",
            "../parts",
            "--",
            "node",
            modules.join("vitest/vitest.mjs").to_str().unwrap(),
            "run",
            "a.test.mjs",
        ][..],
        &[
            "export",
            "--parts",
            "../parts",
            "--out",
            "../out.gz",
            "--with-input-hashes",
        ],
    ] {
        let output = oracle(&root).args(args).output().unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    let status = Command::new("node")
        .current_dir(&root)
        .args([
            "-e",
            r#"
const fs = require('node:fs'), z = require('node:zlib');
const b = z.gunzipSync(fs.readFileSync('../out.gz'));
const two = Buffer.concat([z.gzipSync(b.subarray(0, 50)), z.gzipSync(b.subarray(50))]);
require('node:assert/strict').deepEqual(z.gunzipSync(two), b);
fs.writeFileSync('../two.gz', two);"#,
        ])
        .status()
        .unwrap();
    assert!(status.success());
    for name in ["data.txt", "other.txt"] {
        fs::write(root.join(name), "after").unwrap();
    }
    save(&root);
    let out = refused(&root, "--export ../two.gz", 1);
    assert!(out.contains("inputs+export") && out.contains("data.txt"));
}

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

fn compare(root: &Path, flags: &str, proven: bool, count: usize) -> String {
    let base = git(root, &["rev-parse", "HEAD~"]).unwrap();
    let matched = if proven { &base } else { "" };
    for name in ["actual", "expected"] {
        fs::write(root.join("..").join(name), "").unwrap();
    }
    let args = format!("--against {base} --head HEAD {flags} --json --exit-code --github-output");
    let expected = oracle(root)
        .env("GITHUB_OUTPUT", "../expected")
        .arg("proof")
        .args(args.split_whitespace())
        .output()
        .unwrap();
    assert_eq!(
        expected.status.code(),
        Some(i32::from(!proven)),
        "{expected:?}"
    );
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
    assert_eq!(actual.status.code(), Some(i32::from(!proven)));
    let github = fs::read_to_string(root.join("../actual")).unwrap();
    assert_eq!(
        github,
        fs::read_to_string(root.join("../expected")).unwrap()
    );
    assert_eq!(
        github,
        format!("proven={proven}\nmatched_commit={matched}\ndiff_count={count}\n")
    );
    assert_eq!(
        squeal_json::parse(&out).unwrap()["proven"].as_bool(),
        Some(proven)
    );
    out
}

fn config_proof(base: &[u8], head: &[u8], proven: bool, count: usize) -> String {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("checkout");
    fs::create_dir(&root).unwrap();
    git(&root, &["init", "-q"]).unwrap();
    for (config, x) in [(base, "before"), (head, "after")] {
        fs::write(root.join("squeal.config.json"), config).unwrap();
        fs::write(root.join("x"), x).unwrap();
        save(&root);
    }
    compare(&root, "--ignore **", proven, count)
}

#[test]
fn committed_config_keeps_non_json_whitespace() {
    for invalid in [
        "{}\u{a0}".as_bytes(),
        "\u{85}{}".as_bytes(),
        "\u{feff}{}".as_bytes(),
        b"{}\xff",
    ] {
        for (base, head) in [(invalid, invalid), (invalid, b"{}"), (b"{}", invalid)] {
            assert!(config_proof(base, head, false, 0).contains("not valid JSON"));
        }
    }
}

#[test]
fn committed_config_replaces_invalid_utf8_in_strings() {
    for config in [b"{\"label\":\"\xff\"}".as_slice(), b"\t {}\r\n"] {
        config_proof(config, config, true, 0);
        for (base, head) in [(config, b"{}".as_slice()), (b"{}", config)] {
            assert!(config_proof(base, head, false, 1).contains("squeal.config.json"));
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
fs.writeFileSync('../two.gz', two);
fs.writeFileSync('../terminated.gz', Buffer.concat([two, Buffer.of(0), z.gzipSync(Buffer.alloc(0))]));"#,
        ])
        .status()
        .unwrap();
    assert!(status.success());
    for name in ["data.txt", "other.txt"] {
        fs::write(root.join(name), "after").unwrap();
    }
    save(&root);
    let one = fs::read(root.join("../out.gz")).unwrap();
    let two = fs::read(root.join("../two.gz")).unwrap();
    let truncated = &two[..two.len() - 1];
    assert_eq!(truncated.last(), Some(&0));
    for input in [
        truncated,
        &[&two[..], &[1]].concat(),
        &[&two[..], &[1, 0]].concat(),
        &[&two[..], b"junk"].concat(),
        &[&two[..], &[0x1f]].concat(),
        &[&two[..], &[0x1f, 0]].concat(),
        &[&two[..], &[0x1f, 0x8b]].concat(),
    ] {
        fs::write(root.join("../in.gz"), input).unwrap();
        let out = compare(&root, "--export ../in.gz", true, 0);
        assert!(out.contains("inputs-only") && out.contains("not a gzipped JSON file"));
    }

    for input in [&two, &[&one[..], &[0, 0]].concat()] {
        fs::write(root.join("../in.gz"), input).unwrap();
        assert_protected(&root, "--export ../in.gz");
    }
    let head = git(&root, &["rev-parse", "HEAD"]).unwrap();
    let base = git(&root, &["rev-parse", "HEAD~"]).unwrap();
    let auto = format!("refs/squeal/{base}");
    for input in [
        [&two[..], &[0, 0]].concat(),
        fs::read(root.join("../terminated.gz")).unwrap(),
        [&two[..], &[0, 1]].concat(),
    ] {
        fs::write(root.join("../in.gz"), &input).unwrap();
        assert_protected(&root, "--export ../in.gz");

        // Both explicit and automatic export refs read the bundle via git cat-file.
        fs::write(root.join("squeal-results.json.gz"), input).unwrap();
        save(&root);
        git(&root, &["branch", "-f", "evidence"]).unwrap();
        git(&root, &["checkout", "-q", &head]).unwrap();
        assert_protected(&root, "--export evidence");
        git(&root, &["update-ref", &auto, "evidence"]).unwrap();
        assert_protected(&root, "");
        git(&root, &["update-ref", "-d", &auto]).unwrap();
    }
}

fn assert_protected(root: &Path, flags: &str) {
    let report = squeal_json::parse(&compare(root, flags, false, 1)).unwrap();
    assert_eq!(report["guardCoverage"], "inputs+export");
    assert_eq!(report["treeDiffPaths"][0], "data.txt");
}

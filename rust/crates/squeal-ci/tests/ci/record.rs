mod parity;
mod signal;
mod tops;
use squeal_ci::{
    endpoints, export,
    parts::read_parts_in,
    record::{run_cli, run_with_exe},
};
use squeal_store::result_set::WHOLE_SETS;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

fn args(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}
#[test]
fn preserve_wrapped_status_even_without_recording() {
    let dir = tempfile::tempdir().unwrap();
    let run = |a: &[&str]| run_cli(&args(a), dir.path());
    for (arg, why) in [
        ("--shard=3/2", "write <i>/<n>"),
        ("--project=demo", "filters a --select"),
        ("--out=", "names no directory"),
    ] {
        let (code, _, err) = run(&[arg, "--", "false"]);
        assert_eq!(code, 2);
        assert!(err.contains(why), "{err}");
    }
    let (code, _, err) = run(&[
        "--select=missing",
        "--shard=1/2",
        "--",
        "sh",
        "-c",
        "exit 31",
    ]);
    assert_eq!(code, 31);
    assert!(err.contains("every spec runs, split by hash for shard 1/2"));
    assert!(err.contains("command runs unchanged"));
    assert_eq!(run(&["--", "squeal_missing_command_xyz"]).0, 127);
}
fn script(dir: &Path, source: &str) -> PathBuf {
    let exe = dir.join("child");
    fs::write(&exe, format!("#!/bin/sh\n{source}\n")).unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    exe
}
#[test]
fn abort_even_with_blocked_pipes() {
    let dir = tempfile::tempdir().unwrap();
    let exe = script(dir.path(), "sleep 30");
    let stop = std::sync::atomic::AtomicBool::new(true);
    let now = std::time::Instant::now();
    assert_eq!(
        endpoints::hash_in_child(&exe, dir.path(), &"x".repeat(200_000).into(), Some(&stop))
            .unwrap_err(),
        "aborted"
    );
    assert!(now.elapsed().as_secs() < 3);
}
// Give libtest a real endpoint-child entry point. The wrapper below removes
// the test harness banner from the private protocol stream.
#[test]
fn endpoint_entry() {
    if std::env::var_os("SQUEAL_CI_ENDPOINT_PIPE").is_some() {
        std::process::exit(endpoints::serve_end());
    }
    assert_eq!(endpoints::serve_end(), 2);
}
fn git(root: &Path, a: &[&str]) {
    let status = Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=squeal",
            "-c",
            "user.email=test@example.com",
        ])
        .args(a)
        .status()
        .unwrap();
    assert!(status.success());
}
mod git_looks;
#[test]
fn record_to_export() {
    let bin = std::env::current_exe().unwrap();
    if std::env::var_os("SQUEAL_TEST_RECORD_SUBPROCESS").is_none() {
        let result = Command::new(bin)
            .args(["--exact", "ci::record::record_to_export", "--nocapture"])
            .env("CI", "true")
            .env("SQUEAL_TEST_SETTLED_MS", "-Infinity")
            .env("SQUEAL_TEST_RECORD_SUBPROCESS", "yes")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    for vitest in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path().canonicalize().unwrap();
        let root = cwd.join("job");
        fs::create_dir(&root).unwrap();
        let exe = script(
            &cwd,
            &format!(
                "\"{}\" --exact ci::record::endpoint_entry --nocapture --quiet | sed -n '/^{{/p'",
                bin.display()
            ),
        );
        let cmd = if vitest {
            let modules = repo.join("node_modules");
            if !modules.join("vitest").exists() {
                continue;
            }
            fs::create_dir(root.join("node_modules")).unwrap();
            std::os::unix::fs::symlink(modules.join("vitest"), root.join("node_modules/vitest"))
                .unwrap();
            fs::write(
                root.join("a.test.mjs"),
                "import {test} from 'vitest'; test('green',()=>{});",
            )
            .unwrap();
            args(&[
                "node",
                modules.join("vitest/vitest.mjs").to_str().unwrap(),
                "run",
                "a.test.mjs",
            ])
        } else {
            fs::write(
                root.join("squeal.config.json"),
                r#"{"nodeTest":[{"name":"node","include":["*.test.mjs"]}]}"#,
            )
            .unwrap();
            fs::write(
                root.join("a.test.mjs"),
                "import test from 'node:test'; test('green',()=>{});",
            )
            .unwrap();
            args(&[
                "sh",
                "-c",
                r#"exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr a.test.mjs"#,
            ])
        };
        fs::write(
            root.join("package.json"),
            r#"{"name":"fixture","private":true,"type":"module"}"#,
        )
        .unwrap();
        git(&root, &["init", "-q"]);
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "fixture"]);
        let mut a = args(&["--shard=1/1", "--out", "../parts", "--"]);
        a.extend(cmd);
        let (code, _, err) = run_with_exe(&a, &root, &exe);
        assert_eq!(code, 0, "{err}");
        assert!(err.contains("wrote 1 part with 1 test file"), "{err}");
        assert!(!err.contains("no endpoint hashes"), "{err}");
        let parts = read_parts_in(&[cwd.join("parts")]).unwrap();
        let part = &parts[0].part;
        assert_eq!(part["header"]["shard"]["labelled"].as_bool(), Some(true));
        assert!(
            part["evidence"]["a.test.mjs"].as_str().is_some(),
            "{part:?}"
        );
        let (code, out, err) = export::run_cli(
            &args(&[
                "--parts",
                "../parts",
                "--out",
                "../out.gz",
                "--with-input-hashes",
            ]),
            &root,
        );
        assert_eq!(code, 0, "{err}\n{part:?}");
        assert!(out.starts_with("Exported 1 test file, 2 results"), "{out}");
        let bundle = squeal_ci::codec::read_bundle(&fs::read(cwd.join("out.gz")).unwrap()).unwrap();
        assert!(bundle.get("carryState").is_some());
        let cli = repo.join("plugins/claude-code/dist/cli/squeal.mjs");
        let oracle = Command::new("node")
            .current_dir(&root)
            .arg("--disable-warning=ExperimentalWarning")
            .arg(cli)
            .args([
                "ci",
                "export",
                "--parts",
                "../parts",
                "--out",
                "../out.gz",
                "--with-input-hashes",
            ])
            .output()
            .unwrap();
        assert_eq!(
            oracle.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&oracle.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&oracle.stdout), out);
        assert_eq!(String::from_utf8_lossy(&oracle.stderr), err);
        let expected =
            squeal_ci::codec::read_bundle(&fs::read(cwd.join("out.gz")).unwrap()).unwrap();
        for field in [
            "testFiles",
            "results",
            "environments",
            "observedStartup",
            "projectDiscovery",
            "carryState",
        ] {
            assert_eq!(
                squeal_json::to_string(&bundle[field]),
                squeal_json::to_string(&expected[field]),
                "{field}"
            );
        }

        assert_eq!(bundle["header"][WHOLE_SETS].as_bool(), Some(true));

        if !vitest {
            let (code, _, why) = squeal_ci::select::run_cli(
                &args(&[
                    "--export",
                    "../out.gz",
                    "--runner",
                    "node-test",
                    "--out",
                    "../plan.json",
                ]),
                &root,
            );
            assert_eq!(code, 0, "{why}");
            let (code, out, err) = export::run_cli(
                &args(&[
                    "--select",
                    "../plan.json",
                    "--carry",
                    "../out.gz",
                    "--out",
                    "../carried.gz",
                ]),
                &root,
            );
            assert_eq!(code, 0, "{why} {err}");
            assert!(out.starts_with("Exported 1 test file, 2 results"), "{err}");
            let carried =
                squeal_ci::codec::read_bundle(&fs::read(cwd.join("carried.gz")).unwrap()).unwrap();
            assert_eq!(carried["header"]["carry"].as_bool(), Some(true));
            assert!(carried["header"].get(WHOLE_SETS).is_none());
            assert_eq!(carried["testFiles"], bundle["testFiles"]);
        }
    }
}

#[test]
fn a_failed_hash_child_is_not_retried_for_end_reads() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    fs::write(
        root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"node","include":["*.test.mjs"]}]}"#,
    )
    .unwrap();
    let exe = script(
        root,
        r#"
        read -r work
        echo called >> calls
        echo '{"error":"could not read input"}'
        sleep 30
    "#,
    );
    let command = args(&[
        "--",
        "node",
        "-e",
        "require('node:fs').readFileSync('squeal.config.json'); process.exitCode = 23",
    ]);
    let (code, _, err) = run_with_exe(&command, root, &exe);
    assert_eq!(code, 23, "{err}");
    assert_eq!(
        fs::read_to_string(root.join("calls")).unwrap(),
        "called\n",
        "{err}"
    );
}

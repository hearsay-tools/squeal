use super::{python, tree, write};
use squeal_hosts::pytest::{
    Project,
    environment::read_environment,
    run::{Outcome, RunOptions, run_pytest},
};
use std::{fs, path::Path, process::Command};

fn copy_fixture(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if matches!(
            name.to_str(),
            Some(".venv" | ".pytest_cache" | "__pycache__")
        ) {
            continue;
        }
        let to = target.join(name);
        if entry.file_type().unwrap().is_dir() {
            copy_fixture(&entry.path(), &to);
        } else if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

// Setup only. No package download, no sync in the checkout, no inherited PATH
// in the actual pytest process. Use a fresh venv even for an installed pytest:
// putting a system bin directory on PATH could also make node resolvable.
pub(super) fn install(root: &Path) -> bool {
    let py = python();
    let system = Command::new(&py)
        .args([
            "-c",
            "import pathlib,pytest;print(pathlib.Path(pytest.__file__).parent.parent)",
        ])
        .output()
        .unwrap();
    let status = Command::new(&py)
        .args(["-m", "venv", "--without-pip"])
        .arg(root.join(".venv"))
        .status()
        .unwrap();
    assert!(status.success());
    let bin = root.join(".venv/bin/python");
    if system.status.success() {
        let site = Command::new(&bin)
            .args([
                "-c",
                "import sysconfig;print(sysconfig.get_path('purelib'))",
            ])
            .output()
            .unwrap();
        let site = String::from_utf8(site.stdout).unwrap();
        let src = String::from_utf8(system.stdout).unwrap();
        let packages = Path::new(site.trim());
        std::os::unix::fs::symlink(
            Path::new(src.trim()).join("pytest"),
            packages.join("pytest"),
        )
        .unwrap();
        write(packages, "system.pth", &src);
        return true;
    }
    let result = Command::new("uv")
        .current_dir(root)
        .args([
            "pip",
            "install",
            "--offline",
            "--no-python-downloads",
            "--python",
        ])
        .arg(bin)
        .arg("pytest")
        .env_remove("VIRTUAL_ENV")
        .output();
    match result {
        Ok(output) if output.status.success() => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Ok(output) => {
            let msg = String::from_utf8_lossy(&output.stderr);
            assert!(
                msg.contains("cache") || msg.contains("offline"),
                "uv pip: {msg}"
            );
            eprintln!("{msg}");
            false
        }
        Err(e) => panic!("uv pip: {e}"),
    }
}

#[test]
fn real_pytest_on_small_fixture_without_node() {
    let (_dir, w) = tree();
    let root = w.root();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../test/fixtures/pytest/small");
    copy_fixture(&source, root);
    if !install(root) {
        eprintln!("skipped: neither installed pytest nor offline uv pytest available");
        return;
    }
    write(
        root,
        "outcomes/conftest.py",
        "import shutil\nassert shutil.which('node') is None\n",
    );
    let project = Project {
        name: "small".into(),
        env: [("PYTHONPATH".into(), "src:packages/other/src".into())].into(),
        ..Default::default()
    };
    let env = read_environment(&w, &project).unwrap();
    eprintln!("live pytest {} on fixture copy", env.version);
    let files = [
        "outcomes/test_pass.py",
        "outcomes/test_fail.py",
        "outcomes/test_spawn_tool.py",
        "outcomes/test_collection_error.py",
        "outcomes/test_phases.py",
    ]
    .map(str::to_owned);
    let mut opts = RunOptions::default();
    opts.pool.timeout_ms = Some(30000);
    let run = run_pytest(&env, &files, &opts).unwrap();
    assert!(run.failure.is_none(), "{run:?}");
    assert_eq!(run.completed.len(), 5, "{run:?}");
    let a = &run.completed[0];
    assert_eq!(a.results[0].outcome, Outcome::Pass);
    assert!(
        a.observed
            .as_ref()
            .unwrap()
            .paths
            .contains(&"src/app/helpers.py".into())
    );
    assert!(run.completed[1].results[1].failure.is_some());
    assert_eq!(
        run.completed[2].observed.as_ref().unwrap().direct,
        ["outcomes/tool.py"]
    );
    assert!(run.completed[3].file_error.is_some());
    assert_eq!(
        run.completed[4]
            .results
            .iter()
            .map(|r| &r.outcome)
            .collect::<Vec<_>>(),
        [
            &Outcome::Fail,
            &Outcome::Fail,
            &Outcome::Skip,
            &Outcome::Skip,
            &Outcome::Pass,
            &Outcome::Fail
        ]
    );
    let path = &files[1];
    write(
        root,
        path,
        &fs::read_to_string(root.join(path))
            .unwrap()
            .replace("1 == 2", "1 == 1"),
    );
    opts.checks.insert(path.clone(), vec!["test_fails".into()]);
    let run = run_pytest(&env, &files[1..2], &opts).unwrap();
    let file = &run.completed[0];
    assert_eq!(file.results.len(), 1);
    assert_eq!(file.results[0].outcome, Outcome::Pass);
    assert_eq!(file.focused.as_ref().unwrap().collected, Some(2));
    assert!(file.observed.is_none());
}

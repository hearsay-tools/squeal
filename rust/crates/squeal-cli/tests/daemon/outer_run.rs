//! 032-990: a test of one repository starts Squeal in another one. That run's
//! end ends every process with its mark, and the daemon here lives on, so none
//! of its processes may have the mark.
use super::*;

const MARK: &str = "SQUEAL_DAEMON_CHILD=native-1-1-0123456789abcdef:node-test#outer";

/// The command lines of what carries the mark.
fn marked() -> Vec<String> {
    let mut found = vec![];
    for entry in fs::read_dir("/proc").unwrap().flatten() {
        let env = fs::read(entry.path().join("environ")).unwrap_or_default();
        if env.split(|b| *b == 0).any(|v| v == MARK.as_bytes()) {
            let line = fs::read(entry.path().join("cmdline")).unwrap_or_default();
            found.push(String::from_utf8_lossy(&line).replace('\0', " "));
        }
    }
    found
}

#[test]
fn a_daemon_that_a_test_started_does_not_belong_to_its_run() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    // Its own runs still have a mark, of its own daemon.
    let kept = repo.runtime.join("kept");
    let body = format!(
        "import test from 'node:test'; import fs from 'node:fs'; test('pass', () => fs.writeFileSync({:?}, process.env.SQUEAL_DAEMON_CHILD ?? ''));",
        kept.to_str().unwrap()
    );
    fs::write(repo.root.join("x.test.mjs"), body).unwrap();
    let (name, value) = MARK.split_once('=').unwrap();
    let start = repo.cli().arg("start").env(name, value).output().unwrap();
    assert!(start.status.success(), "{start:?}");
    let mut seen = marked();
    let run = repo
        .cli()
        .args(["status", "--wait", "20000", "x.test.mjs"])
        .env(name, value)
        .output()
        .unwrap();
    seen.extend(marked());
    let own = fs::read_to_string(&kept).unwrap_or_default();
    assert!(
        own.starts_with("native-") && own != value,
        "{own:?} {run:?}"
    );
    assert_eq!(seen, Vec::<String>::new());
}

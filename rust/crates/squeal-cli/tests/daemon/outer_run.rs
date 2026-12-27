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

/// The hosts that a daemon keeps for this repository.
fn hosts(repo: &Repo) -> Vec<String> {
    let mut found = vec![];
    for entry in fs::read_dir("/proc").unwrap().flatten() {
        let line = fs::read(entry.path().join("cmdline")).unwrap_or_default();
        let args: Vec<_> = line.split(|b| *b == 0).collect();
        if args.contains(&&b"runner-host"[..])
            && args.contains(&repo.root.as_os_str().as_encoded_bytes())
        {
            found.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    found
}

/// 032-1010: that run's recorders write into its folder, which goes away with it.
#[test]
fn a_daemon_that_a_test_started_outlives_the_recorders_of_its_run() {
    let (outer, repo) = (Repo::new(), Repo::new());
    seed(&outer.root, &outer.runtime);
    seed(&repo.root, &repo.runtime);
    let home = repo.runtime.to_str().unwrap();
    let body = format!(
        "import test from 'node:test'; import {{ execFileSync }} from 'node:child_process';
        const env = {{ ...process.env, HOME: {home:?}, TMPDIR: {home:?}, XDG_RUNTIME_DIR: {home:?} }};
        test('starts', () => {{ execFileSync({:?}, ['start'], {{ cwd: {:?}, env }}); }});",
        env!("CARGO_BIN_EXE_squeal"),
        repo.root.to_str().unwrap(),
    );
    fs::write(outer.root.join("x.test.mjs"), body).unwrap();
    let status = |repo: &Repo| {
        let args = ["status", "--wait", "20000", "x.test.mjs"];
        let out = repo.cli().args(args).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    };
    assert!(outer.cli().arg("start").status().unwrap().success());
    let run = status(&outer);
    assert_eq!(run.0, Some(0), "{}", run.1);
    let first = status(&repo);
    assert_eq!(first.0, Some(0), "{}", first.1);
    outer.shutdown();
    fs::remove_dir_all(outer.root.join(".git/squeal")).unwrap();
    for pid in hosts(&repo) {
        assert!(Command::new("kill").arg(&pid).status().unwrap().success());
    }
    // A host that is still ending can be asked once more and answers nothing.
    let began = std::time::Instant::now();
    while !hosts(&repo).is_empty() {
        assert!(began.elapsed().as_secs() < 10, "{:?}", hosts(&repo));
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // The client of a host waits 200 ms for its last output before it counts as gone (032-1027).
    std::thread::sleep(std::time::Duration::from_secs(1));
    let fails = "import test from 'node:test'; test('fails', () => { throw new Error('later'); });";
    fs::write(repo.root.join("x.test.mjs"), fails).unwrap();
    let later = status(&repo);
    assert!(later.1.contains("x.test.mjs > fails"), "{later:?}");
}

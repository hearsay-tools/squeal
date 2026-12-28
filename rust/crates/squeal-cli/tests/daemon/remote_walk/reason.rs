//! 032-1091: a walk that finds no pool. The daemon goes on, so the request that woke the remote
//! hears why at once, and not that the daemon ended.
use super::*;

const RUN: [&str; 5] = ["run", "tests", "x.test.mjs", "--wait", "20000"];
const WHY: &str = "ssh: connect to host <host> port 22: Connection refused";

fn log(repo: &Repo) -> String {
    let logs = repo.root.join(".git/squeal/logs");
    let read = |e: io::Result<fs::DirEntry>| fs::read_to_string(e.unwrap().path()).unwrap();
    fs::read_dir(logs).unwrap().map(read).collect()
}

#[test]
fn a_run_hears_why_no_pool_is_free() {
    for when_full in ["not-run", "wait"] {
        let (repo, gate, _path) = start_with(when_full);
        fs::write(repo.runtime.join("refuse"), "").unwrap();
        gate.open();
        let run = bounded(&repo, &RUN, Duration::from_secs(25));
        let text = format!("{}{}", run.stdout, run.stderr);
        assert_eq!(run.code, Some(3), "{text}");
        assert!(run.took < Duration::from_secs(10), "{:?}: {text}", run.took);
        assert!(text.contains("box unreachable ("), "{text}");
        assert!(text.contains(WHY), "{text}");
        assert!(!text.contains("none served it"), "{text}");
        let log = log(&repo);
        assert_eq!(
            log.matches("remote pool box unreachable (").count(),
            1,
            "{log}"
        );
        assert!(log.contains(WHY), "{log}");
        assert!(!log.contains("guest.example.org"), "{log}");
        assert_eq!(runs(&repo), 0);

        // The pool rests now. Neither that nor `status` hides what it rests for.
        let status = bounded(&repo, &["status"], Duration::from_secs(5)).stdout;
        let unlisted = status.lines().find(|l| l.starts_with("tests not listed: "));
        assert!(unlisted.is_some_and(|l| l.contains(WHY)), "{status}");
        let again = bounded(&repo, &RUN, Duration::from_secs(25)).stdout;
        assert!(again.contains(WHY), "{again}");
        assert!(again.contains("tried less than a minute ago"), "{again}");
    }
}

/// The owner answers while the walk goes on, as with `whenFull: "wait"` (032-431).
#[test]
fn a_run_leaves_the_owner_answering_when_no_pool_would_wait() {
    let (repo, gate, _path) = start_with("not-run");
    let asked = bounded(
        &repo,
        &["run", "tests", "x.test.mjs", "--wait", "1500"],
        Duration::from_secs(10),
    );
    held(&repo);
    assert_eq!(asked.code, Some(3), "{} {}", asked.stdout, asked.stderr);
    assert!(asked.took < Duration::from_secs(5), "{:?}", asked.took);
    owner_status(&repo, &repo.root, Duration::from_secs(3)).unwrap();
    gate.open();
    let pass = bounded(&repo, &RUN, Duration::from_secs(25));
    assert_eq!(pass.code, Some(0), "{} {}", pass.stdout, pass.stderr);
    assert_eq!(runs(&repo), 1);
}

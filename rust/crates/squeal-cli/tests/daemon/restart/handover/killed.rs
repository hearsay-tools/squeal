//! 032-453 (397 S5, first case; 011 C4, 032 D15): a daemon killed with
//! SIGKILL (no stop, no handover, no fence) while it runs a claimed test.
//! Its durable `running` row alone carries the work: the next explicit
//! start runs it once at the same key and ends the row, a second start runs
//! nothing more, and the unrelated `y.test.mjs` stays idle.
use super::super::{ORIGINAL, Repo, register, repo, runs, saved, serving};
use super::{evidence, failed, row, running, start, wait_failed};
use std::{
    fs,
    process::Command,
    thread,
    time::{Duration, Instant},
};

/// The daemon serving this repository, from `/proc`.
pub(in super::super) fn daemon(repo: &Repo) -> u32 {
    let git = repo.root.join(".git");
    let git = git.to_str().unwrap();
    let mut found = vec![];
    for entry in fs::read_dir("/proc").unwrap().flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|p| p.parse().ok()) else {
            continue;
        };
        let Ok(cmdline) = fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let args: Vec<_> = cmdline
            .split(|b| *b == 0)
            .map(String::from_utf8_lossy)
            .collect();
        if args.iter().any(|a| a.starts_with("--serve-live")) && args.iter().any(|a| a == git) {
            found.push(pid);
        }
    }
    assert_eq!(found.len(), 1, "daemons {found:?}");
    found[0]
}

/// `pid`'s (state, start time) from `/proc/<pid>/stat`, `None` once gone.
/// procfs reports size 0 for `cmdline` even for a live process, so its
/// length proves nothing; the state letter and start time do.
fn stat(pid: u32) -> Option<(char, String)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name may hold spaces or ')': fields follow the last ')'.
    let rest = &stat[stat.rfind(')')? + 2..];
    let fields: Vec<_> = rest.split_whitespace().collect();
    Some((fields[0].chars().next()?, fields.get(19)?.to_string()))
}

/// SIGKILL: no handover, no fence, no stop mark. Returns once that process
/// has exited: gone, a zombie, or its pid reused by another start time.
pub(in super::super) fn kill(repo: &Repo) {
    let pid = daemon(repo);
    let (state, started) = stat(pid).expect("a live daemon");
    assert!(!matches!(state, 'Z' | 'X'), "daemon {pid} already {state}");
    let killed = Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    let by = Instant::now() + Duration::from_secs(10);
    while let Some((state, at)) = stat(pid)
        && at == started
        && !matches!(state, 'Z' | 'X')
    {
        assert!(
            Instant::now() < by,
            "daemon {pid} outlived SIGKILL: {state}"
        );
        thread::sleep(Duration::from_millis(20));
    }
    assert!(!serving(repo));
}

/// The killed daemon's claim is `running` at its key, owed to the next
/// start, which runs it once and ends it. A second start runs nothing.
#[test]
fn a_killed_daemons_running_claim_runs_once_at_the_next_start() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    let key = running(&repo);
    kill(&repo);
    let at_kill = evidence(&repo);
    eprintln!("453 at kill: {at_kill}");
    assert_eq!(
        row(&repo, "x.test.mjs"),
        Some((Some(key.clone()), Some("running".into()))),
        "{at_kill}"
    );
    let ran = runs(&repo, ".test.mjs");
    thread::sleep(Duration::from_secs(2));
    assert_eq!(runs(&repo, ".test.mjs"), ran, "{}", evidence(&repo));
    assert_eq!(failed(&repo), 0, "{}", evidence(&repo));

    start(&repo);
    wait_failed(&repo, 1);
    thread::sleep(Duration::from_secs(2));
    let after = evidence(&repo);
    eprintln!("453 after start: {after}");
    assert_eq!(failed(&repo), 1, "{after}");
    assert_eq!(
        row(&repo, "x.test.mjs"),
        Some((Some(key.clone()), None)),
        "{after}"
    );
    assert!(runs(&repo, "y.test.mjs").is_empty(), "{after}");

    // An orderly restart owes nothing more: no second run at the key.
    let ran = runs(&repo, "x.test.mjs");
    super::super::stop(&repo, &[]);
    start(&repo);
    thread::sleep(Duration::from_secs(4));
    let later = evidence(&repo);
    eprintln!("453 after restart: {later}");
    assert_eq!(runs(&repo, "x.test.mjs"), ran, "{later}");
    assert_eq!(failed(&repo), 1, "{later}");
    assert_eq!(row(&repo, "x.test.mjs"), Some((Some(key), None)), "{later}");
    assert!(runs(&repo, "y.test.mjs").is_empty(), "{later}");
}

/// 032-1041: the run that the stop left fails, and the daemon is killed while
/// the file runs once more to confirm that. The next start runs it again, and
/// the file is not queued after it.
#[test]
fn a_kill_during_the_confirming_run_of_owed_work_leaves_nothing_queued() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    let key = running(&repo);
    super::super::stop(&repo, &[]);
    let queued = Some((Some(key.clone()), Some("queued".into())));
    assert_eq!(row(&repo, "x.test.mjs"), queued, "{}", evidence(&repo));
    let ran = runs(&repo, "x.test.mjs").len();

    start(&repo);
    wait_failed(&repo, 1);
    let looks = || -> i64 {
        let sql = "SELECT count(*) FROM meta,json_each(meta.value) WHERE meta.key LIKE 'reruns:%'
            AND json_extract(json_each.value,'$.pending')";
        super::db(&repo).query_row(sql, [], |r| r.get(0)).unwrap()
    };
    assert_eq!(looks(), 1, "{}", evidence(&repo));
    // It takes 6 s from here.
    thread::sleep(Duration::from_secs(2));
    kill(&repo);
    let at_kill = evidence(&repo);
    assert_eq!(
        (looks(), runs(&repo, "x.test.mjs").len()),
        (1, ran + 1),
        "{at_kill}"
    );

    start(&repo);
    let by = Instant::now() + Duration::from_secs(45);
    while looks() > 0 && Instant::now() < by {
        thread::sleep(Duration::from_millis(50));
    }
    thread::sleep(Duration::from_secs(1));
    let after = evidence(&repo);
    assert_eq!(
        (looks(), runs(&repo, "x.test.mjs").len()),
        (0, ran + 2),
        "{after}"
    );
    assert_eq!(failed(&repo), 1, "{after}");
    assert_eq!(row(&repo, "x.test.mjs"), Some((Some(key), None)), "{after}");
}

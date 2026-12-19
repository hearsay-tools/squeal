use super::{Repo, term, wait};
use std::{fs, process::Stdio, time::Duration};

#[test]
fn absent_daemon_obeys_when_lost_and_policy_without_starting_ssh() {
    let repo = Repo::seeded();
    let run = || repo.cli().args(["exec", "touch", "ran"]).output().unwrap();
    repo.remote("not-run");
    let out = run();
    assert_eq!(out.status.code(), Some(125));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("no Squeal daemon serves this worktree")
            && err.contains("squeal hold -- touch ran"),
        "{err}"
    );
    assert!(repo.entries().is_empty() && !repo.root.join("ran").exists());
    repo.remote("local");
    let out = run();
    assert!(out.status.success() && repo.root.join("ran").exists());
    assert!(String::from_utf8_lossy(&out.stderr).contains("here (not on the remote: no Squeal daemon serves this worktree) with host permit 1 of 1"),"{out:?}");
    repo.remote("not-run");
    fs::write(
        repo.root.join("squeal.config.json"),
        r#"{"remote":{"allowed":false}}"#,
    )
    .unwrap();
    let out = run();
    assert!(
        out.status.success()
            && String::from_utf8_lossy(&out.stderr).contains("remote.allowed: false"),
        "{out:?}"
    );
    assert!(repo.entries().is_empty() && !repo.home.join("ssh.log").exists());
}

#[test]
fn busy_writer_delays_start_and_refused_entry_never_runs() {
    let repo = Repo::seeded();
    let db = repo.db();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut cli = repo
        .cli()
        .args(["hold", "touch", "first"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(cli.try_wait().unwrap().is_none() && !repo.root.join("first").exists());
    db.execute_batch("ROLLBACK").unwrap();
    assert!(cli.wait().unwrap().success() && repo.root.join("first").exists());
    db.execute_batch("CREATE TRIGGER reject_meta BEFORE INSERT ON meta BEGIN SELECT RAISE(ABORT,'write rejected'); END").unwrap();
    let out = repo
        .cli()
        .args(["hold", "touch", "second"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(125), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("its Squeal store could not be written (write rejected)")
    );
    assert!(!repo.root.join("second").exists());
    assert!(repo.entries().is_empty() && repo.marks().is_empty());
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn spawn_errors_and_child_signals_release_both_resources() {
    let repo = Repo::seeded();
    for (args, code) in [
        (vec!["./missing"], 127),
        (vec!["./x.test.mjs"], 126),
        (vec!["sh", "-c", "kill -TERM $$"], 143),
    ] {
        let out = repo.cli().arg("exec").args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        assert!(repo.entries().is_empty() && repo.marks().is_empty());
    }
}

#[test]
fn daemon_starts_held_and_prunes_a_dead_wrapper_only_once_its_child_exits() {
    let mut repo = Repo::seeded();
    let mut cmd = repo
        .cli()
        .args(["hold", "sleep", "20"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait(|| repo.marks().len() == 1);
    repo.start();
    wait(|| {
        repo.observation()
            .is_some_and(|o| o["held"].as_bool() == Some(true))
    });
    if cfg!(target_os = "linux") {
        let pid = repo.entries()[0]["child"]["pid"].as_i64().unwrap() as u32;
        cmd.kill().unwrap();
        cmd.wait().unwrap();
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(repo.entries().len(), 1);
        term(pid);
    } else {
        term(cmd.id());
        cmd.wait().unwrap();
    }
    wait(|| {
        repo.entries().is_empty()
            && repo
                .observation()
                .is_some_and(|o| o["held"].as_bool() == Some(false))
    });
}

#[test]
fn a_stuck_start_gate_reports_the_wait_and_a_signal_does_not_run_the_command() {
    let repo = Repo::seeded();
    let db = rusqlite::Connection::open(repo.home.join("squeal/pool.exec-gate.lock")).unwrap();
    db.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let cmd = repo
        .cli()
        .args(["hold", "touch", "ran"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait(|| repo.marks().iter().any(|m| m["grant"] == 0));
    term(cmd.id());
    let out = cmd.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(143));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("waiting for a host permit"),
        "{out:?}"
    );
    assert!(!repo.root.join("ran").exists());
    assert!(repo.entries().is_empty() && repo.marks().is_empty());
}

#[test]
fn refusal_shows_recorded_outage_and_does_not_retry_over_ssh() {
    let repo = Repo::seeded();
    repo.remote("not-run");
    let wt = squeal_store::layout::worktree_id_for(&repo.root).unwrap();
    let db = repo.db();
    db.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
        [
            format!("remote-summary:{wt}"),
            "command cmd:fake: unreachable (the host ended); planning remote".into(),
        ],
    )
    .unwrap();
    db.execute("INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",[format!("notes.{wt}"),r#"[{"topic":"remote-lane:1","at":1,"revision":1,"text":"remote cmd:fake unreachable since ISO (the host ended); 3 files not run"}]"#.into()]).unwrap();
    let out = repo.cli().args(["exec", "true"]).output().unwrap();
    assert_eq!(out.status.code(), Some(125));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains(
            "Last recorded outage: remote cmd:fake unreachable since ISO (the host ended)"
        ),
        "{out:?}"
    );
    assert!(!repo.home.join("ssh.log").exists());
}

#[test]
fn corrupt_store_is_not_repaired_or_treated_as_a_rejected_write() {
    let repo = Repo::new();
    let path = repo.root.join(".git/squeal/store.sqlite");
    fs::create_dir(path.parent().unwrap()).unwrap();
    fs::write(&path, "broken database").unwrap();
    let out = repo
        .cli()
        .args(["hold", "sh", "-c", "exit 6"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(6), "{out:?}");
    assert_eq!(
        out.stderr,
        b"squeal: nothing is on hold: its Squeal store could not be opened (corrupt)\n"
    );
    assert_eq!(fs::read(path).unwrap(), b"broken database");
}

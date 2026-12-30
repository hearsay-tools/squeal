// Independent reviewer probe. Append to tests/journal/growth/first.rs on probe branch only.
// This uses real JS runner-hosts and real Journal writers. Parent SIGKILLs the
// child process; dropping Journal is deliberately not used as a kill substitute.
// Every diagnostic DB read occurs in a short separate Python process.
fn independent_rows(repo: &Repo, id: &str) -> (usize, i64) {
    let db = repo.scratch.database(squeal_store::StoreKind::Main).unwrap();
    let script = r#"import sqlite3,sys
with sqlite3.connect('file:'+sys.argv[1]+'?mode=ro', uri=True, timeout=5) as db:
 row=db.execute('SELECT count(*),(SELECT CAST(value AS INTEGER) FROM meta WHERE key=?) FROM test_file_keys WHERE worktree_id=?',('refined.'+sys.argv[2],sys.argv[2])).fetchone()
 print(row[0], row[1] if row[1] is not None else -999)
"#;
    let out = std::process::Command::new("python3").arg("-c").arg(script).arg(db).arg(id).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let raw = String::from_utf8(out.stdout).unwrap();
    let mut nums = raw.split_whitespace();
    (nums.next().unwrap().parse().unwrap(), nums.next().unwrap().parse().unwrap())
}

fn independent_start(root: &std::path::Path, owner: &str) -> (squeal_daemon::writer::Writers, Journal) {
    use std::{collections::BTreeMap, ffi::OsString, path::PathBuf};
    let scratch = squeal_daemon::scratch::Scratch::initialize(root).unwrap();
    let writers = squeal_daemon::writer::Writers::open(&scratch).unwrap();
    let temp = root.parent().unwrap().join(owner);
    fs::create_dir(&temp).unwrap();
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let vars: BTreeMap<OsString, OsString> = [
        ("PATH".into(), squeal_worktree::path_first(&node, None).unwrap()),
        ("GIT_NO_REPLACE_OBJECTS".into(), "1".into()),
    ].into();
    let env = squeal_worktree::WorktreeEnv::new(root.into(), temp, root.parent().unwrap().into(), "/usr/bin/git".into(), Some(node), vars).unwrap();
    let mut reg = squeal_engine::assembly::Registration::new(env,
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../plugins/claude-code/dist/cli/squeal.mjs").into(), owner.into());
    reg.whole_listing = 5;
    reg.long_listing = 0;
    reg.git_timeout = Duration::from_secs(20);
    let writer = writers.writer(squeal_store::StoreKind::Main);
    let mut j = Journal::start(&scratch, &writer, reg, 0, 100).unwrap();
    j.engine_mut().hold_until(Some(u64::MAX));
    (writers, j)
}

fn independent_reach(j: &mut Journal, writers: &squeal_daemon::writer::Writers, stage: &str) {
    match stage {
        "first-part" => { drive(j, |j| j.engine().discovered_closures() > 0 && !j.engine().control().ready); }
        "end-fence" => { drive(j, |j| matches!(j.engine().pending(), Some((_, Write::Revision(_))))); }
        "later-part" | "inventory" | "commit" => {
            drive(j, |j| matches!(j.engine().pending(), Some((_, Write::Inventory(_)))));
            assert!(j.engine().partial_inventory(), "first publication must be partial");
            commit(j);
            if stage == "later-part" {
                drive(j, |j| j.engine().discovered_closures() > 4 && !j.engine().control().ready);
            } else {
                drive(j, |j| matches!(j.engine().pending(), Some((_, Write::Inventory(_)))));
                assert!(!j.engine().partial_inventory(), "second publication must be whole");
                if stage == "commit" {
                    assert!(matches!(j.poll(1000).unwrap(), squeal_daemon::journal::Progress::Pending));
                    let writer = writers.writer(squeal_store::StoreKind::Main);
                    squeal_daemon::journal::fence(&writer, j.engine().worktree()).unwrap();
                    // Writer has committed, engine has deliberately not read its ack.
                    assert!(j.engine().pending().is_some());
                }
            }
        }
        _ => panic!("unknown probe stage"),
    }
}

#[test]
#[ignore = "reviewer probe requires paired Node executables"]
fn independent_interruption_kill_matrix() {
    // Parent process owns cleanup. A killed child never owns the TempDir.
    if let Ok(root) = std::env::var("REVIEW1165_ROOT") {
        let root = std::path::Path::new(&root);
        let stage = std::env::var("REVIEW1165_STAGE").unwrap();
        let repeats: usize = std::env::var("REVIEW1165_REPEATS").unwrap().parse().unwrap();
        let (writers, mut j) = independent_start(root, "killed-owner");
        drive(&mut j, |j| j.engine().control().ready);
        for n in 1..=4 { fs::write(root.join(format!("{n}.test.mjs")), format!("{PASS}\n// initial")).unwrap(); }
        assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
        commit(&mut j);
        for interruption in 0..=repeats {
            independent_reach(&mut j, &writers, &stage);
            eprintln!("REACHED stage={stage} interruption={interruption} closures={} partial={} pending={} revision={}", j.engine().discovered_closures(), j.engine().partial_inventory(), j.engine().pending().is_some(), j.engine().ledger().number());
            if interruption == repeats { break; }
            // An ordinary save at the precise reached boundary. Same file so
            // first-part eligibility persists through the repeated interruption.
            fs::write(root.join("1.test.mjs"), format!("{PASS}\n// interrupted {interruption}")).unwrap();
            if j.engine().pending().is_some() { commit(&mut j); }
            j.engine_mut().reconcile();
            drive(&mut j, |j| matches!(j.engine().pending(), Some((_, Write::Revision(_)))));
            commit(&mut j);
        }
        let hosts: Vec<_> = j.engine().status_view().hosts().collect();
        let marker = format!("{}\n{}", j.engine().discovered_closures(), hosts.iter().map(ToString::to_string).collect::<Vec<_>>().join(" "));
        fs::write(root.parent().unwrap().join("kill-ready"), marker).unwrap();
        loop { thread::sleep(Duration::from_millis(10)); }
    }
    let executable = std::env::current_exe().unwrap();
    for stage in ["first-part", "later-part", "end-fence", "inventory", "commit"] {
        for repeats in [1, 2] {
            if std::env::var("PROBE_STAGE").is_ok_and(|s| s != stage) || std::env::var("PROBE_REPEATS").is_ok_and(|s| s != repeats.to_string()) { continue; }
            let repo = repo();
            let marker = repo.root.parent().unwrap().join("kill-ready");
            let mut child = std::process::Command::new(&executable)
                .args(["journal::growth::first::independent_interruption_kill_matrix", "--ignored", "--exact", "--nocapture"])
                .env("REVIEW1165_ROOT", &repo.root).env("REVIEW1165_STAGE", stage)
                .env("REVIEW1165_REPEATS", repeats.to_string()).spawn().unwrap();
            let start = Instant::now();
            while !marker.exists() {
                if let Some(exit) = child.try_wait().unwrap() { panic!("child failed before checkpoint: {stage}/{repeats} {exit}"); }
                if start.elapsed() > Duration::from_secs(45) { child.kill().unwrap(); child.wait().unwrap(); panic!("checkpoint not reached {stage}/{repeats}"); }
                thread::sleep(Duration::from_millis(10));
            }
            child.kill().unwrap();
            let exit = child.wait().unwrap();
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(exit.signal(), Some(9));
            // Runner hosts have process groups of their own. End only the
            // child-owned groups named at the checkpoint, even if EOF would
            // make them exit on their own. No orphan host survives cleanup.
            let marker_text = fs::read_to_string(&marker).unwrap();
            for pid in marker_text.lines().nth(1).unwrap_or("").split_whitespace() {
                let pid: i64 = pid.parse().unwrap();
                assert!(pid > 1);
                let _ = std::process::Command::new("/bin/kill").args(["-KILL", "--", &format!("-{pid}")]).status();
            }
            let mut reg = repo.registration(&repo.root, "restarted-owner");
            reg.whole_listing = 5;
            reg.long_listing = 0;
            let mut j = Journal::start(&repo.scratch, &repo.writer, reg, 0, 100).unwrap();
            j.engine_mut().hold_until(Some(u64::MAX));
            drive(&mut j, |j| j.engine().control().ready);
            let id = j.engine().worktree().to_owned();
            let (rows, refined) = independent_rows(&repo, &id);
            assert_eq!(rows, FILES, "restart {stage}/{repeats}");
            assert_eq!(refined, j.engine().ledger().number());
            fs::remove_file(repo.root.join("11.test.mjs")).unwrap();
            j.engine_mut().reconcile();
            let before = j.engine().ledger().number();
            drive(&mut j, |j| j.engine().ledger().number() > before && j.engine().control().ready);
            let (after_delete, refined) = independent_rows(&repo, &id);
            assert_eq!(after_delete, FILES - 1, "delete {stage}/{repeats}");
            assert_eq!(refined, j.engine().ledger().number());
            eprintln!("KILL-RESULT stage={stage} interruptions={repeats} signal=9 rows={rows} after_delete={after_delete}");
            j.retire().unwrap();
            repo.close().unwrap();
        }
    }
}

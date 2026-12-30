//! 032-1151. Look at the committed revision before the next inventory can
//! restore keys. Only notes written after the first inventory are in question.
use super::*;
use crate::{
    inventory::{Delta, replay::Additions},
    journal::queue::Request,
    writer::{self, Effect, Job, Priority},
};
use faults::fixture::{
    journal::{PASS, Repo, commit, drive, ready},
    owners, settings,
};
use squeal_json::{array, object};
use squeal_store::StoreKind;
use std::fs;

fn start() -> (Journal, Repo) {
    let repo = Repo::live(PASS, true);
    let config = repo.root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap().replacen(
        '{',
        r#"{"inputs":{"absent.test.mjs":["tracked"]},"#,
        1,
    );
    fs::write(config, text).unwrap();
    let modules = repo.root.join("node_modules");
    fs::create_dir(modules.join("p")).unwrap();
    fs::write(modules.join("p/index.js"), "module.exports = 1;").unwrap();
    fs::write(
        modules.join("p/package.json"),
        r#"{"name":"p","version":"1.0.0","main":"index.js"}"#,
    )
    .unwrap();
    fs::write(
        modules.join(".package-lock.json"),
        r#"{"lockfileVersion":3,"packages":{"node_modules/p":{"version":"1.0.0"}}}"#,
    )
    .unwrap();
    for i in 1..8 {
        fs::write(
            repo.root.join(format!("{i}.test.mjs")),
            format!("import 'p'; {PASS}"),
        )
        .unwrap();
    }
    let mut j = repo.start("owner");
    drive(&mut j, |j| {
        j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
    });
    assert_eq!(j.engine().status().files.len(), 8);
    let pool = owners(&repo).0;
    let temp = Arc::new(Temp::create(&pool.temp_parent).unwrap());
    let (_, mail) = Handle::channel(&temp, &settings(&repo.root), Instant::now()).unwrap();
    let owner = Owner {
        pool,
        id: j.engine().worktree().to_owned(),
        temp,
        mail,
    };
    config::Notes::default().tick(&owner, j.engine()).unwrap();
    let job = notes::add(&owner.id, "another note", None, None, None).unwrap();
    Request::new(job).wait(&repo.writer).unwrap();
    let raw = repo
        .read(|tx| notes::read(tx, &notes::key(&owner.id)))
        .unwrap();
    assert!(raw.contains("absent.test.mjs") && raw.contains("another note"));
    (j, repo)
}

fn edit(mut j: Journal, repo: &Repo, kept: i64) {
    fs::write(repo.root.join("x.test.mjs"), format!("{PASS}// edited")).unwrap();
    assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    assert_eq!(j.engine().pending_withdrawal().unwrap().len(), 1);
    commit(&mut j);
    let counts = repo.read(|tx| {
        tx.query_row(
            "SELECT count(key), (SELECT count(*) FROM known_states s JOIN checks c
         ON c.id=s.check_id WHERE validity='current' AND c.kind='file') FROM test_file_keys",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
        )
    });
    assert_eq!(counts, (kept, kept));
    j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn after_startup_notes_the_first_edit_only_withdraws_its_file() {
    let (j, repo) = start();
    edit(j, &repo, 7);
}

#[test]
#[ignore = "requires paired Node executables"]
fn new_observations_after_notes_still_veto_the_subset() {
    let (j, repo) = start();
    // Publish a new observation before the engine has seen the new stamp.
    let job = Job::journal("publisher", Priority::Reconcile, |tx, _| {
        let report = object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"app","path"=>"1.test.mjs"},"paths"=>array!["tracked"]}]};
        let delta = Delta::new(Some(&report), vec![]).unwrap();
        let mut added = Additions::default();
        let (growth, _) = delta.merge_projects(tx, &mut added)?;
        assert!(growth.after > growth.before);
        Ok((
            (),
            Effect::no_result().and_taken(vec![], added.step(growth)),
        ))
    });
    Request::new(job).wait(&repo.writer).unwrap();
    edit(j, &repo, 0);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_foreign_writer_after_notes_still_ends_trust() {
    let (j, repo) = start();
    repo.fault_db()
        .execute("INSERT INTO meta VALUES ('other','foreign')", [])
        .unwrap();
    edit(j, &repo, 0);
}

#[test]
#[ignore = "requires paired Node executables"]
fn notes_cannot_certify_an_install_after_a_kill() {
    const SIGNAL: &str = "SQUEAL_TEST_FIRST_EDIT_READY";
    if let Some(path) = std::env::var_os(SIGNAL) {
        let (_j, repo) = start();
        let tmp = PathBuf::from(&path).with_extension("tmp");
        fs::write(&tmp, repo.root.to_str().unwrap()).unwrap();
        fs::rename(tmp, path).unwrap();
        thread::sleep(Duration::from_secs(60));
        panic!("expected a kill");
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let signal = dir.join("ready");
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            thread::current().name().unwrap(),
            "--include-ignored",
            "--nocapture",
        ])
        .env_clear()
        .env("TMPDIR", &dir)
        .env(SIGNAL, &signal)
        .env("SQUEAL_NODE", std::env::var_os("SQUEAL_NODE").unwrap())
        .env(
            "SQUEAL_PEER_NODE",
            std::env::var_os("SQUEAL_PEER_NODE").unwrap(),
        )
        .spawn()
        .unwrap();
    let by = Instant::now() + Duration::from_secs(40);
    while !signal.exists() && Instant::now() < by {
        assert!(child.try_wait().unwrap().is_none());
        thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    let root = PathBuf::from(fs::read_to_string(signal).unwrap());
    assert!(root.starts_with(&dir));
    fs::write(
        root.join("node_modules/p/index.js"),
        "require('node:child_process'); module.exports = 2;",
    )
    .unwrap();
    // Give the first disk pass a revision, just as in the live test. With
    // only ignored changes it is the first inventory that checks the install.
    fs::write(root.join("x.test.mjs"), format!("{PASS}// edited")).unwrap();
    let scratch = Scratch::open(&root).unwrap();
    let writers = writer::Writers::open(&scratch).unwrap();
    let s = settings(&root);
    let reg = Registration::new(s.worktree_env(&dir).unwrap(), s.bundle, "restart".into());
    let mut j = Journal::start(&scratch, &writers.writer(StoreKind::Main), reg, 0, 200).unwrap();
    let keys = || {
        writer::snapshot(&scratch, StoreKind::Main, |tx| {
            tx.query_row("SELECT count(key) FROM test_file_keys", [], |r| {
                r.get::<_, i64>(0)
            })
        })
        .unwrap()
    };
    assert_eq!(keys(), 8);
    j.engine_mut().step(0, 1000).unwrap();
    commit(&mut j);
    assert_eq!(keys(), 0);
    ready(&mut j);
    let files = j.engine().status().files;
    assert_eq!(files.len(), 8);
    for f in files {
        assert!(!f.current);
    }
    j.retire().unwrap();
    writers.close().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_attended_edit_publishes_attribution_without_a_seeded_row() {
    let (mut j, repo) = start();
    let id = j.engine().worktree().to_owned();
    repo.fault_db()
        .execute(
            "INSERT INTO consumers VALUES (?,'session','main',100,100,NULL)",
            [&id],
        )
        .unwrap();
    fs::write(repo.root.join("x.test.mjs"), format!("{PASS}// attributed")).unwrap();
    assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    commit(&mut j);
    ready(&mut j);
    let row: String = repo.read(|tx| {
        tx.query_row(
            "SELECT value FROM meta WHERE key='rekeyed.'||?",
            [&id],
            |r| r.get(0),
        )
    });
    let row = squeal_json::parse(&row).unwrap();
    assert_eq!(row["app\0x.test.mjs"][1], 1);
    assert!(row["app\x001.test.mjs"].is_null());
    j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_unattended_edit_writes_no_attribution_and_results_do_not_rewrite_it() {
    use rusqlite::OptionalExtension;
    let (mut j, repo) = start();
    let id = j.engine().worktree().to_owned();
    fs::write(repo.root.join("x.test.mjs"), format!("{PASS}// unattended")).unwrap();
    assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    commit(&mut j);
    ready(&mut j);
    let row: Option<String> = repo.read(|tx| {
        tx.query_row(
            "SELECT value FROM meta WHERE key='rekeyed.'||?",
            [&id],
            |r| r.get(0),
        )
        .optional()
    });
    assert!(row.is_none());
    j.engine_mut().hold_until(None);
    drive(&mut j, |j| {
        j.engine().status().files.iter().all(|f| f.current)
    });
    repo.fault_db()
        .execute(
            "INSERT INTO consumers VALUES (?,'session','main',100,100,NULL)",
            [&id],
        )
        .unwrap();
    fs::write(repo.root.join("x.test.mjs"), format!("{PASS}// attended")).unwrap();
    assert!(!j.engine_mut().confirm_inputs(2000).unwrap());
    commit(&mut j);
    ready(&mut j);
    let job = Job::journal("count", Priority::Ledger, |tx, _| {
        tx.execute_batch(
            "CREATE TEMP TABLE edit_writes(bytes INTEGER);
             CREATE TEMP TRIGGER count_edits AFTER UPDATE ON main.meta
             WHEN NEW.key LIKE 'rekeyed.%' BEGIN
               INSERT INTO edit_writes VALUES(length(CAST(NEW.value AS BLOB)));
             END;",
        )?;
        Ok(((), Effect::Settlement))
    });
    Request::new(job).wait(&repo.writer).unwrap();
    j.engine_mut().hold_until(None);
    drive(&mut j, |j| {
        j.engine().status().files.iter().all(|f| f.current)
    });
    let job = Job::journal("count", Priority::Ledger, |tx, _| {
        let count = tx.query_row("SELECT count(*) FROM edit_writes", [], |r| {
            r.get::<_, i64>(0)
        })?;
        Ok((count, Effect::Unchanged))
    });
    assert_eq!(Request::new(job).wait(&repo.writer).unwrap(), 0);
    j.retire().unwrap();
}

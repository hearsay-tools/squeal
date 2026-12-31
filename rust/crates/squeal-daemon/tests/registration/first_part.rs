//! 032-560: what the store tells while only an edit's own test is listed.
use super::*;
use crate::common::git;

/// As the probe of `install` runs on the owner's thread, no write follows while
/// it holds that thread. Longer than any listing that is made at once.
const FILES: usize = 220;

type Row = (String, bool, Option<String>);
/// Each listed file, whether it has a key, and its outcome there.
fn rows(repo: &Repo) -> Vec<Row> {
    repo.read(|tx| {
        tx.prepare(
            "SELECT k.path,k.key IS NOT NULL,(SELECT s.outcome FROM known_states s
             JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=k.worktree_id
             AND c.test_path=k.path AND c.kind='test' AND s.validity='current')
             FROM test_file_keys k ORDER BY k.path",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect()
    })
}
/// The last revision, and the last that readers may take for listed.
fn listed(repo: &Repo) -> (i64, Option<i64>) {
    repo.read(|tx| {
        tx.query_row(
            "SELECT max(number),(SELECT CAST(value AS INTEGER) FROM meta WHERE key LIKE 'refined.%')
             FROM revisions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    })
}

/// Edits `x.test.mjs` while the start lists the files. Returns when its run has
/// ended and the rest is not asked for yet. That waits for the message.
fn until_run(repo: &Repo, text: String) -> (Owners, Handle, mpsc::Sender<()>) {
    until_run_with(repo, text, |_| {})
}
/// `before` comes before each step of the engine.
fn until_run_with(
    repo: &Repo,
    text: String,
    before: impl Fn(&Journal) + Send + Sync + 'static,
) -> (Owners, Handle, mpsc::Sender<()>) {
    let edited = repo.root.join("x.test.mjs");
    let (mut pool, _) = single_slot(repo);
    let (pause, release) = gate();
    let (signal, rx) = mpsc::channel();
    let first = std::sync::atomic::AtomicBool::new(true);
    let edit = std::sync::atomic::AtomicBool::new(true);
    install(&mut pool, move |cut, j| {
        if matches!(cut, Cut::BeforePoll) {
            before(j);
        }
        let e = j.engine();
        if matches!(cut, Cut::Published)
            && e.discovered_closures() == 0
            && edit.swap(false, Ordering::SeqCst)
        {
            fs::write(&edited, &text).unwrap();
        }
        if matches!(cut, Cut::Published)
            && e.partial_inventory()
            && e.pending().is_none()
            && !e.control().running
            && e.status().files[0].phase == Some(squeal_scheduler::Phase::Settled)
            && first.swap(false, Ordering::SeqCst)
        {
            signal.send(e.control().ready).unwrap();
            pause();
        }
    });
    let h = pool.start(settings(&repo.root)).unwrap();
    assert!(!rx.recv_timeout(Duration::from_secs(12)).unwrap());
    (pool, h, release)
}

fn wide() -> Repo {
    let repo = Repo::live(fixture::journal::PASS, false);
    for n in 0..FILES {
        let path = repo.root.join(format!("wide{n:03}.test.mjs"));
        fs::write(path, fixture::journal::PASS).unwrap();
    }
    git(&repo.root, &["add", "."]);
    let commit = [
        "-c",
        "user.name=T",
        "-c",
        "user.email=t@example.org",
        "commit",
        "-qm",
        "wide",
    ];
    git(&repo.root, &commit);
    repo
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_first_part_is_stored_as_a_listing_that_goes_on() {
    let repo = wide();
    // A first start of this worktree, and one that finds what it left.
    for used in [false, true] {
        let text = format!("{}//{used}", fixture::journal::PASS);
        let (pool, h, release) = until_run(&repo, text);
        let known: Vec<_> = rows(&repo).into_iter().filter(|r| r.1).collect();
        assert_eq!(known, [("x.test.mjs".into(), true, Some("pass".into()))]);
        assert_eq!(rows(&repo).len(), if used { FILES + 1 } else { 1 });
        let (last, refined) = listed(&repo);
        assert!(refined.is_some_and(|n| n < last), "{last} {refined:?}");

        release.send(()).unwrap();
        wait(|| h.last().is_ok_and(|o| o.ready && o.files == FILES + 1));
        let all = rows(&repo);
        assert_eq!(all.len(), FILES + 1);
        assert!(all.iter().all(|r| r.1));
        // Lookup-only: the first part starts nothing else, and ran once.
        assert_eq!(all.iter().filter(|r| r.2.is_some()).count(), 1);
        let (last, refined) = listed(&repo);
        assert_eq!(refined, Some(last));
        assert!(!h.retire(end()).unwrap().failed);
        drop(pool);
        fs::remove_dir_all(repo.root.parent().unwrap().join("owners")).unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_coverage_of_a_first_part_is_kept_and_not_measured_again() {
    const PASS: &str = "import {it} from 'vitest'; it('works',()=>{});";
    let repo = Repo::init(|root| {
        fs::write(root.join("package.json"), r#"{"type":"module"}"#).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        std::os::unix::fs::symlink(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
            root.join("node_modules/vitest"),
        )
        .unwrap();
        let policy = r#"{"observe":{"runtimeInputs":false},"coverage":{"enabled":true},"lint":{"enabled":false}}"#;
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        for n in 0..FILES {
            fs::write(root.join(format!("wide{n:03}.test.mjs")), PASS).unwrap();
        }
        fs::write(root.join("x.test.mjs"), PASS).unwrap();
    });
    let (_pool, h, release) = until_run(&repo, format!("{PASS}//"));
    release.send(()).unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.ready && o.files == FILES + 1 && !o.coverage.pending)
    });
    let covered: Vec<String> =
        crate::writer::snapshot(&repo.scratch, squeal_store::StoreKind::Code, |tx| {
            tx.prepare("SELECT result_key FROM coverage")?
                .query_map([], |r| r.get(0))?
                .collect()
        })
        .unwrap();
    let key = "SELECT key FROM test_file_keys WHERE path='x.test.mjs'";
    let key: String = repo.read(|tx| tx.query_row(key, [], |r| r.get(0)));
    assert_eq!(covered, [key]);
    let runs: i64 = repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)));
    assert_eq!(runs, 1);
    assert!(!h.retire(end()).unwrap().failed);
}

/// After an inventory that was compared with the store, the next one tells the
/// hooks only what it changed. A first part must not: the rows that it leaves
/// out keep their revision.
#[test]
#[ignore = "requires paired Node executables"]
fn what_the_hooks_keep_in_memory_ends_with_a_first_part() {
    use crate::{consumers, test_news, writer};
    let repo = wide();
    let text = |n| format!("{}//{n}", fixture::journal::PASS);
    let (pool, h, release) = until_run(&repo, text(0));
    release.send(()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.ready && o.files == FILES + 1));
    assert!(!h.retire(end()).unwrap().failed);
    drop(pool);
    fs::remove_dir_all(repo.root.parent().unwrap().join("owners")).unwrap();

    let id = layout::worktree_id_for(&repo.root).unwrap();
    let key = consumers::Key::new(&id, "s", "main").unwrap();
    let facts = consumers::Facts::new(1, squeal_hooks::Harness::ClaudeCode);
    let open = Job::new(id.clone(), Priority::Edit, move |tx| {
        consumers::open_at_stop(tx, &key, &facts)
    });
    let done = repo.writer.submit(open).unwrap().wait_until(end());
    let writer::Completion::Committed(Some(pin)) = done else {
        panic!("no session")
    };
    let read = {
        let (scratch, pin) = (repo.scratch.clone(), pin.clone());
        move || {
            writer::snapshot(&scratch, squeal_store::StoreKind::Main, |tx| {
                test_news::read(tx, &pin, 1, None)
            })
            .unwrap()
        }
    };
    let (kept, writer) = (read.clone(), repo.writer.clone());
    let (_pool, h, release) = until_run_with(&repo, text(1), move |j| {
        if !j.engine().partial_inventory() {
            let checked = Job::journal(id.clone(), Priority::Edit, |_, _| {
                Ok(((), writer::Effect::Verified))
            });
            drop(writer.submit(checked).unwrap().wait_until(end()));
            kept();
        }
    });
    let stored = squeal_store::StoreKind::Main;
    let mut db = rusqlite::Connection::open(repo.scratch.database(stored).unwrap()).unwrap();
    squeal_store::withdrawn::hide(&db, false).unwrap();
    let stored = test_news::read(&db.transaction().unwrap(), &pin, 1, None).unwrap();
    assert!(read().guard().same_digest(stored.guard()));
    release.send(()).unwrap();
    assert!(!h.retire(end()).unwrap().failed);
}

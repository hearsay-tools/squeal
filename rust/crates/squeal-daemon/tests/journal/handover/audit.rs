//! Every committed transition of the owed row, from TEMP triggers on the
//! writer's own connection: no sampling and no production switch. A TEMP
//! trigger is outside the main schema, so the writer's fingerprint holds,
//! and a rolled-back job takes its audit rows with it.
use super::*;

const AUDIT: &str = "
    CREATE TEMP TABLE audit(seq INTEGER PRIMARY KEY, op TEXT NOT NULL, key TEXT, pending TEXT);
    CREATE TEMP TRIGGER audit_insert AFTER INSERT ON main.test_file_keys
        WHEN NEW.path='x.test.mjs' BEGIN
        INSERT INTO audit(op,key,pending) VALUES ('row',NEW.key,NEW.pending); END;
    CREATE TEMP TRIGGER audit_update AFTER UPDATE ON main.test_file_keys
        WHEN NEW.path='x.test.mjs' BEGIN
        INSERT INTO audit(op,key,pending) VALUES ('row',NEW.key,NEW.pending); END;
    CREATE TEMP TRIGGER audit_delete AFTER DELETE ON main.test_file_keys
        WHEN OLD.path='x.test.mjs' BEGIN
        INSERT INTO audit(op) VALUES ('delete'); END;
    CREATE TEMP TRIGGER audit_run AFTER INSERT ON main.runs BEGIN
        INSERT INTO audit(op) VALUES ('run'); END;";

type Transition = (String, Option<String>, Option<String>);

fn job<T: Send + std::fmt::Debug + 'static>(
    repo: &Repo,
    apply: impl Fn(&rusqlite::Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    let mut ticket = repo
        .writer
        .submit(Job::new("audit", Priority::Edit, apply))
        .unwrap();
    let mut out = None;
    until(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(v)) => {
            out = Some(v);
            true
        }
        Some(other) => panic!("{other:?}"),
    });
    out.unwrap()
}

fn audit(repo: &Repo) -> Vec<Transition> {
    job(repo, |tx| {
        let mut q = tx.prepare("SELECT op,key,pending FROM temp.audit ORDER BY seq")?;
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect()
    })
}

/// With 404 joined, KEYS keeps queue intent through the restart's
/// withdrawal: every withdrawn transition is (NULL, queued), never a
/// (NULL, NULL) gap. Only for the parent's join with 404 (d16a96d889).
fn withdrawal_after_404(withdrawn: &[&Transition]) {
    assert!(
        withdrawn
            .iter()
            .all(|(_, _, p)| p.as_deref() == Some("queued")),
        "{withdrawn:?}"
    );
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_owed_row_stays_queued_from_its_proven_key_until_it_runs() {
    for touched in [true, false] {
        owed_row(touched);
    }
}

/// `touched`: a file was written again with its own bytes while no daemon
/// ran, which takes every key until the next inventory. Otherwise nothing
/// that is known has changed, and the key stays (032-672).
fn owed_row(touched: bool) {
    let (repo, hold) = repo();
    let mut j = repo.start("alpha");
    let wt = j.engine().worktree().to_owned();
    published(&mut j);
    running(&mut j, &hold);
    j.retire().unwrap();
    let (key, pending) = row(&repo, &wt);
    assert_eq!(pending.as_deref(), Some("queued"));
    let key = key.unwrap();
    fs::remove_file(&hold).unwrap();
    if touched {
        let file = repo.root.join("x.test.mjs");
        fs::write(&file, fs::read(&file).unwrap()).unwrap();
    }
    job(&repo, |tx| tx.execute_batch(AUDIT));
    let j = next(&repo, "beta", 0, true);
    j.retire().unwrap();
    let log = audit(&repo);
    let ran = log
        .iter()
        .position(|(op, ..)| op == "run")
        .expect("ran once");
    assert_eq!(log.iter().filter(|(op, ..)| op == "run").count(), 1);
    assert!(log.iter().all(|(op, ..)| op != "delete"), "{log:?}");
    let before = &log[..ran];
    let withdrawn: Vec<_> = before.iter().filter(|(_, k, _)| k.is_none()).collect();
    assert_eq!(!withdrawn.is_empty(), touched, "{log:?}");
    withdrawal_after_404(&withdrawn);
    let last_withdrawal = before.iter().rposition(|(_, k, _)| k.is_none());
    let proven = &before[last_withdrawal.map_or(0, |n| n + 1)..];
    assert!(!touched || !proven.is_empty(), "{log:?}");
    // Only the live journal claims, so here the mark stays `queued` to the run.
    for (_, k, p) in proven {
        assert_eq!(k.as_deref(), Some(key.as_str()), "{log:?}");
        assert!(
            matches!(p.as_deref(), Some("queued" | "running")),
            "a NULL window at the proven key: {log:?}"
        );
    }
}

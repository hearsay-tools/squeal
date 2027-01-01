//! 032-404: a withdrawal removes the key and keeps validation intent, as
//! stable's predecessor rows do (011-491): `(K,queued|running)` becomes
//! `(NULL,queued)` at the same revision. NULL never matches a key, so the
//! intent is no claim, no sharing and no currency.
use super::*;
use rusqlite::Connection;
use squeal_engine::outcomes::{Check, End, Provenance, State};

mod hidden;

/// Of a whole worktree, in its rows too: these tests read them.
fn invalidate(tx: &Transaction<'_>, wt: &str, project: Option<&str>) -> Result<bool> {
    let changed = super::invalidate(tx, wt, project)?;
    Ok(match project {
        None => settle(tx, wt)?,
        Some(_) => changed,
    })
}

const ROOT: &str = "root";
const PEER: &str = "peer";
const K: &str = "k1";

fn database() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    let sql = include_str!("../../../../../../test/contracts/store/schema.sql");
    db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
        .unwrap();
    db
}

/// One file: (project, path, key, revision, pending, check outcome).
type Seeded = (
    &'static str,
    &'static str,
    Option<&'static str>,
    i64,
    Option<&'static str>,
    &'static str,
);

const ROWS: &[Seeded] = &[
    ("app", "queued.js", Some(K), 3, Some("queued"), "pass"),
    ("app", "running.js", Some(K), 4, Some("running"), "fail"),
    ("app", "idle.js", Some(K), 5, None, "pass"),
    ("app", "malformed.js", Some(K), 6, Some("bogus"), "pass"),
    ("app", "unkeyed.js", None, 7, None, "unknown"),
    ("app", "kept.js", None, 8, Some("queued"), "pass"),
    ("lib", "other.js", Some(K), 9, Some("queued"), "pass"),
];

fn seed(db: &Connection) {
    let mut id = 0;
    for wt in [ROOT, PEER] {
        for &(project, path, key, revision, pending, outcome) in ROWS {
            db.execute(
                "INSERT INTO main.test_file_keys VALUES (?,?,?,?,?,?)",
                params![wt, project, path, key, revision, pending],
            )
            .unwrap();
            if wt == ROOT {
                id += 1;
                db.execute(
                    "INSERT INTO checks VALUES (?,'test',?,?,'t',NULL,NULL,NULL,0,1)",
                    params![id, project, path],
                )
                .unwrap();
            }
            db.execute(
                "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
                 VALUES (?,(SELECT id FROM checks WHERE project=? AND test_path=?),?,'current')",
                params![wt, project, path, outcome],
            )
            .unwrap();
        }
    }
    db.execute("INSERT INTO meta VALUES ('dev.results.x','{}')", [])
        .unwrap();
}

type Row = (String, Option<String>, i64, Option<String>);

fn keys(db: &Connection, wt: &str) -> Vec<Row> {
    db.prepare("SELECT path,key,revision,pending FROM test_file_keys WHERE worktree_id=? ORDER BY project,path")
        .unwrap()
        .query_map([wt], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn row(path: &str, key: Option<&str>, rev: i64, pending: Option<&str>) -> Row {
    (
        path.into(),
        key.map(Into::into),
        rev,
        pending.map(Into::into),
    )
}

/// Every withdrawn row: the key goes, real demand becomes `queued`.
fn withdrawn(path: &str) -> Row {
    let &(_, _, _, rev, pending, _) = ROWS.iter().find(|r| r.1 == path).unwrap();
    let intent = matches!(pending, Some("queued" | "running")).then_some("queued");
    row(path, None, rev, intent)
}

fn untouched(path: &str) -> Row {
    let &(_, _, key, rev, pending, _) = ROWS.iter().find(|r| r.1 == path).unwrap();
    row(path, key, rev, pending)
}

fn order(paths: &[&str]) -> Vec<&'static str> {
    // test_file_keys order: project, then path.
    let mut all: Vec<_> = ROWS.iter().map(|r| (r.0, r.1)).collect();
    all.sort();
    all.into_iter()
        .map(|(_, p)| p)
        .filter(|p| paths.is_empty() || paths.contains(p))
        .collect()
}

fn expect(withdrawn_paths: &[&str]) -> Vec<Row> {
    order(&[])
        .into_iter()
        .map(|p| {
            if withdrawn_paths.contains(&p) {
                withdrawn(p)
            } else {
                untouched(p)
            }
        })
        .collect()
}

fn states(db: &Connection, wt: &str) -> Vec<(String, String, Option<String>)> {
    db.prepare(
        "SELECT c.test_path,s.validity,s.pending_phase FROM known_states s
         JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? ORDER BY c.project,c.test_path",
    )
    .unwrap()
    .query_map([wt], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

fn history(db: &Connection) -> (i64, String) {
    db.query_row(
        // states-marker.* follows known_states; history is results and dev.results.*.
        "SELECT (SELECT COUNT(*) FROM results),
         (SELECT group_concat(key||'='||value) FROM meta WHERE key GLOB 'dev.*')",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

#[test]
fn full_withdrawal_keeps_queued_and_running_intent_at_the_same_revision() {
    let mut db = database();
    seed(&db);
    let before = history(&db);
    let tx = db.transaction().unwrap();
    assert!(invalidate(&tx, ROOT, None).unwrap());
    tx.commit().unwrap();
    assert_eq!(keys(&db, ROOT), expect(&order(&[])));
    // Only real demand is kept: idle and malformed rows never become queued,
    // and no row is a claim (running) or keeps any key.
    let k = &keys(&db, ROOT);
    assert!(
        k.iter()
            .all(|r| r.1.is_none() && r.3.as_deref() != Some("running"))
    );
    assert_eq!(
        k.iter()
            .filter(|r| r.3.is_some())
            .map(|r| r.0.as_str())
            .collect::<Vec<_>>(),
        ["kept.js", "queued.js", "running.js", "other.js"]
    );
    assert_eq!(keys(&db, PEER), expect(&[]), "sibling worktree untouched");
    assert_eq!(history(&db), before, "history and evidence untouched");
    for (path, validity, phase) in states(&db, ROOT) {
        let unknown = path == "unkeyed.js";
        assert_eq!(
            validity,
            if unknown { "unknown" } else { "stale" },
            "{path}"
        );
        assert_eq!(phase, None, "{path}");
    }
    assert!(states(&db, PEER).iter().all(|s| s.1 == "current"));
}

#[test]
fn repeated_withdrawal_of_kept_intent_is_no_change_and_no_peer_work() {
    let mut db = database();
    seed(&db);
    let tx = db.transaction().unwrap();
    assert!(invalidate(&tx, ROOT, None).unwrap());
    let first = keys(&tx, ROOT);
    // Any later current state must survive a withdrawal that changes no key.
    tx.execute(
        "UPDATE main.known_states SET validity='current' WHERE worktree_id=?",
        [ROOT],
    )
    .unwrap();
    let mut peer = Invalidation::new(&tx).unwrap();
    assert!(!peer.project(ROOT, "app").unwrap());
    assert!(!peer.project(ROOT, "lib").unwrap());
    drop(peer);
    assert!(states(&tx, ROOT).iter().all(|s| s.1 == "current"));
    assert!(!invalidate(&tx, ROOT, None).unwrap());
    assert!(!invalidate(&tx, ROOT, Some("app")).unwrap());
    assert_eq!(keys(&tx, ROOT), first);
}

#[test]
fn rollback_keeps_the_keys_and_claims() {
    let mut db = database();
    seed(&db);
    let tx = db.transaction().unwrap();
    assert!(invalidate(&tx, ROOT, None).unwrap());
    invalidate_files(&tx, PEER, &[TestFileRef::new("app", "queued.js")]).unwrap();
    drop(tx);
    assert_eq!(keys(&db, ROOT), expect(&[]));
    assert_eq!(keys(&db, PEER), expect(&[]));
    assert!(states(&db, ROOT).iter().all(|s| s.1 == "current"));
}

#[test]
fn narrow_withdrawal_touches_only_the_named_files() {
    let mut db = database();
    seed(&db);
    let tx = db.transaction().unwrap();
    let named = ["running.js", "idle.js", "malformed.js", "kept.js"];
    let files: Vec<_> = named.iter().map(|p| TestFileRef::new("app", *p)).collect();
    invalidate_files(&tx, ROOT, &files).unwrap();
    // A repeat changes nothing further.
    invalidate_files(&tx, ROOT, &files).unwrap();
    tx.commit().unwrap();
    assert_eq!(keys(&db, ROOT), expect(&named));
    assert_eq!(keys(&db, PEER), expect(&[]));
    for (path, validity, _) in states(&db, ROOT) {
        let gone = named.contains(&path.as_str());
        assert_eq!(validity == "current", !gone, "{path}");
    }
}

#[test]
fn peer_withdrawal_touches_only_its_project() {
    let mut db = database();
    seed(&db);
    let tx = db.transaction().unwrap();
    let mut peer = Invalidation::new(&tx).unwrap();
    assert!(peer.project(ROOT, "lib").unwrap());
    assert!(!peer.project(ROOT, "lib").unwrap(), "a repeat is no change");
    drop(peer);
    tx.commit().unwrap();
    assert_eq!(keys(&db, ROOT), expect(&["other.js"]));
    assert_eq!(keys(&db, PEER), expect(&[]));
    for (path, validity, _) in states(&db, ROOT) {
        assert_eq!(validity == "current", path != "other.js", "{path}");
    }
}

#[test]
fn no_claim_or_shared_key_at_null() {
    let mut db = database();
    seed(&db);
    let tx = db.transaction().unwrap();
    invalidate(&tx, ROOT, None).unwrap();
    // The claim (registration/drive/claims.rs) and every sharing reader join on the key.
    let claim = tx
        .execute(
            "UPDATE main.test_file_keys SET pending='running'
             WHERE worktree_id=? AND project='app' AND path='queued.js' AND key=?",
            [ROOT, K],
        )
        .unwrap();
    assert_eq!(claim, 0);
    let shared: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM test_file_keys a JOIN test_file_keys b USING(project,path,key)
             WHERE a.worktree_id=? AND b.worktree_id=?",
            [ROOT, PEER],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(shared, 0);
}

fn state(check: Check) -> State {
    State {
        check,
        outcome: Outcome::Pass,
        duration_ms: Some(1.),
        location: None,
        summary: None,
        fingerprint: None,
    }
}

/// A result for K that commits while the key is withdrawn (401 F7).
fn late(path: &str) -> Captured {
    let file = TestFileRef::new("app", path);
    Captured {
        run: Provenance {
            worktree: ROOT.into(),
            run_id: "late".into(),
            revision: 3,
            commit: None,
            dirty: true,
        },
        checkpoint_id: None,
        revision: 3,
        at: 50,
        started_at: 40,
        tier_load: None,
        log_dir: "/tmp/log".into(),
        end: End::Completed,
        selection: to_string(&Value::Array(vec![file.json()])),
        asked: vec![],
        setups: Default::default(),
        changes: vec![Change {
            file,
            key: Some(K.into()),
            seen_at: None,
            other: None,
            remote: None,
            states: vec![state(Check::File), state(Check::Test("t".into()))],
            failures: HashMap::new(),
            transitions: vec![],
        }],
        not_run: None,
        unresolved: vec![],
        keys: (0, vec![]),
    }
}

#[test]
fn a_late_result_is_never_current_at_null_and_keeps_the_intent() {
    let mut db = database();
    seed(&db);
    let tx = db.transaction().unwrap();
    invalidate(&tx, ROOT, None).unwrap();
    super::super::apply(&tx, &late("running.js")).unwrap();
    super::super::apply(&tx, &late("idle.js").with_run("late-2")).unwrap();
    tx.commit().unwrap();
    let k = keys(&db, ROOT);
    assert!(
        k.contains(&withdrawn("running.js")),
        "intent survives a late result"
    );
    assert!(
        k.contains(&withdrawn("idle.js")),
        "no intent created by a late result"
    );
    for (path, validity, _) in states(&db, ROOT) {
        assert_ne!(validity, "current", "{path}");
    }
    // Inventory re-proves K; only then can the result be current.
    let tx = db.transaction().unwrap();
    tx.execute(
        "UPDATE main.test_file_keys SET key=?,pending=NULL WHERE worktree_id=? AND path IN ('running.js','idle.js')",
        [K, ROOT],
    )
    .unwrap();
    reclassify(&tx, ROOT, &[]).unwrap();
    tx.commit().unwrap();
    let current: Vec<_> = states(&db, ROOT)
        .into_iter()
        .filter(|s| s.1 == "current")
        .map(|s| s.0)
        .collect();
    assert!(current.contains(&"running.js".to_owned()), "{current:?}");
}

impl Captured {
    fn with_run(mut self, id: &str) -> Self {
        self.run.run_id = id.into();
        self
    }
}

#[test]
fn every_withdrawal_stays_on_the_primary_key_prefix() {
    let db = database();
    for sql in [
        KEYS.to_owned(),
        format!("{KEYS} AND project=?2"),
        format!("{KEYS} AND project=?2 AND path=?3"),
    ] {
        let mut stmt = db.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let args = ["a", "b", "c"];
        let n = stmt.parameter_count();
        let plan = stmt
            .query_map(rusqlite::params_from_iter(&args[..n]), |r| {
                r.get::<_, String>(3)
            })
            .unwrap()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
            .join(";");
        assert!(
            plan.contains("USING INDEX sqlite_autoindex_test_file_keys_1 (worktree_id=?"),
            "{sql}: {plan}"
        );
    }
}

mod adopt;
mod first;
mod unproved;
#[cfg(feature = "daemon-allocator")]
mod upgrade;

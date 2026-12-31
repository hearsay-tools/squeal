//! `states-marker.<worktree>`: triggers of the store itself give it a new random
//! value with each write of a result or key, whoever writes. The guard of a
//! message and the kept counts trust it for the rows they do not read (032-871).
use super::*;
use crate::random::Random;
use rusqlite::params;

/// As the stable writes them, `src/core/store/repos/{states,test-files}.ts`.
const STABLE: [&str; 5] = [
    "INSERT INTO main.known_states (worktree_id, check_id, outcome, validity, pending_phase)
     VALUES (?1, ?2, ?4, ?5, NULL) ON CONFLICT (worktree_id, check_id) DO UPDATE SET
     outcome = excluded.outcome, validity = excluded.validity, pending_phase = excluded.pending_phase",
    "DELETE FROM main.known_states WHERE worktree_id = ?1 AND check_id = ?2",
    "INSERT OR REPLACE INTO main.test_file_keys (worktree_id, project, path, key, revision, pending)
     VALUES (?1, 'p', 'f' || ?2, ?4, 1, ?3)",
    "DELETE FROM main.test_file_keys WHERE worktree_id = ?1 AND project = 'p' AND path = 'f' || ?2",
    "UPDATE main.test_file_keys SET pending = 'queued' WHERE worktree_id = ?1 AND pending = 'running'",
];
/// And in ways that nobody does today.
const OTHER: [&str; 5] = [
    "INSERT OR REPLACE INTO main.known_states (worktree_id, check_id, outcome, validity) VALUES (?1, ?2, ?4, ?5)",
    "UPDATE OR REPLACE main.known_states SET check_id = 1 + (check_id + ?2) % 9 WHERE worktree_id = ?1 AND check_id = ?2",
    "UPDATE OR REPLACE main.known_states SET worktree_id = iif(worktree_id = 'w', 'peer', 'w') WHERE worktree_id = ?1 AND check_id = ?2",
    "DELETE FROM main.test_file_keys",
    "DELETE FROM main.known_states",
];

#[test]
fn no_write_changes_a_result_or_key_and_leaves_the_mark() {
    let (_tmp, s, writers, db, ..) = fixture();
    let at = |db: &Connection| {
        ["w", "peer"].map(|wt| {
            let rows = "SELECT coalesce((SELECT group_concat(quote(check_id)||outcome||validity||quote(pending_phase))
                    FROM (SELECT * FROM known_states WHERE worktree_id=?1 ORDER BY check_id)),'')||'/'
                ||coalesce((SELECT group_concat(path||quote(key)||quote(pending))
                    FROM (SELECT * FROM test_file_keys WHERE worktree_id=?1 ORDER BY path)),''),
                (SELECT value FROM meta WHERE key='states-marker.'||?1)";
            let row = |r: &rusqlite::Row<'_>| Ok((r.get(0)?, r.get(1)?));
            db.query_row(rows, [wt], row).unwrap()
        })
    };
    let mut r = Random::seeded(871);
    let mut before: [(String, Option<String>); 2] = at(&db);
    let (mut changed, mut spared) = (0, 0);
    for n in 0..3000 {
        // Whole tables go now and then only.
        let sql = match r.below(40) {
            0 => r.of(&OTHER),
            1..6 => r.of(&OTHER[..3]),
            _ => r.of(&STABLE),
        };
        let wt = r.of(&["w", "peer"]);
        let id = 1 + r.below(9) as i64;
        let pending = r.of(&[None, Some("queued"), Some("running")]);
        let outcome = r.of(&["pass", "fail", "skip", "unknown"]);
        let validity = r.of(&["current", "pending", "stale"]);
        let write = move |tx: &Connection| {
            let mut q = tx.prepare(sql)?;
            let all = params![wt, id, pending, outcome, validity];
            for (i, value) in all.iter().enumerate().take(q.parameter_count()) {
                q.raw_bind_parameter(i + 1, value)?;
            }
            q.raw_execute()
        };
        // Of another process, or of this daemon.
        if n % 3 == 0 {
            let job = Job::new(wt, Priority::Edit, move |tx| write(tx));
            let done = writers.writer(Main).submit(job).unwrap();
            let done = done.wait_until(Instant::now() + Duration::from_secs(5));
            assert!(matches!(done, Completion::Committed(_)), "{sql}: {done:?}");
        } else {
            write(&db).unwrap();
        }
        let after = at(&db);
        for (old, new) in before.iter().zip(&after) {
            if old.0 != new.0 {
                assert_ne!(old.1, new.1, "{sql}");
                changed += 1;
            }
            spared += usize::from(old.1 == new.1);
        }
        before = after;
    }
    // The other worktree keeps its mark, or this test shows nothing.
    assert!(changed > 1000 && spared > 1000, "{changed} {spared}");
    drop(s);
}

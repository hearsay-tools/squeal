use super::*;
use crate::{
    receipts::{Authority, Route},
    settlement::{Action, Bundle, Held},
};
use squeal_hooks::Hook;

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

#[test]
fn settlement_guards_reuse_the_epoch_in_main() {
    let (tmp, s, writers, mut db, _, _) = fixture();
    let book = Authority::<Held, ()>::new(
        Route {
            server: "server".into(),
            root: tmp.path().canonicalize().unwrap().to_str().unwrap().into(),
            registration: "reg".into(),
        },
        &writers,
    );
    let tx = db.transaction().unwrap();
    let c = consumers::open_at_stop(
        &tx,
        &consumers::Key::new(book.worktree(), "session", "main").unwrap(),
        &consumers::Facts::new(1, Harness::OpenCode),
    )
    .unwrap()
    .unwrap();
    tx.commit().unwrap();
    let pin = book
        .enroll(Hook {
            harness: Harness::OpenCode,
            session: "session".into(),
            agent: "main".into(),
            action: c.generation().clone(),
        })
        .unwrap();
    let check = || {
        let guard = snapshot(&s, &c).guard().clone();
        move |tx: &Transaction<'_>| {
            assert!(guard.unchanged(tx));
            guard.revalidate(tx)
        }
    };
    let lease = book.reserve(&pin, deadline()).unwrap();
    let settled = book
        .silent(lease, Bundle::new(&c), 2, deadline(), check())
        .unwrap();
    book.immediate(
        &settled.pin,
        &c,
        Action::CountHold { holds: 0 },
        deadline(),
        check(),
    )
    .unwrap();
    assert_eq!(c.turn(&db.transaction().unwrap()).unwrap().holds, 1);
}

const INSERT: &str =
    "INSERT INTO consumer_views VALUES ('w','a','main',1,'fail',NULL,2) RETURNING check_id";
const WRITES: [&str; 3] = [
    "UPDATE main.test_file_keys SET key=NULL",
    "DELETE FROM main.known_states",
    "CREATE TABLE unexpected(id)",
];

#[test]
fn query_only_blocks_writes_even_after_begin_immediate() {
    // Isolate SQLite's runtime check from the writer's prepare-time authorizer.
    let (_tmp, _s, _writers, mut db, _, _) = fixture();
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    tx.execute_batch("PRAGMA query_only=ON").unwrap();
    for err in std::iter::once(tx.query_row(INSERT, [], |_| Ok(())).unwrap_err())
        .chain(WRITES.map(|sql| tx.execute(sql, []).unwrap_err()))
    {
        assert_eq!(
            err.sqlite_error_code(),
            Some(rusqlite::ErrorCode::ReadOnly),
            "{err}"
        );
    }
    tx.execute_batch("PRAGMA query_only=OFF").unwrap();
    assert_eq!(tx.query_row(INSERT, [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    tx.commit().unwrap();
}

#[test]
fn denied_sql_cannot_commit_even_if_the_guard_swallows_the_error() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    let before = snapshot(&s, &pin);
    let writer = writers.writer(Main);
    for sql in [INSERT, "PRAGMA query_only=OFF", "COMMIT", "ROLLBACK"]
        .into_iter()
        .chain(WRITES)
    {
        let guard = snapshot(&s, &pin).guard().clone();
        let job = Job::guarded(
            "w",
            Priority::Edit,
            move |tx| {
                assert!(guard.unchanged(tx));
                let err = tx.execute_batch(sql).unwrap_err();
                assert_eq!(
                    err.sqlite_error_code(),
                    Some(rusqlite::ErrorCode::AuthorizationForStatementDenied)
                );
                assert!(tx.query_row("PRAGMA query_only", [], |r| r.get::<_, bool>(0))?);
                Ok(None)
            },
            |_| panic!("a denied guard must never reach apply"),
        );
        let reply: Completion<()> = writer.submit(job).unwrap().wait_until(deadline());
        let Completion::RolledBack { error, .. } = reply else {
            panic!("{sql}: {reply:?}")
        };
        // A panic inside either callback also rolls back. Require the explicit refusal.
        assert_eq!(
            error.get_ref().unwrap().downcast_ref::<Error>(),
            Some(&Error::InvalidQuery),
            "{sql}: {error}"
        );
        let after = snapshot(&s, &pin);
        assert!(after.guard().same_digest(before.guard()));
        assert!(!std::sync::Arc::ptr_eq(&before.rows, &after.rows));
    }
}

#[test]
fn changed_epoch_runs_sql_and_short_circuits_apply() {
    let (_tmp, s, writers, db, pin, _) = fixture();
    let g = snapshot(&s, &pin).guard().clone();
    db.execute(WRITES[0], []).unwrap();
    let job = Job::guarded(
        "w",
        Priority::Edit,
        move |tx| {
            assert!(!g.unchanged(tx));
            Ok((!g.revalidate(tx)?).then_some(false))
        },
        |_| Ok(true),
    );
    let reply = writers
        .writer(Main)
        .submit(job)
        .unwrap()
        .wait_until(deadline());
    assert!(matches!(reply, Completion::Committed(false)), "{reply:?}");
}

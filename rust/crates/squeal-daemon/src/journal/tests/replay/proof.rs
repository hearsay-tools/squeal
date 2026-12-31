//! 032-1219: an edit may withdraw its own readers alone while its worktree has
//! the proof that every key and state was looked at. What a session elsewhere
//! writes leaves that proof. A write to keys or states ends it.
use super::*;
use crate::{
    lifecycle::{self, Lines, Seed, Sides},
    writer::proven::{holds, listed},
};
use rusqlite::Transaction;
use squeal_hooks::{Lifecycle, stop::Idle};

const STATES: &str = "
    INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
        VALUES (1,'test','app','x.js','case',0,1);
    INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
        VALUES ('own',1,'pass','current'),('other',1,'pass','current');
    INSERT INTO main.test_file_keys
        VALUES ('own','app','x.js','A',1,NULL),('other','app','x.js','B',1,NULL);";

const TOUCH: [&str; 3] = [
    "UPDATE main.test_file_keys SET key=NULL WHERE worktree_id='own'",
    "UPDATE main.known_states SET validity='stale' WHERE worktree_id='own'",
    "DELETE FROM main.known_states WHERE worktree_id='own'",
];

fn rows(scratch: &Scratch) -> (Option<String>, String) {
    let sql = "SELECT key,(SELECT validity FROM known_states WHERE worktree_id='own')
        FROM test_file_keys WHERE worktree_id='own'";
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        tx.query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))
    })
    .unwrap()
}

fn with_states(check: impl FnOnce(&Scratch, &writer::Writers, &Writer, &Path, &mut [Journal])) {
    peers(1, |scratch, writers, root, peers| {
        let writer = writers.writer(StoreKind::Main);
        let states = Job::new("own", Priority::Ledger, |tx| tx.execute_batch(STATES));
        Request::new(states).wait(&writer).unwrap();
        listed(&writer, "own");
        listed(&writer, "other");
        assert!(holds(&writer, "own") && holds(&writer, "other"));
        check(scratch, writers, &writer, root, peers);
    });
}

fn hook<A>(action: A) -> Hook<A> {
    Hook {
        harness: Harness::ClaudeCode,
        session: "one".into(),
        agent: "main".into(),
        action,
    }
}

struct Unseen;
impl Seed for Unseen {
    type Data = ();
    fn read(&self, _: &Transaction<'_>, _: &Key) -> rusqlite::Result<(Facts, ())> {
        Ok((Facts::new(8, Harness::ClaudeCode), ()))
    }
    fn save(&self, _: &Transaction<'_>, _: &consumers::Opened, _: &()) -> rusqlite::Result<()> {
        Ok(())
    }
}
fn admit(
    _: &Transaction<'_>,
    _: &Unseen,
    _: &consumers::Opened,
    _: &(),
    _: &Lines,
) -> rusqlite::Result<()> {
    Ok(())
}

fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

#[test]
fn a_session_in_another_worktree_leaves_the_proof() {
    with_states(|scratch, writers, writer, root, peers| {
        let id = peers[0].engine.worktree();
        let book = Authority::<Held, ()>::new(
            Route {
                server: "a".repeat(32),
                registration: "b".repeat(32),
                root: root.to_str().unwrap().into(),
            },
            writers,
        );
        let key = Key::new(id, "one", "main").unwrap();
        let origin = Origin::Start {
            source: Some("resume".into()),
        };
        let register = Job::new(id, Priority::Edit, move |tx| {
            let facts = Facts::new(1, Harness::ClaudeCode);
            Ok(consumers::open(tx, &key, &origin, &facts)?.consumer)
        })
        .declared(Effect::no_result);
        let c = Request::new(register).wait(writer).unwrap();
        let mut pin = book.enroll(hook(c.generation().clone())).unwrap();
        for (name, action) in [
            ("prompt", Action::Prompt),
            (
                "stop",
                Action::End {
                    idle: Idle::default(),
                    at_revision: None,
                },
            ),
        ] {
            pin = book
                .immediate(&pin, &c, action, end(), |_| Ok(true))
                .unwrap();
            assert!(holds(writer, "own"), "{name}");
        }
        // The tool call after a Stop begins a turn with what it is told.
        let report = writer::snapshot(scratch, StoreKind::Main, |tx| {
            Bundle::new(&c).heard(tx, true)
        })
        .unwrap();
        let lease = book.reserve(&pin, end()).unwrap();
        let vote = book.offer(lease, report).unwrap();
        book.verdict(&pin, &vote, true, 5, end()).unwrap().unwrap();
        assert!(holds(writer, "own"), "told");
        #[cfg(feature = "daemon-allocator")]
        {
            let reader = c.clone();
            book.beside(end(), move |tx| reader.touch(tx, 6, false))
                .unwrap();
            assert!(holds(writer, "own"), "a call beside a turn");
        }
        peers[0].owe_look().unwrap();
        assert!(holds(writer, "own"), "a worktree given up");
        let owner = lifecycle::Owner::new(scratch, writers, crate::context::forget);
        let gone = Lifecycle::EndSession {
            generation: Some(c.generation().clone()),
        };
        let offline = &mut lifecycle::Offline;
        let gone = owner.end(root, &hook(gone), 7, offline, end()).unwrap();
        assert_eq!(gone.len(), 1);
        assert!(holds(writer, "own"), "session end");
        // A session that Squeal first sees at its Stop, and one that left long ago.
        let key = Key::new(id, "two", "main").unwrap();
        let absence = writer::snapshot(scratch, StoreKind::Main, |tx| key.absence(tx))
            .unwrap()
            .unwrap();
        let sides = Sides {
            code: None,
            not_measured: vec![],
            lint: false,
        };
        let (opened, ()) = owner
            .first_stop(root, &key, &absence, 8, "sq", sides, offline, end(), |_| {
                Ok((Unseen, admit))
            })
            .unwrap();
        assert!(holds(writer, "own"), "a first Stop");
        let nobody = consumers::Cleanup::default();
        let left = owner.expire(root, &opened.consumer, 1 << 52, nobody, offline, end());
        assert!(left.unwrap());
        assert!(holds(writer, "own"), "a session that left");
        // What a daemon that ends leaves of its own worktree.
        let handed = owed::hand_over(writer, "other", Default::default(), true);
        assert!(handed.unwrap().is_empty());
        assert!(holds(writer, "own") && !holds(writer, "other"));
    });
}

#[test]
fn a_write_to_keys_or_states_ends_the_proof() {
    with_states(|scratch, _, writer, _, _| {
        let again = || {
            listed(writer, "own");
            assert!(holds(writer, "own"));
        };
        // A turn's row and a file's in one commit, by a job that says nothing.
        for sql in TOUCH {
            let both = Job::new("other", Priority::Edit, move |tx| {
                tx.execute("INSERT OR REPLACE INTO meta VALUES('turn','1')", [])?;
                tx.execute(sql, [])
            });
            Request::new(both).wait(writer).unwrap();
            assert!(!holds(writer, "own"), "{sql}");
            again();
        }
        // By a job that says whose they are.
        let own = Job::new("own", Priority::Edit, |tx| tx.execute(TOUCH[0], []));
        listed(writer, "other");
        again();
        let own = own.declared(|| Effect::Worktree);
        Request::new(own).wait(writer).unwrap();
        assert!(!holds(writer, "own") && holds(writer, "other"));
        again();
        // By another process.
        let db = rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
        db.execute(TOUCH[0], []).unwrap();
        assert!(!holds(writer, "own"));
    });
}

#[cfg(debug_assertions)]
type Says = (&'static str, fn() -> Effect);

#[cfg(debug_assertions)]
#[test]
fn a_job_that_hides_a_write_to_keys_or_states_is_refused() {
    let says: [Says; 5] = [
        ("a session's rows", || Effect::NoObservations),
        ("consumer rows", || Effect::Settlement),
        ("no result", Effect::no_result),
        ("an import", || Effect::Import {
            observations: false,
        }),
        ("another worktree's", || Effect::Worktree),
    ];
    for sql in TOUCH {
        with_states(|scratch, _, writer, _, _| {
            for (name, effect) in says {
                let before = rows(scratch);
                let turn = |tx: &Transaction<'_>| {
                    tx.execute("INSERT OR REPLACE INTO meta VALUES('turn','1')", [])
                };
                let lie = Job::new("other", Priority::Edit, move |tx| {
                    turn(tx)?;
                    tx.execute(sql, [])
                });
                let error = Request::new(lie.declared(effect)).wait(writer).unwrap_err();
                let error = error.to_string();
                assert!(error.contains("writer job panicked"), "{name}: {error}");
                assert_eq!(rows(scratch), before, "{name}");
                assert!(!holds(writer, "own"), "{name}");
                listed(writer, "own");
            }
        });
    }
}

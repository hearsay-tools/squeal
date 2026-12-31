//! What the start of a session reads, in the transaction that registers it and
//! for its message (032-1018).
use super::*;
use crate::{
    consumers::{Facts, Key, Opened},
    lifecycle::{Offline, Open, Owner, Seed, Sides},
    writer::Effect,
};
use rusqlite::Result as Sql;
use squeal_hooks::{Hook, Lifecycle, Origin};

const FILES: usize = 5;

/// Reads what the header of a start reads, and proves what it can.
struct Header(Option<Instant>);
impl Seed for Header {
    type Data = usize;
    fn read(&self, tx: &Transaction<'_>, key: &Key) -> Sql<(Facts, usize)> {
        let store = squeal_store::Snapshot::borrowed(tx, Main);
        let rows = crate::context::inventory(tx, &store, &key.identity().worktree_id)?;
        Ok((Facts::new(1, Harness::ClaudeCode), rows.1.len()))
    }
    fn save(&self, tx: &Transaction<'_>, opened: &Opened, _: &usize) -> Sql<()> {
        let Some(read) = budget::within(self.0, || read(tx, &opened.consumer, 1, None))? else {
            return Ok(());
        };
        let fetched = cache::FETCHED.get();
        let (_, cold) = cache::scan(tx, &opened.consumer, None)?;
        cache::FETCHED.set(fetched);
        assert!(read.guard().same_digest(&cold.guard));
        Ok(())
    }
    fn by(&self) -> Option<Instant> {
        self.0
    }
}

struct Bed {
    s: Scratch,
    writers: Writers,
    root: std::path::PathBuf,
    _tmp: tempfile::TempDir,
}

impl Bed {
    fn new() -> Self {
        let (tmp, s, writers, db, ..) = fixture();
        let root = tmp.path().canonicalize().unwrap();
        let wt = squeal_keys::files::worktree_id(root.to_str().unwrap());
        for id in 2..2 + FILES {
            db.execute_batch(&format!(
                "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
                    VALUES ({id},'test','p','{id}.js','case',0,1);
                 INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
                    VALUES ('{wt}',{id},'pass','stale');
                 INSERT INTO main.test_file_keys VALUES ('{wt}','p','{id}.js','A',1,NULL);"
            ))
            .unwrap();
        }
        Self {
            s,
            writers,
            root,
            _tmp: tmp,
        }
    }

    /// Files fetched and counted by the writer since the last call.
    fn writer_read(&self) -> (usize, usize) {
        let job = Job::journal("other", Priority::Edit, |_, _| {
            let read = (cache::FETCHED.take(), cache::COUNTED.take());
            Ok((read, Effect::Settlement))
        });
        let end = Instant::now() + Duration::from_secs(5);
        match (self.writers.writer(Main).submit(job).unwrap()).wait_until(end) {
            Completion::Committed(read) => read,
            other => panic!("{other:?}"),
        }
    }

    fn open(&self, session: &str, by: Option<Instant>) -> Pin {
        let hook = Hook {
            harness: Harness::ClaudeCode,
            session: session.into(),
            agent: "main".into(),
            action: Lifecycle::Open {
                process: None,
                origin: Origin::Start {
                    source: Some("startup".into()),
                },
            },
        };
        let sides = Sides {
            code: None,
            not_measured: vec![],
            lint: false,
        };
        let owner = Owner::new(&self.s, &self.writers, |_, _| Ok(()));
        let end = Instant::now() + Duration::from_secs(5);
        let opened = owner.open(
            &self.root,
            Open::Request(&hook),
            Header(by),
            sides,
            &mut Offline,
            end,
        );
        let opened = opened.map_err(|e| format!("{e:?}")).unwrap().unwrap();
        assert_eq!(opened.data, Some(FILES));
        opened.opened.consumer
    }

    /// The same of the read for the message, on this thread.
    fn message_read(&self, pin: &Pin) -> (usize, usize) {
        cache::FETCHED.take();
        cache::COUNTED.take();
        writer::snapshot(&self.s, Main, |tx| {
            let store = squeal_store::Snapshot::borrowed(tx, Main);
            crate::context::inventory(tx, &store, &pin.key().identity().worktree_id)?;
            let read = read(tx, pin, 1, None)?;
            let took = (cache::FETCHED.take(), cache::COUNTED.take());
            let (_, cold) = cache::scan(tx, pin, None)?;
            assert!(read.guard().same_digest(&cold.guard));
            Ok(took)
        })
        .unwrap()
    }
}

/// Every result was read and counted in the registration, and then again for
/// the message that follows it.
#[test]
fn a_start_reads_and_counts_each_result_once() {
    let bed = Bed::new();
    bed.writer_read();
    let first = bed.open("first", None);
    assert_eq!(bed.writer_read(), (FILES, FILES));
    assert_eq!(bed.message_read(&first), (0, 0));
    let second = bed.open("second", None);
    assert_eq!(bed.writer_read(), (0, 0));
    assert_eq!(bed.message_read(&second), (0, 0));
    // The first session is still there, and reads its own rows.
    assert_eq!(bed.message_read(&first), (0, 0));
}

/// Then it opens as before, and its message reads the results.
#[test]
fn a_start_without_time_for_the_proof_opens_and_leaves_the_read() {
    let bed = Bed::new();
    bed.writer_read();
    let pin = bed.open("late", Some(Instant::now() - Duration::from_millis(1)));
    assert_eq!(bed.writer_read().1, FILES);
    assert_eq!(bed.message_read(&pin), (FILES, 0));
}

/// `squeal stop` and an update end the daemon. What came into the store until
/// the next one is read by its first start.
#[test]
fn a_start_after_another_daemon_reads_the_store_again() {
    let mut bed = Bed::new();
    bed.open("first", None);
    bed.open("second", None);
    bed.writer_read();
    let next = Writers::open(&bed.s).unwrap();
    drop(std::mem::replace(&mut bed.writers, next));
    let path = writer::snapshot(&bed.s, Main, |tx| Ok(tx.path().unwrap().to_owned())).unwrap();
    let sql = "UPDATE main.known_states SET outcome='fail',validity='current' WHERE check_id=2";
    let db = Connection::open(path).unwrap();
    assert_eq!(db.execute(sql, []).unwrap(), 1);
    bed.open("third", None);
    assert_eq!(bed.writer_read(), (FILES, FILES));
}

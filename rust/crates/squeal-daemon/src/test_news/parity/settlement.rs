//! Drive the receipt authority, not a hand-tagged settlement job.
mod ended;
mod jobs;
use super::*;
use crate::{
    receipts::{self, Authority, Route},
    settlement::{Action, Bundle, Held, Tests},
};
use squeal_hooks::Hook;

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

struct Case {
    scratch: Scratch,
    book: Authority<Held, ()>,
    pin: receipts::Pin,
    a: Pin,
    b: Pin,
    db: Connection,
    writers: Writers,
    _tmp: tempfile::TempDir,
}

impl Case {
    fn new() -> Self {
        let (tmp, scratch, writers, mut db, _, _) = fixture();
        let book = Authority::new(
            Route {
                server: "server".into(),
                root: tmp.path().to_str().unwrap().into(),
                registration: "reg".into(),
            },
            &writers,
        );
        let wt = book.worktree();
        let tx = db.transaction().unwrap();
        let [a, b] = ["a", "b"].map(|session| {
            consumers::open(
                &tx,
                &consumers::Key::new(wt, session, "main").unwrap(),
                &squeal_hooks::Origin::InTurn { primed: false },
                &consumers::Facts::new(1, Harness::OpenCode),
            )
            .unwrap()
            .consumer
        });
        tx.execute_batch(
            "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES
            (2,'setup','p','x.js','',0,1), (3,'test','p','x.js','retired',0,1);",
        )
        .unwrap();
        tx.execute(
            "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) VALUES
            (?1,1,'pass','stale'), (?1,2,'fail','current')",
            [wt],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES
            (?1,'p','x.js','A',1,NULL), (?1,'p','y.js','B',1,NULL)",
            [wt],
        )
        .unwrap();
        assert!(
            consumers::apply(
                &tx,
                &[b.patch(
                    &tx,
                    consumers::Change::Edits {
                        since: 3,
                        said: false
                    }
                )
                .unwrap()]
            )
            .unwrap()
        );
        tx.execute(
            "INSERT INTO meta(key,value) VALUES ('rekeyed.'||?, '{\"old\":[null,1]}')",
            [wt],
        )
        .unwrap();
        tx.commit().unwrap();
        let pin = book
            .enroll(Hook {
                harness: Harness::OpenCode,
                session: "a".into(),
                agent: "main".into(),
                action: a.generation().clone(),
            })
            .unwrap();
        Self {
            scratch,
            book,
            pin,
            a,
            b,
            db,
            writers,
            _tmp: tmp,
        }
    }

    fn action(&mut self, action: Action) {
        let guard = snapshot(&self.scratch, &self.a).guard().clone();
        self.pin = self
            .book
            .immediate(&self.pin, &self.a, action, deadline(), move |tx| {
                guard.revalidate(tx)
            })
            .unwrap();
    }

    fn settle(&mut self, bundle: Bundle) {
        let guard = snapshot(&self.scratch, &self.a).guard().clone();
        let lease = self.book.reserve(&self.pin, deadline()).unwrap();
        self.pin = self
            .book
            .silent(lease, bundle, 4, deadline(), move |tx| guard.revalidate(tx))
            .unwrap()
            .pin;
    }

    fn check(&self, fetched: usize, prior: Option<&[Guard; 2]>) -> [Guard; 2] {
        writer::snapshot(&self.scratch, Main, |tx| {
            let check = |pin: &Pin, index: usize| -> Result<Guard> {
                let warm = read(tx, pin, 5, None)?;
                let (_, cold) = cache::scan(tx, pin, None)?;
                assert_eq!(warm.rows.view, cold.view);
                assert_eq!(
                    warm.history_keys().iter().collect::<HashSet<_>>(),
                    cold.history_keys.iter().collect::<HashSet<_>>()
                );
                assert!(warm.guard().same_digest(&cold.guard));
                assert_eq!(warm.guard().digest, proof::digest(tx, pin, None, false)?);
                assert!(warm.guard().revalidate(tx)?);
                if let Some(old) = prior {
                    assert_eq!(
                        old[index].revalidate(tx)?,
                        old[index].same_digest(&cold.guard)
                    );
                }
                Ok(warm.guard().clone())
            };
            let a = check(&self.a, 0)?;
            assert_eq!(writer::epoch(tx).unwrap().refetched(), fetched);
            Ok([a, check(&self.b, 1)?])
        })
        .unwrap()
    }
}

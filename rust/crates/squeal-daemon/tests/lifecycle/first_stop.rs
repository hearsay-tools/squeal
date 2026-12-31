use super::*;

use lifecycle::Lines;
use std::{
    io::{ErrorKind, Write},
    os::unix::net::UnixStream,
};

fn lifetime(root: &Path, run: impl FnOnce(&Owner, &Writers, &Scratch, &Key)) {
    let scratch = Scratch::open(root).unwrap();
    let _guard = owner::acquire(&scratch);
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    run(&owner, &writers, &scratch, &key(root, "s", "main"));
    writers.close().unwrap();
}

fn absent(scratch: &Scratch, k: &Key) -> consumers::Absence {
    writer::snapshot(scratch, Main, |tx| k.absence(tx))
        .unwrap()
        .unwrap()
}

struct Binding<'a> {
    scratch: &'a Scratch,
    key: &'a Key,
    drained: bool,
    bound: Option<Pin>,
}
impl<'a> Binding<'a> {
    fn new(scratch: &'a Scratch, key: &'a Key) -> Self {
        Self {
            scratch,
            key,
            drained: false,
            bound: None,
        }
    }
}
impl Fence for Binding<'_> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, _: Instant) -> Result<(), Refusal> {
        assert!(matches!(scope, Scope::One(k) if k == self.key));
        assert!(!self.drained);
        self.drained = true;
        Ok(())
    }
    fn bind(&mut self, pin: &Pin) -> Result<(), Refusal> {
        assert!(self.drained && self.bound.is_none() && pin.key() == self.key);
        let lines =
            writer::snapshot(self.scratch, Main, |tx| lifecycle::lines(tx, pin, "sq")).unwrap();
        assert!(lines.code.unwrap().contains("sq code"));
        assert!(lines.lint.is_some());
        for side in [Code, Lint] {
            assert_eq!(
                scalar(
                    self.scratch,
                    side,
                    "SELECT count(*) FROM meta WHERE key LIKE 'dev-surface:%'"
                ),
                1
            );
        }
        self.bound = Some(pin.clone());
        Ok(())
    }
    fn departed(&mut self, _: &[Pin]) -> Result<(), Refusal> {
        panic!("no departure")
    }
}

fn decide(
    tx: &Transaction<'_>,
    _: &Header,
    opened: &Opened,
    data: &i64,
    lines: &Lines,
) -> Sql<String> {
    let pin = &opened.consumer;
    assert!(pin.current(tx)? && !opened.kept && opened.removed.is_empty());
    assert!(pin.read(tx, Slot::RegistrationOwed)?.stored().is_none());
    assert_eq!(*data, 0);
    let header: String = tx.query_row(
        "SELECT value FROM meta WHERE key=?",
        [format!("header:{}", pin.generation().0)],
        |r| r.get(0),
    )?;
    assert_eq!(header, "0");
    let failure = pin.view(tx)?.told(1).unwrap().fingerprint.unwrap();
    Ok(format!(
        "{}: {failure}\n{}",
        pin.generation().0,
        lines.code.as_deref().unwrap()
    ))
}

#[test]
fn a_stale_marker_does_not_fence_a_successor_but_a_damaged_current_one_does() {
    with_owner(|_, writers, scratch, k| {
        let key = k.clone();
        write(writers, Main, move |tx| {
            let old = register(tx, &key)?.opened.consumer;
            assert!(old.end(tx, 77)?);
            let pin = register(tx, &key)?.opened.consumer;
            tx.execute(
                "INSERT INTO meta VALUES (?, '1')",
                [format!("dev.unfinished-stop:{}", old.generation().0)],
            )?;
            assert!(pin.current(tx)?);
            tx.execute(
                "INSERT INTO meta VALUES (?, CAST(x'ff' AS TEXT))",
                [format!("dev.unfinished-stop:{}", pin.generation().0)],
            )?;
            assert!(pin.current(tx).is_err());
            assert!(pin.view(tx).is_err());
            assert!(pin.harness(tx).is_err());
            assert!(pin.end(tx, 77).is_err());
            Ok(())
        });
        writer::snapshot(scratch, Main, |tx| {
            assert!(k.resolve(tx).is_err());
            assert!(k.absence(tx)?.is_none());
            Ok(())
        })
        .unwrap();
    });
}

#[test]
fn one_seed_and_reply_roll_back_together_but_output_loss_cannot_undo_success() {
    if crate::isolate_handoff() {
        return;
    }
    let (dir, _) = fixture();
    let root = dir.path().canonicalize().unwrap();
    let mut paid = None;
    lifetime(&root, |owner, writers, scratch, k| {
        counted(writers, k);
        let wt = k.identity().worktree_id.clone();
        write(writers, Main, move |tx| {
            tx.execute_batch(
                "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
                VALUES(1,'test','app','x','red',0,1)",
            )?;
            tx.execute(
                "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,fingerprint)
                VALUES(?,1,'fail','current','A')",
                [&wt],
            )?;
            Ok(())
        });
        let original = absent(scratch, k);
        let mut fence = Binding::new(scratch, k);
        let refuse = owner.first_stop(
            &root,
            k,
            &original,
            77,
            "sq",
            policy(),
            &mut fence,
            deadline(),
            |plan| {
                assert!(matches!(
                    owner.exclusive(deadline(), || Ok(())),
                    Err(Refusal::Busy)
                ));
                assert!(plan.render("sq")?.code.unwrap().contains("sq code"));
                Ok((
                    Header,
                    |tx: &Transaction<'_>,
                     seed: &Header,
                     opened: &Opened,
                     data: &i64,
                     lines: &Lines| {
                        decide(tx, seed, opened, data, lines)?;
                        Err::<(), _>(rusqlite::Error::InvalidQuery)
                    },
                ))
            },
        );
        assert!(matches!(refuse, Err(Refusal::Failed)));
        assert!(fence.drained && fence.bound.is_none());
        assert!(original == absent(scratch, k));
        for table in [
            "consumers",
            "consumer_views",
            "meta WHERE key NOT LIKE 'states-marker.%'",
        ] {
            assert_eq!(
                scalar(scratch, Main, &format!("SELECT count(*) FROM {table}")),
                0
            );
        }
        for side in [Code, Lint] {
            assert_eq!(
                scalar(
                    scratch,
                    side,
                    "SELECT count(*) FROM meta WHERE key NOT LIKE 'pass:%'"
                ),
                0
            );
        }
        let mut fence = Binding::new(scratch, k);
        let (opened, reply) = owner
            .first_stop(
                &root,
                k,
                &original,
                77,
                "sq",
                policy(),
                &mut fence,
                deadline(),
                |_| Ok((Header, decide)),
            )
            .unwrap();
        let pin = opened.consumer;
        assert!(fence.bound.as_ref() == Some(&pin));
        assert_eq!(
            reply,
            format!(
                "{}: A\nComplexity: 0 functions over 20; sq code lists them.",
                pin.generation().0
            )
        );
        let (mut output, reader) = UnixStream::pair().unwrap();
        drop(reader);
        assert_eq!(
            output.write_all(reply.as_bytes()).unwrap_err().kind(),
            ErrorKind::BrokenPipe
        );
        paid = Some(pin);
    });
    lifetime(&root, |owner, _, scratch, k| {
        for _ in 0..2 {
            owner
                .exclusive(deadline(), || {
                    writer::snapshot(scratch, Main, |tx| {
                        let pin = k.resolve(tx)?.unwrap();
                        assert!(paid.as_ref() == Some(&pin));
                        assert_eq!(
                            pin.view(tx)?.told(1).unwrap().fingerprint.as_deref(),
                            Some("A")
                        );
                        assert!(pin.read(tx, Slot::RegistrationOwed)?.stored().is_none());
                        assert!(lifecycle::lines(tx, &pin, "sq")?.code.is_some());
                        Ok(())
                    })
                    .unwrap();
                    Ok(())
                })
                .unwrap();
        }
    });
}

#[path = "first_stop_cuts.rs"]
mod cuts;

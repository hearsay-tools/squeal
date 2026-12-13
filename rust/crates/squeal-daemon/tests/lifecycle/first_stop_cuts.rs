use super::*;
use std::{env, thread};

fn aba(writers: &Writers, k: &Key) {
    let key = k.clone();
    write(writers, Main, move |tx| {
        let pin = register(tx, &key)?.opened.consumer;
        assert!(pin.end(tx, 77)?);
        Ok(())
    });
}

struct Race<'a>(&'a Writers);
impl Fence for Race<'_> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, _: Instant) -> Result<(), Refusal> {
        let Scope::One(k) = scope else {
            panic!("wrong scope")
        };
        aba(self.0, k);
        Ok(())
    }
    fn bind(&mut self, _: &Pin) -> Result<(), Refusal> {
        panic!("stale bind")
    }
    fn departed(&mut self, _: &[Pin]) -> Result<(), Refusal> {
        panic!("no departure")
    }
}

fn accept(_: &Transaction<'_>, _: &Header, _: &Opened, _: &i64, _: &Lines) -> Sql<()> {
    Ok(())
}

#[test]
fn same_ms_open_and_end_before_drain_during_drain_and_before_main() {
    let (dir, _) = fixture();
    let root = dir.path().canonicalize().unwrap();
    lifetime(&root, |owner, writers, scratch, k| {
        aba(writers, k);
        let prior = absent(scratch, k);
        aba(writers, k);
        let mut fence = Binding::new(scratch, k);
        let before = owner.first_stop(
            &root,
            k,
            &prior,
            77,
            "sq",
            policy(),
            &mut fence,
            deadline(),
            |_| Ok((Header, accept)),
        );
        assert!(matches!(before, Err(Refusal::Conflict)));
        assert!(!fence.drained);
        let during = owner.first_stop(
            &root,
            k,
            &absent(scratch, k),
            77,
            "sq",
            policy(),
            &mut Race(writers),
            deadline(),
            |_| Ok((Header, accept)),
        );
        assert!(matches!(during, Err(Refusal::Conflict)));
        let after = owner.first_stop(
            &root,
            k,
            &absent(scratch, k),
            77,
            "sq",
            policy(),
            &mut fence,
            deadline(),
            |_| {
                aba(writers, k);
                Ok((Header, accept))
            },
        );
        assert!(matches!(after, Err(Refusal::Failed)));
        assert!(fence.drained && fence.bound.is_none());
        assert_eq!(scalar(scratch, Main, "SELECT count(*) FROM consumers"), 0);
        for side in [Code, Lint] {
            assert_eq!(scalar(scratch, side, "SELECT count(*) FROM meta"), 0);
        }
    });
}

const ROOT: &str = "SQUEAL_TEST_FIRST_STOP_ROOT";
const CUT: &str = "SQUEAL_TEST_FIRST_STOP_CUT";
const STAMPS: &str = "SELECT count(*) FROM meta WHERE key LIKE 'dev-surface:%'";

// Stop after each committed prefix by forcing the next job to fail. Exit
// without closing writers or dropping lifetime, then recover in the parent.
fn interrupt(root: &Path, cut: usize) {
    lifetime(root, |owner, writers, scratch, k| {
        let mut fence = Binding::new(scratch, k);
        let result = owner.first_stop(
            root,
            k,
            &absent(scratch, k),
            77,
            "sq",
            policy(),
            &mut fence,
            deadline(),
            |_| {
                match cut {
                    0 => counted(writers, k), // Code's guarded pass changed.
                    1 => {
                        let wt = k.identity().worktree_id.clone();
                        write(writers, Lint, move |tx| {
                            tx.execute(
                                "INSERT INTO meta VALUES (?,?)",
                                (format!("lint-told:{wt}:s:main"), "newer"),
                            )?;
                            Ok(())
                        });
                    }
                    2 => (),
                    _ => unreachable!(),
                }
                Ok((
                    Header,
                    move |tx: &Transaction<'_>, _: &Header, opened: &Opened, _: &i64, _: &Lines| {
                        if cut == 2 {
                            // A colliding record makes final publication fail after
                            // both side commits. Its existence must not imply success.
                            tx.execute(
                                "INSERT INTO meta VALUES (?,?)",
                                (
                                    format!(
                                        "dev.lifecycle-lines:{}",
                                        opened.consumer.generation().0
                                    ),
                                    "[null,null]",
                                ),
                            )?;
                        }
                        Ok(())
                    },
                ))
            },
        );
        let expected = if cut == 2 {
            Refusal::Failed
        } else {
            Refusal::Conflict
        };
        assert!(matches!(result, Err(e) if e == expected));
        assert!(fence.drained && fence.bound.is_none());
        std::process::exit(77);
    });
}

#[test]
fn no_partial_registration_survives_as_a_usable_pin_after_process_exit() {
    if let Some(root) = env::var_os(ROOT) {
        return interrupt(Path::new(&root), env::var(CUT).unwrap().parse().unwrap());
    }
    for cut in 0..=2 {
        let (dir, _) = fixture();
        let root = dir.path().canonicalize().unwrap();
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", thread::current().name().unwrap(), "--nocapture"])
            .env_clear()
            .env(ROOT, &root)
            .env(CUT, cut.to_string())
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(12);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() >= end {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("child timeout");
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(child.wait().unwrap().code(), Some(77));
        lifetime(&root, |owner, _, scratch, k| {
            assert_eq!(scalar(scratch, Main, "SELECT count(*) FROM consumers"), 1);
            assert_eq!(
                scalar(
                    scratch,
                    Main,
                    "SELECT count(*) FROM meta WHERE key LIKE 'dev.unfinished-stop:%'"
                ),
                1
            );
            assert_eq!(scalar(scratch, Code, STAMPS), i64::from(cut >= 1));
            assert_eq!(scalar(scratch, Lint, STAMPS), i64::from(cut >= 2));
            writer::snapshot(scratch, Main, |tx| {
                assert!(k.resolve(tx).is_err());
                assert!(k.absence(tx)?.is_none());
                assert!(consumers::preflight(tx, k, None, Harness::ClaudeCode).is_err());
                assert!(consumers::candidates(tx, &k.identity().worktree_id).is_err());
                Ok(())
            })
            .unwrap();
            let mut fence = Binding::new(scratch, k);
            let restore = owner.open(
                &root,
                Open::Request(&start("compact")),
                Header,
                policy(),
                &mut fence,
                deadline(),
            );
            assert!(restore.is_err());
            assert!(!fence.drained && fence.bound.is_none());
        });
    }
}

use super::*;
use rusqlite::{Result, Transaction};
use squeal_daemon::{
    launch::ServerGuard,
    ledger,
    writer::{self, Completion, Job, Priority, Writers},
};
use squeal_store::StoreKind;

impl Fixture {
    fn job<T: Send + 'static>(&self, job: Job<T>) -> T {
        let _guard = ServerGuard::acquire(&self.scratch).unwrap();
        let w = Writers::open(&self.scratch).unwrap();
        let mut ticket = w.writer(StoreKind::Main).submit(job).unwrap();
        let by = end();
        loop {
            match ticket.poll() {
                Some(Completion::Committed(v)) => {
                    w.close().unwrap();
                    return v;
                }
                Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                    panic!("{error}")
                }
                None => {
                    assert!(Instant::now() < by);
                    std::thread::sleep(Duration::from_millis(2))
                }
            }
        }
    }
    fn write<T: Send + 'static>(
        &self,
        f: impl Fn(&Transaction<'_>, &str) -> Result<T> + Send + 'static,
    ) -> T {
        let root = self.env.root().to_str().unwrap().to_owned();
        self.job(Job::new(worktree_id(&root), Priority::Edit, move |tx| {
            f(tx, &root)
        }))
    }
    fn legacy(&self, raw: &'static str) {
        self.write(move |tx, root| {
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                (format!("daemon-stopped:{}", worktree_id(root)), raw),
            )
        });
    }
    fn stored(&self) -> Option<String> {
        use rusqlite::OptionalExtension;
        let key = format!(
            "daemon-stopped:{}",
            worktree_id(self.env.root().to_str().unwrap())
        );
        writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
            tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
                .optional()
        })
        .unwrap()
    }
    fn cas(&self) -> Decision {
        preflight(&self.scratch, &self.env, 100_000, end(), |change| {
            Ok(self.job(change.job()))
        })
        .unwrap()
    }
}

#[test]
fn rowless_legacy_uses_main_writer_and_does_not_clear_a_replacement() {
    if crate::isolate_handoff() {
        return;
    }
    let f = Fixture::new();
    f.legacy(r#"{"at":1,"tree":null}"#);
    assert_eq!(f.cas(), STOP);
    assert_eq!(
        f.stored().unwrap(),
        format!(r#"{{"at":1,"tree":"{}"}}"#, f.print())
    );
    assert_eq!(f.check().unwrap(), STOP);
    fs::write(f.env.root().join("edit"), "1").unwrap();
    let result = preflight(&f.scratch, &f.env, 100_000, end(), |change| {
        f.legacy(HELD);
        assert!(!f.job(change.job()));
        Ok(false)
    });
    assert_eq!(result.unwrap(), UNTIL);
    assert_eq!(f.stored().unwrap(), HELD);
    f.legacy(OLD);
    assert_eq!(f.cas(), Decision::Open);
    assert_eq!(f.stored(), None);
}

#[test]
fn file_shadows_legacy_until_an_authorized_commit_clears_both() {
    if crate::isolate_handoff() {
        return;
    }
    let f = Fixture::new();
    f.legacy(OLD);
    f.mark(HELD);
    assert_eq!(f.check().unwrap(), UNTIL);
    f.mark(OLD);
    let result = preflight(&f.scratch, &f.env, 100_000, end(), |_| {
        Err(io::Error::other("ambiguous"))
    });
    assert!(result.is_err());
    assert_eq!(fs::read_to_string(f.path()).unwrap(), OLD);
    assert_eq!(f.stored().unwrap(), OLD);
    assert_eq!(f.cas(), Decision::Open);
    assert_eq!(f.stored(), None);
    assert!(!f.path().exists());
}

#[test]
fn heartbeat_must_be_strictly_newer_and_only_fresh_while_registered() {
    if crate::isolate_handoff() {
        return;
    }
    let f = Fixture::new();
    f.write(|tx, root| {
        ledger::register(tx, root, &format!("{root}/.git"), true, 1)?;
        tx.execute("UPDATE worktrees SET daemon_heartbeat_at=10", [])
    });
    f.legacy(OLD);
    let result = preflight(&f.scratch, &f.env, 100_000, end(), |change| {
        f.write(|tx, _| tx.execute("UPDATE worktrees SET daemon_heartbeat_at=11", []));
        let changed = f.job(change.job());
        assert!(!changed);
        Ok(changed)
    });
    assert_eq!(result.unwrap(), Decision::Open);
    assert_eq!(f.stored().unwrap(), OLD);
    f.legacy(HELD);
    assert_eq!(f.check().unwrap(), UNTIL);
    let socket = f.scratch.socket().unwrap();
    f.write(move |tx, _| {
        tx.execute(
            "UPDATE worktrees SET daemon_socket=?,daemon_heartbeat_interval_ms=5000,
         daemon_started_at=1,daemon_version='test',daemon_heartbeat_at=90000",
            [socket.to_str().unwrap()],
        )
    });
    assert_eq!(f.check().unwrap(), Decision::Fresh);
    assert_eq!(
        preflight(&f.scratch, &f.env, 100_001, end(), |_| panic!()).unwrap(),
        UNTIL
    );
    assert_eq!(f.stored().unwrap(), HELD);
    f.write(|tx, _| tx.execute("UPDATE worktrees SET root='wrong'", []));
    assert!(f.check().is_err());
}

#[test]
fn a_foreign_main_writer_cannot_settle_even_an_identical_legacy_row() {
    if crate::isolate_handoff() {
        return;
    }
    let f = Fixture::new();
    let other = Fixture::new();
    f.legacy(OLD);
    let id = worktree_id(f.env.root().to_str().unwrap());
    other.write(move |tx, _| {
        tx.execute(
            "INSERT INTO meta(key,value) VALUES (?,?)",
            (format!("daemon-stopped:{id}"), OLD),
        )
    });
    let result = preflight(&f.scratch, &f.env, 100_000, end(), |change| {
        other.write(move |tx, _| {
            assert!(change.apply(tx).is_err());
            Ok(())
        });
        Err(io::Error::other("wrong authority"))
    });
    assert!(result.is_err());
    assert_eq!(f.stored().unwrap(), OLD);
}

#[test]
fn paid_edits_warn_each_time_but_read_only_registration_and_recovery_do_not() {
    use squeal_daemon::{
        consumers::{self, Key},
        context::External,
    };
    use squeal_hooks::Harness;
    use squeal_keys::volatile::VtPattern;
    let f = Fixture::new();
    let pin = f.write(|tx, root| {
        let id = ledger::register(tx, root, &format!("{root}/.git"), true, 1)?;
        let key = Key::new(&id, "paid", "main")?;
        Ok(consumers::open_at_stop(tx, &key, &consumers::Facts::new(1, Harness::Codex))?.unwrap())
    });
    let line = |presence, showing| {
        let ext = External::acquire(
            &f.scratch,
            &f.env,
            100_000,
            None,
            presence,
            VtPattern::Node24_21,
            end(),
        )
        .unwrap();
        writer::snapshot(&f.scratch, StoreKind::Main, |tx| {
            let (warning, patch) = ext.warning(
                tx,
                &pin,
                &ext.status(tx, &pin, None)?,
                None,
                &"squeal".into(),
                showing,
            )?;
            assert!(patch.is_none());
            Ok(warning.line.map(|line| line.to_string_lossy().into_owned()))
        })
        .unwrap()
    };
    let dead = Down {
        died: Some(vec![]),
        ..Down::default()
    };
    let unavailable = |edit| {
        Decision::Open
            .after(100_000, Ensure::Unavailable, dead.clone(), edit)
            .unwrap()
    };
    for _ in 0..2 {
        assert_eq!(
            line(unavailable(Some(dead.clone())), true).unwrap(),
            "Not validated: no daemon is running; any change this call made has no result."
        );
    }
    let no_header = line(unavailable(Some(dead.clone())), false).unwrap();
    assert!(no_header.contains("died without shutting down"));
    assert_eq!(no_header.matches("`squeal start`").count(), 1);
    let hung = Down {
        since: Some(1),
        heartbeat_late: Some(99_999.),
        ..Down::default()
    };
    let late = line(unavailable(Some(hung)), false).unwrap();
    assert!(late.contains("heartbeat is late") && !late.contains("died"));
    assert_eq!(line(unavailable(None), false), None);
    assert_eq!(
        line(Decision::Open.seed(100_000, dead.clone()).unwrap(), false),
        None
    );
    assert_eq!(
        line(
            STOP.after(100_000, Ensure::Skipped, dead.clone(), Some(dead))
                .unwrap(),
            false
        ),
        None
    );
}

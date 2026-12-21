//! 032-393 (032 D15, decision 22294): the serving registration time ends a
//! consumer's told-start grace, as 0.1.812's first heartbeat did, and changes
//! nothing else. The row is written here with plain SQL, the way
//! `ledger::serving` stores it, so these cases also run against the base.
use super::*;
use rusqlite::types::Value as Sql;
use squeal_daemon::{
    consumers::{Key, Slot},
    context::{self, External},
    hook_registration::{self, Inputs, before_engine},
    lifecycle::{Offline, Owner},
    writer::snapshot,
};
use squeal_hooks::{Harness, Hook, Lifecycle, Origin};
use squeal_keys::volatile::VtPattern;
use squeal_text::daemon::Daemon;

const UNTIL: &str = r#"{"at":11,"tree":null,"untilStart":true}"#;
const ORDINARY: &str = r#"{"at":11,"tree":null}"#;

struct Told {
    _dir: tempfile::TempDir,
    s: Scratch,
    root: PathBuf,
    id: String,
    guard: ServerGuard,
    writers: Writers,
    key: Key,
}

/// A consumer told a start at 10, as SessionStart stores it, then a stop
/// mark at 11 and no hook in between.
fn told(stop: &str) -> Told {
    let (_dir, s, root) = fixture();
    let settings = settings(&root);
    let guard = ServerGuard::acquire(&s).unwrap();
    let writers = Writers::open(&s).unwrap();
    let name = root.to_str().unwrap().to_string();
    let id = write(&writers, move |tx| {
        ledger::register(tx, &name, &format!("{name}/.git"), true, 1)
    });
    let key = Key::new(&id, "s", "main").unwrap();
    let owner = Owner::new(&s, &writers, context::forget);
    let hook = Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some("startup".into()),
            },
        },
    };
    let history = History::private(&s, &root, &guard, 10, end()).unwrap();
    before_engine(&s, &settings, |env| {
        let inputs = Inputs {
            scratch: &s,
            env,
            presence: history.seed().unwrap(),
        };
        hook_registration::handle(&owner, &mut Offline, &root, &hook, 10, Some(inputs), end())
    })
    .unwrap();
    drop(history);
    mark(&s, &root, stop);
    Told {
        _dir,
        s,
        root,
        id,
        guard,
        writers,
        key,
    }
}

impl Told {
    fn put(&self, worktree: &str, value: Sql) {
        let key = format!("dev.ledger.{worktree}.serving");
        write(&self.writers, move |tx| {
            tx.execute(
                "INSERT INTO meta(key,value) VALUES (?1,?2)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                (&key, &value),
            )
        });
    }

    /// The pinned header and the raw `daemon` JSON at `now`.
    fn header(&self, now: i64) -> (squeal_text::daemon::Down, squeal_json::Value) {
        let history = History::private(&self.s, &self.root, &self.guard, now, end()).unwrap();
        let live = history.after(now, Ensure::Skipped, false).unwrap();
        let got = before_engine(&self.s, &settings(&self.root), |env| {
            let ext = External::acquire(&self.s, env, now, None, live, VtPattern::Node24_21, end())
                .unwrap();
            Ok(snapshot(&self.s, StoreKind::Main, |tx| {
                let pin = self.key.resolve(tx)?.unwrap();
                assert_eq!(
                    pin.read(tx, Slot::Liveness)?.stored().unwrap()["startingSince"].as_i64(),
                    Some(10)
                );
                let status = ext.status(tx, &pin, None)?;
                let Some(Daemon::Down(header)) = status.header.daemon else {
                    panic!("{:?}", status.raw)
                };
                Ok((header, status.raw["daemon"].clone()))
            })
            .unwrap())
        })
        .unwrap();
        history.recheck(now).unwrap();
        got
    }

    fn graced(&self, now: i64) -> bool {
        let (header, _) = self.header(now);
        match header.starting_since {
            Some(10.) => {
                assert!(!header.stopped && !header.until_start);
                true
            }
            None => {
                assert!(header.stopped, "{header:?}");
                false
            }
            other => panic!("{other:?}"),
        }
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        let _ = fs::remove_file(mark_path(&self.s, &self.root));
    }
}

fn mark_path(s: &Scratch, root: &Path) -> PathBuf {
    let digest = sha256_hex(&[
        s.clone_id().as_bytes(),
        b"\0",
        worktree_id(root.to_str().unwrap()).as_bytes(),
    ]);
    s.socket()
        .unwrap()
        .with_file_name(format!("stop-{digest}.json"))
}

/// Red before 393: grace hid the held stop for the full 10 s.
#[test]
fn a_registration_at_or_after_the_told_start_ends_grace_for_both_stops() {
    for stop in [UNTIL, ORDINARY] {
        for at in [10, 11, 5_000] {
            let t = told(stop);
            assert!(t.graced(11), "no witness keeps grace");
            t.put(&t.id, Sql::Text(at.to_string()));
            assert!(!t.graced(11), "{stop} witness {at}");
            let (header, _) = t.header(11);
            assert_eq!(header.until_start, stop == UNTIL);
            assert_eq!(header.since, None, "never a heartbeat");
            drop(t);
        }
    }
}

#[test]
fn an_earlier_sibling_missing_or_malformed_witness_keeps_grace() {
    let t = told(UNTIL);
    let other = worktree_id("/elsewhere/work");
    let bad = [
        Sql::Text("9".into()),
        Sql::Text(String::new()),
        Sql::Text("abc".into()),
        Sql::Text("-11".into()),
        Sql::Text("011".into()),
        Sql::Text(" 11".into()),
        Sql::Text("11.0".into()),
        Sql::Text("9007199254740992".into()),
        Sql::Text("1".repeat(17)),
        Sql::Text("1".repeat(5000)),
    ];
    // Main's `meta` is STRICT `value TEXT NOT NULL`: non-text rows cannot
    // exist there. `ledger::serving`'s unit tests cover them on a loose table.
    for value in bad {
        t.put(&t.id, value.clone());
        assert!(t.graced(11), "{value:?}");
        assert!(!t.graced(10_011), "grace still ends on time: {value:?}");
    }
    write(&t.writers, |tx| {
        tx.execute("DELETE FROM meta WHERE key GLOB 'dev.ledger.*.serving'", [])
    });
    t.put(&other, Sql::Text("11".into()));
    assert!(t.graced(11), "a sibling's registration proves nothing here");
    t.put(&t.id, Sql::Text("11".into()));
    assert!(!t.graced(11));
}

/// Eligibility, the guards, `since` and JSON are as without the witness.
#[test]
fn the_witness_changes_no_stop_decision_guard_or_json() {
    for stop in [UNTIL, ORDINARY] {
        let t = told(stop);
        let before = History::private(&t.s, &t.root, &t.guard, 11, end()).unwrap();
        let guard = before.main_guard().unwrap();
        let (_, plain) = t.header(11);
        // Newer than the ordinary mark: a heartbeat there would void it.
        t.put(&t.id, Sql::Text("50".into()));
        before.recheck(11).unwrap();
        let unchanged = write(&t.writers, move |tx| guard.revalidate(tx));
        assert!(unchanged, "the guard compares no witness");
        let after = History::private(&t.s, &t.root, &t.guard, 60, end()).unwrap();
        assert_eq!(after.decision(), before.decision());
        assert_eq!(
            after.decision(),
            Decision::Stopped {
                until_start: stop == UNTIL
            }
        );
        let (_, witnessed) = t.header(11);
        assert_eq!(witnessed, plain, "the same daemon JSON");
        assert_eq!(witnessed["since"], squeal_json::Value::Null);
        drop((before, after));
    }
}

/// A told start nobody registered for keeps its grace, then the stop shows.
#[test]
fn a_start_with_no_registration_keeps_its_grace_until_ten_seconds() {
    let t = told(UNTIL);
    assert!(t.graced(11));
    assert!(t.graced(10_010));
    assert!(!t.graced(10_011));
    let (header, _) = t.header(10_011);
    assert!(header.until_start);
}

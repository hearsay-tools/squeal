use super::*;

use native::Stamp;
use squeal_daemon::{
    consumers,
    launch::ServerGuard,
    writer::{Completion, Job, Priority, Writers},
};
use std::{os::unix::fs::PermissionsExt, path::PathBuf, thread};

struct Case {
    root: PathBuf,
    scratch: Scratch,
    _dir: tempfile::TempDir,
}

impl Case {
    fn new(policy: &str) -> Self {
        let tmp = repo();
        let root = tmp.path().join("repo").canonicalize().unwrap();
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        let scratch = Scratch::initialize(&root).unwrap();
        Self {
            root,
            scratch,
            _dir: tmp,
        }
    }

    fn write<T: Send + 'static>(&self, store: StoreKind, job: Job<T>) {
        let _guard = ServerGuard::acquire(&self.scratch).unwrap();
        let writers = Writers::open(&self.scratch).unwrap();
        let mut ticket = writers.writer(store).submit(job).unwrap();
        writers.close().unwrap();
        assert!(matches!(ticket.poll(), Some(Completion::Committed(_))));
    }

    fn sql(&self, store: StoreKind, sql: &str) {
        let sql = sql.replace(
            "@id",
            &worktree_id_of_real_path(self.root.to_str().unwrap()),
        );
        self.write(
            store,
            Job::new("fixture", Priority::Edit, move |tx| tx.execute_batch(&sql)),
        );
    }

    fn register(&self, agent: &str, harness: Harness) -> Stamp {
        let k = key(&self.root, agent);
        self.write(
            StoreKind::Main,
            Job::new("register", Priority::Edit, move |tx| {
                let mut facts = consumers::Facts::new(now(), harness);
                facts.head = Some("a".repeat(40).into());
                let pin =
                    consumers::open(tx, &k, &Origin::Start { source: None }, &facts)?.consumer;
                let active = consumers::Turn {
                    idle: None,
                    holds: 0,
                };
                assert!(consumers::apply(
                    tx,
                    &[
                        pin.read(tx, Slot::RegistrationOwed)?.clear(),
                        pin.patch(tx, consumers::Change::Turn(active))?
                    ]
                )?);
                Ok(())
            }),
        );
        self.stamp(agent, harness)
    }

    fn stamp(&self, agent: &str, harness: Harness) -> Stamp {
        writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
            let k = key(&self.root, agent);
            consumers::preflight(tx, &k, k.resolve(tx)?.as_ref(), harness)
        })
        .unwrap()
        .unwrap()
    }

    fn client(&self) -> Client {
        private(&self.scratch, &self.root)
    }
}

fn main_stop(active: bool) -> Hook {
    Hook {
        harness: Harness::Codex,
        ..event(
            "main",
            None,
            Event::Stop {
                active,
                guarded: false,
            },
        )
    }
}

#[test]
fn launch_eligible_stop_refuses_without_contact_or_end() {
    if crate::isolate_handoff() {
        return;
    }
    let c = Case::new(r#"{"complexity":{"enabled":false}}"#);
    let stamp = c.register("main", Harness::Codex);
    let read = || {
        writer::snapshot(&c.scratch, StoreKind::Main, |tx| {
            let pin = key(&c.root, "main").resolve(tx)?.unwrap();
            let last: i64 =
                tx.query_row("SELECT last_seen_at FROM consumers", [], |row| row.get(0))?;
            Ok((
                pin.turn_stamp(tx)?,
                pin.turn(tx)?,
                last,
                pin.read(tx, Slot::RegistrationOwed)?.stored().cloned(),
            ))
        })
        .unwrap()
    };
    let before = read();
    assert_eq!(
        c.client()
            .admit(None, Prior::Expected(stamp), main_stop(false), &CANCELLED)
            .err(),
        Some(Error::Refused(Refusal::Unavailable))
    );
    assert!(read() == before);
    assert!(!c.scratch.socket().unwrap().exists());
}

#[test]
fn git_yields_lifetime_to_record_wait_and_rejects_replaced_generation_or_turn() {
    if crate::isolate_handoff() {
        return;
    }
    for change in ["generation", "turn", "record", "unrecorded"] {
        let c = Case::new(
            r#"{"complexity":{"enabled":false},"checks":[{"name":"suite","runner":"vitest","at":"stop"}]}"#,
        );
        let stamp = c.register("main", Harness::Codex);
        c.sql(StoreKind::Main, PENDING);
        let mut client = c.client();
        let dir = c.root.parent().unwrap();
        client.settings.git = dir.join("git");
        fs::write(
            &client.settings.git,
            r#"#!/bin/sh
mkdir ../entered || exit 1
n=0
while ! test -f ../released; do
    n=$((n+1))
    test "$n" -le 80 || exit 1
    sleep 0.01
done
exec /usr/bin/git "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(&client.settings.git, fs::Permissions::from_mode(0o700)).unwrap();
        thread::scope(|scope| {
            let start = Instant::now();
            let prior = Prior::Expected(stamp.clone());
            let fast = scope.spawn(move || client.admit(None, prior, main_stop(true), &CANCELLED));
            wait(|| dir.join("entered").exists() || fast.is_finished());
            assert!(dir.join("entered").exists(), "missing Git gate");
            match change {
                "generation" => {
                    assert!(c.register("main", Harness::Codex).generation != stamp.generation)
                }
                "turn" => {
                    let hook = Hook {
                        harness: Harness::Codex,
                        ..event("main", None, Event::Prompt { interactive: true })
                    };
                    let prompt = c
                        .client()
                        .admit(None, Prior::Expected(stamp.clone()), hook, &CANCELLED)
                        .unwrap();
                    assert!(matches!(prompt.reply(), HookReply::Answer { .. }));
                }
                "unrecorded" => (),
                _ => {
                    let hook = Hook {
                        harness: Harness::Codex,
                        ..event("main", None, Event::StopSlow { guarded: false })
                    };
                    let (_, record) = c
                        .client()
                        .prelude(
                            Operation::RecordWait {
                                engine: None,
                                expected: stamp.clone(),
                            },
                            hook,
                            &CANCELLED,
                        )
                        .unwrap();
                    assert!(record.as_ref() == Some(&stamp));
                }
            }
            let next = c.stamp("main", Harness::Codex);
            fs::write(dir.join("released"), "").unwrap();
            let answer = fast.join().unwrap();
            if change == "unrecorded" {
                // The same dirty tree and pending group would hold without
                // the concurrent record. The first Fast entry must wait.
                let answer = answer.unwrap();
                assert!(start.elapsed() >= Duration::from_millis(490));
                assert!(matches!(
                    answer.reply(),
                    HookReply::Answer {
                        report: None,
                        answer: Answer::Block(_),
                        ..
                    }
                ));
            } else if change == "record" {
                let answer = answer.unwrap();
                assert!(matches!(
                    answer.reply(),
                    HookReply::Answer {
                        report: None,
                        answer: Answer::Silent,
                        ..
                    }
                ));
                let turn = writer::snapshot(&c.scratch, StoreKind::Main, |tx| {
                    key(&c.root, "main").resolve(tx)?.unwrap().turn(tx)
                })
                .unwrap();
                assert!(turn.idle.unwrap().handoff_at.is_some());
                assert_eq!(turn.holds, 0);
            } else {
                if change == "turn" {
                    assert!(next.generation == stamp.generation && next.turn > stamp.turn);
                }
                assert!(next != stamp);
                assert_eq!(answer.err(), Some(Error::Refused(Refusal::Conflict)));
                assert!(c.stamp("main", Harness::Codex) == next);
            }
        });
    }
}

const PENDING: &str =
    "INSERT INTO main.test_file_keys VALUES('@id','app','x.test.mjs','K',0,'queued');";

#[path = "child.rs"]
mod child;

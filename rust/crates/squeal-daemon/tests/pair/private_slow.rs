use super::*;
use crate::{
    consumers::{self, Key, Slot},
    launch::ServerGuard,
    socket::{
        self,
        native::{Operation, Prior},
        pair::fixture::Fixture,
    },
    writer::{self, Completion, Job, Priority, Writers},
};
use squeal_hooks::{Action, Answer, Harness, Origin, Reply};
use squeal_store::StoreKind;
use std::{cell::Cell, fs, io::Write, net::Shutdown, ops::ControlFlow, thread, time::Duration};
const TOKEN: &str = "abcdabcdabcdabcdabcdabcdabcdabcd";
const OBSERVATION: Duration = Duration::from_secs(5);
fn key(f: &Fixture) -> Key {
    Key::new(
        &squeal_keys::files::worktree_id(f.settings.root.to_str().unwrap()),
        "s",
        "main",
    )
    .unwrap()
}
fn write<T: Send + 'static>(
    f: &Fixture,
    apply: impl Fn(&rusqlite::Transaction<'_>, &Key) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    let _guard = ServerGuard::acquire(&f.scratch).unwrap();
    let writers = Writers::open(&f.scratch).unwrap();
    let k = key(f);
    let mut ticket = writers
        .writer(StoreKind::Main)
        .submit(Job::new(
            k.identity().worktree_id.clone(),
            Priority::Edit,
            move |tx| apply(tx, &k),
        ))
        .unwrap();
    let by = Instant::now() + LIMIT;
    let stamp = loop {
        assert!(Instant::now() < by);
        match ticket.poll() {
            None => thread::sleep(Duration::from_millis(1)),
            Some(Completion::Committed(s)) => break s,
            Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                panic!("{error}")
            }
        }
    };
    writers.close().unwrap();
    stamp
}
fn setup() -> (Fixture, Request) {
    let f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    let root = f.settings.root.to_str().unwrap().to_string();
    let stamp = write(&f, move |tx, k| {
        let id = crate::ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        tx.execute(
            "INSERT INTO revisions VALUES(?,1,5,NULL,0,'watch','[]')",
            [&id],
        )?;
        let mut facts = consumers::Facts::new(1, Harness::ClaudeCode);
        facts.head = Some("a".repeat(40).into());
        let c = consumers::open(tx, k, &Origin::Start { source: None }, &facts)?.consumer;
        Ok(c.turn_stamp(tx)?.stamp(None))
    });
    let mut request = f.start();
    let Request::Native { op, hook, .. } = &mut request else {
        unreachable!()
    };
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = timestamp();
    p.event = squeal_hooks::Event::StopSlow { guarded: false };
    *op = Operation::Admit {
        engine: None,
        prior: Prior::Expected(stamp),
    };

    (f, request)
}
fn evidence(f: &Fixture) -> (bool, i64) {
    writer::snapshot(&f.scratch, StoreKind::Main, |tx| {
        let c = key(f).resolve(tx)?.unwrap();
        Ok((
            c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode),
            tx.query_row(
                "SELECT count(*) FROM meta WHERE key LIKE 'dev.observer:%'",
                [],
                |r| r.get(0),
            )?,
        ))
    })
    .unwrap()
}
thread_local! {
    static PAUSE: Cell<Option<Box<dyn FnOnce()>>> = const {Cell::new(None)};
}
fn pause(f: impl FnOnce() + 'static) {
    assert!(PAUSE.replace(Some(Box::new(f))).is_none());
}
pub(super) fn before_sleep() {
    if let Some(f) = PAUSE.take() {
        f()
    }
}

fn run(
    f: &Fixture,
    request: &Request,
    client: impl FnOnce(UnixStream),
) -> Result<ControlFlow<private::Output, Box<private::slow::Arrival>>, Refusal> {
    let (_, p, _) = prepare(request).unwrap();
    let local = Entry::capture().unwrap().start(p.started_ms).unwrap();
    let (peer, child) = UnixStream::pair().unwrap();
    child.set_nonblocking(true).unwrap();
    let _hold = peer.try_clone().unwrap();
    client(peer);
    let watch = Watch {
        stream: child.into(),
        deadline: local.deadline.min(Instant::now() + OBSERVATION),
    };
    private::Packet::new(&f.scratch, TOKEN, request)?.slow(local, &watch)
}

fn handoff(f: &Fixture, at: i64) {
    write(f, move |tx, k| {
        let c = k.resolve(tx)?.unwrap();
        let mut t = c.turn(tx)?;
        t.idle = Some(consumers::Idle {
            handoff_at: Some(at),
            ..Default::default()
        });
        assert!(consumers::apply(tx, &[c.end_turn(tx, t)?])?);
        Ok(())
    });
}
fn holds(f: &Fixture) -> i64 {
    writer::snapshot(&f.scratch, StoreKind::Main, |tx| {
        Ok(key(f).resolve(tx)?.unwrap().turn(tx)?.holds)
    })
    .unwrap()
}

fn group(f: &Fixture, wait: u32) {
    fs::write(
        f.settings.root.join("squeal.config.json"),
        format!(
            r#"{{
        "nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],
        "checks":[{{"name":"suite","runner":"nodeTest","at":"stop"}}],
        "stop":{{"slowWaitMs":{wait}}},"complexity":{{"enabled":false}}
    }}"#
        ),
    )
    .unwrap();
    write(f, |tx, k| {
        let id = &k.identity().worktree_id;
        tx.execute(
            "INSERT INTO test_file_keys VALUES(?,'app','x.test.mjs','K',1,NULL)",
            [id],
        )?;
        Ok(())
    });
}
fn timestamp() -> i64 {
    std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .unwrap()
        .as_millis() as i64
}

#[test]
fn empty_polls_dont_open_or_invalidate_an_unrelated_suspension() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (f, request) = setup();
    let scratch = f.scratch.clone();
    let result = run(&f, &request, |peer| {
        pause(move || {
            let witness = ServerGuard::acquire(&scratch)
                .unwrap()
                .suspend(&scratch)
                .unwrap();
            pause(move || {
                pause(move || {
                    witness.resume().unwrap();
                    peer.shutdown(Shutdown::Write).unwrap();
                })
            });
        })
    });
    assert!(matches!(result, Err(Refusal::Unavailable)));
    assert!(PAUSE.take().is_none());
    assert_eq!(evidence(&f), (true, 1));
}

#[path = "private_arrival.rs"]
mod arrival;

#[path = "private_finish.rs"]
mod finish;

#[path = "private_forward.rs"]
mod forward_ready;

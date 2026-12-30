use super::*;
use context::Event;
use delivery::{Delta, Request};
use squeal_daemon::{results, settlement::Action};
use squeal_engine::{
    assembly::PendingRun,
    outcomes::{self, Current, Known, Outcomes, Selection},
    revision::*,
};
use squeal_hooks::{
    news::TempRoots,
    stop::{Idle, Saved},
};
use squeal_json::{Value, array, object};
use squeal_keys::files::ObjectFormat;
use squeal_store::repos::TestFileRef;
const M: StoreKind = StoreKind::Main;
const EDIT: &str = r#"INSERT INTO revisions VALUES('@wt',1,10,NULL,0,'watch','[{"path":"x.ts"}]');
INSERT INTO test_file_keys VALUES('@wt','app','x','K',1,NULL);
INSERT INTO meta VALUES('rekeyed.@wt','{"app\u0000x":[1,1]}'),('edit-timings:@wt','{"tierSize":1,"widths":{},"firsts":[{"revision":1,"delayMs":20}]}')"#;
// Use a real local witness: matching SQL counts or a fabricated run id do not suffice.
fn publish(r: &Rig, fail: bool) -> Known {
    let dir = tempfile::tempdir().unwrap();
    let mut disk = Disk::new(dir.path(), ObjectFormat::Sha1, || 4_000_000_000_000).unwrap();
    let mut ledger = Ledger::default();
    let input = ledger.intern(b"x").unwrap();
    let mut out = Outcomes::new(&r.root, TempRoots::new(&["/tmp"]));
    let file = TestFileRef::new("app", "x");
    fs::write(dir.path().join("x"), "source").unwrap();
    let staged = ledger
        .stage(
            &mut disk,
            Batch {
                trigger: Trigger::Watch,
                created_at: 10,
                head: HeadState {
                    head: None,
                    dirty: true,
                    unmerged: None,
                },
                candidates: vec![squeal_engine::revision::Candidate::file(input)],
            },
        )
        .unwrap();
    ledger.accept(staged).unwrap();
    out.start(
        1,
        "run",
        &ledger,
        vec![Selection::new(file.clone(), "K", vec![input])],
    )
    .unwrap();
    let errors = match fail.then_some("broken") {
        Some(message) => array![
            object! {"name"=>"Error","message"=>message,"stack"=>"at src:1:2\nat x:3:4","location"=>object!{"path"=>"src","line"=>1,"column"=>2},"diff"=>Value::Null}
        ],
        None => array![],
    };
    let report = object! {"end"=>"completed","durationMs"=>1,"failure"=>Value::Null,"completedFiles"=>array![file.json()],"fileErrors"=>array![],"results"=>array![object!{
        "check"=>object!{"kind"=>"test","project"=>"app","testPath"=>"x","fullName"=>"case"},
        "outcome"=>if fail{"fail"}else{"pass"},"durationMs"=>1,"errors"=>errors,"location"=>Value::Null
    }]};
    let batch = out
        .finish(
            1,
            outcomes::Completion::Report(&report),
            &ledger,
            &mut disk,
            55,
            |_| Some(Current::local("K")),
        )
        .unwrap();
    let captured = results::Captured::try_from(PendingRun {
        batch,
        started_at: 51,
        log_dir: dir.path(),
    })
    .unwrap();
    let wt = r.root.clone();
    r.write(move |tx| {
        results::apply(tx, &captured)?;
        tx.execute(
            "UPDATE meta SET value=? WHERE key=?",
            (r#"{"app\u0000x":[null,1]}"#, format!("rekeyed.{wt}")),
        )?;
        Ok(results::load(tx, &wt)?.pop().unwrap().1)
    })
}
fn read(
    r: &Rig,
    c: &consumers::Pin,
    event: Event,
    at: i64,
    known: Option<&Known>,
) -> std::io::Result<Delta> {
    use squeal_daemon::registration::evidence::{File, Run};
    use squeal_scheduler::Phase;
    let fresh = snapshot_data(
        &r.root,
        vec![File {
            project: "app".into(),
            path: "x".into(),
            key: "K".into(),
            keyed: true,
            current: known.is_some(),
            phase: Some(if known.is_some() {
                Phase::Settled
            } else {
                Phase::Queued
            }),
            known: known.map(Run::from),
            ..Default::default()
        }],
    );
    read_files(r, c, event, at, &fresh)
}
fn read_files(
    r: &Rig,
    c: &consumers::Pin,
    event: Event,
    at: i64,
    fresh: &squeal_daemon::registration::evidence::Evidence,
) -> std::io::Result<Delta> {
    let walks = vec![Some(vec![]); fresh.files.len()];
    let external = r.inputs(at, true);
    let req = Request {
        writing: None,
        pin: c,
        harness: Harness::ClaudeCode,
        handed: None,
        event,
        edited: false,
        existing: None,
        at,
        at_revision: (event == Event::Stop).then_some(1),
        display: &display(),
        roots: &TempRoots::new::<&str>(&[]),
        sides: &sides(),
    };
    let draft = snapshot(&r.scratch, M, |tx| {
        assert!(delivery::read(tx, &req, &external, None, Some(&walks), None).is_err());
        assert!(delivery::read(tx, &req, &external, Some(fresh), None, None).is_err());
        delivery::read(tx, &req, &external, Some(fresh), Some(&walks), None)
    })?;
    draft.finish(&r.scratch)
}
#[test]
fn a_closed_edit_without_a_proof_does_not_hide_another_files_failure() {
    use squeal_daemon::registration::evidence::{File, Run};
    use squeal_scheduler::Phase;
    let r = Rig::new();
    let h = Harness::ClaudeCode;
    let (p, c) = r.start("a", h, "startup");
    r.header(&p, &c, h, true);
    r.sql(M, EDIT);
    let failure = publish(&r, true);
    // Stable closed y's edit before the switch back. Only x has a beta proof.
    r.sql(
        M,
        r#"INSERT INTO test_file_keys VALUES('@wt','app','y','Y',1,NULL);
        UPDATE meta SET value='{"app\u0000y":[null,1]}' WHERE key='rekeyed.@wt'"#,
    );
    for phase in [None, Some(Phase::Queued)] {
        let fresh = snapshot_data(
            &r.root,
            vec![
                File {
                    project: "app".into(),
                    path: "x".into(),
                    key: "K".into(),
                    keyed: true,
                    current: true,
                    phase: Some(Phase::Settled),
                    known: Some(Run::from(&failure)),
                    ..Default::default()
                },
                File {
                    project: "app".into(),
                    path: "y".into(),
                    key: "Y".into(),
                    keyed: true,
                    current: false,
                    phase,
                    ..Default::default()
                },
            ],
        );
        let d = read_files(&r, &c, Event::Tool, 56, &fresh).unwrap();
        let text = d.prepared.text.unwrap();
        let text = text.as_str().unwrap();
        assert!(text.contains("broken"), "{text}");
        assert!(
            !text.contains("has run") && !text.contains("all 2 test files"),
            "{text}"
        );
    }
    r.writers.close().unwrap();
}

#[test]
fn queued_late_rejected_then_accepted_and_caught_up_only_with_a_whole_witness() {
    let r = Rig::new();
    let h = Harness::ClaudeCode;
    let (mut p, c) = r.start("a", h, "startup");
    r.header(&p, &c, h, true);
    let writer = c.clone();
    r.write(move |tx| {
        let patch = writer.patch(tx, consumers::Change::MayWrite(0))?;
        consumers::apply(tx, &[patch])
    });
    r.sql(M, EDIT);
    for (at, yes, words) in [
        (50, true, "Squeal saw your edit"),
        (51, false, "results for your edits are late"),
        (52, true, "results for your edits are late"),
    ] {
        let lease = r.book.reserve(&p, end()).unwrap();
        let d = read(&r, &c, Event::Tool, at, None).unwrap().prepared;
        let text = d.text.unwrap();
        assert!(text.as_str().unwrap().contains(words), "{text:?}");
        let id = r.book.offer(lease, d.bundle).unwrap();
        if let Some(done) = r.book.verdict(&p, &id, yes, at, end()).unwrap() {
            p = done.pin;
        }
    }
    let q = read(&r, &c, Event::Tool, 53, None).unwrap();
    assert!(!q.prepared.vote);
    let k = publish(&r, false);
    assert!(!r.read(|tx| q.guard.revalidate(tx)));
    let lease = r.book.reserve(&p, end()).unwrap();
    let d = read(&r, &c, Event::Tool, 56, Some(&k)).unwrap();
    let text = d.prepared.text.unwrap();
    assert!(text.as_str().unwrap().contains("caught up"), "{text:?}");
    let id = r.book.offer(lease, d.prepared.bundle).unwrap();
    r.book.verdict(&p, &id, true, 56, end()).unwrap();
    let q = read(&r, &c, Event::Tool, 57, Some(&k)).unwrap();
    assert!(!q.prepared.vote);
    r.sql(M, "UPDATE test_file_keys SET key=NULL");
    assert!(!r.read(|tx| q.guard.revalidate(tx)));
    assert!(read(&r, &c, Event::Tool, 58, Some(&k)).is_err());
    r.writers.close().unwrap();
}
#[test]
fn waiter_is_key_scoped_and_only_a_positive_receipt_retakes_idle() {
    let r = Rig::new();
    let h = Harness::ClaudeCode;
    let (p, c) = r.start("a", h, "startup");
    r.header(&p, &c, h, true);
    r.sql(M, EDIT);
    let idle = |p: &Pin, key: &str| {
        r.book
            .immediate(
                p,
                &c,
                Action::End {
                    idle: Idle {
                        owed: [("app\0x".into(), Saved::Key(Some(key.into())))].into(),
                        revision: Some(1),
                        handoff_ms: Some(20),
                        new_test_files: false,
                    },
                    at_revision: Some(1),
                },
                end(),
                |_| Ok(true),
            )
            .unwrap()
    };
    let p = idle(&p, "old");
    let k = publish(&r, true);
    let q = read(&r, &c, Event::Idle, 56, Some(&k)).unwrap();
    assert!(!q.prepared.vote);
    let status = delivery::status(&q.status, &display()).unwrap();
    assert!(
        status.as_str().unwrap().contains("Known failures: 1"),
        "{status:?}"
    );
    let p = r
        .book
        .immediate(&p, &c, Action::Prompt, end(), |_| Ok(true))
        .unwrap();
    let p = idle(&p, "K");
    for yes in [false, true] {
        let lease = r.book.reserve(&p, end()).unwrap();
        let d = read(&r, &c, Event::Idle, 57, Some(&k)).unwrap().prepared;
        let text = d.text.unwrap();
        assert!(
            text.as_str().unwrap().contains("broken") && !text.as_str().unwrap().contains("stale"),
            "{text:?}"
        );
        let id = r.book.offer(lease, d.bundle).unwrap();
        r.book.verdict(&p, &id, yes, 57, end()).unwrap();
        assert_eq!(r.read(|tx| c.turn(tx)).idle.is_none(), yes);
    }
    r.writers.close().unwrap();
}

use super::*;
use news::{Kind::*, Validity};
use squeal_daemon::{results, writer::snapshot};
use squeal_engine::{
    assembly::PendingRun,
    outcomes::{self, Current, Known, Outcomes, Selection},
    revision::*,
};
use squeal_json::{Value, array, object};
use squeal_keys::files::ObjectFormat;
use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use test_news::{CheckProof, FileProof, Prepared, Proof, Read, RunProof};

fn history(scratch: &Scratch) -> Option<Known> {
    snapshot(scratch, StoreKind::Main, |tx| {
        Ok(results::load(tx, "root")?.pop().map(|(_, k)| k))
    })
    .unwrap()
}

// Real engine decisions, journal witnesses and per-check transitions. No I/O
// or external waits in the writer job.
fn publish(writers: &Writers, scratch: &Scratch, id: &str, failure: Option<&str>) -> Known {
    let dir = tempfile::tempdir().unwrap();
    let mut disk = Disk::new(dir.path(), ObjectFormat::Sha1, || 4_000_000_000_000).unwrap();
    let mut ledger = Ledger::default();
    let input = ledger.intern(b"x").unwrap();
    let mut out = Outcomes::new("root", news::TempRoots::new(&["/tmp"]));
    let file = TestFileRef::new("app", "x");
    if let Some(k) = history(scratch) {
        out.seed(&ledger, &file, k).unwrap();
    }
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
        id,
        &ledger,
        vec![Selection::new(file.clone(), "K", vec![input])],
    )
    .unwrap();
    let errors = match failure {
        Some(message) => array![
            object! {"name"=>"Error","message"=>message,"stack"=>"at src:1:2\nat x:3:4","location"=>object!{"path"=>"src","line"=>1,"column"=>2},"diff"=>Value::Null}
        ],
        None => array![],
    };
    let report = object! {"end"=>"completed","durationMs"=>1,"failure"=>Value::Null,"completedFiles"=>array![file.json()],"fileErrors"=>array![],"results"=>array![object!{
        "check"=>object!{"kind"=>"test","project"=>"app","testPath"=>"x","fullName"=>"case"},
        "outcome"=>if failure.is_some(){"fail"}else{"pass"},"durationMs"=>1,"errors"=>errors,"location"=>Value::Null
    }]};
    let end = if id == "lost" {
        outcomes::Completion::Lost
    } else {
        outcomes::Completion::Report(&report)
    };
    let batch = out
        .finish(1, end, &ledger, &mut disk, 25, |_| {
            Some(Current::local("K"))
        })
        .unwrap();
    let captured = results::Captured::try_from(PendingRun {
        batch,
        started_at: 11,
        log_dir: dir.path(),
    })
    .unwrap();
    write(writers, move |tx| {
        results::apply(tx, &captured)?;
        Ok(())
    });
    history(scratch).unwrap()
}

fn live(tx: &Transaction<'_>, c: &Pin, k: &Known) -> Result<Read> {
    let checks = k
        .states
        .iter()
        .map(|s| CheckProof {
            check: &s.check,
            outcome: s.outcome,
        })
        .collect::<Vec<_>>();
    test_news::read(
        tx,
        c,
        30,
        Some(Proof {
            growth: 0,
            worktree: "root",
            revision: 1,
            files: &[FileProof {
                project: "app",
                path: "x",
                key: Some("K"),
                current: k.key.is_some(),
                phase: Some(if k.key.is_some() {
                    Phase::Settled
                } else {
                    Phase::Unknown
                }),
                known: Some(RunProof {
                    producer: &k.run.worktree,
                    run: &k.run.run_id,
                    revision: k.run.revision,
                    key: k.key.as_deref(),
                    checks: &checks,
                }),
            }],
        }),
    )
}

fn accept(w: &Writers, held: Prepared) {
    write(w, move |tx| {
        assert!(held.view.commit(tx, &held.updates, &[])?);
        Ok(())
    });
}

fn start(w: &Writers, scratch: &Scratch) -> (Pin, Pin) {
    write(w, |tx| {
        tx.execute_batch("INSERT INTO revisions VALUES('root',1,10,NULL,1,'watch','[]'); INSERT INTO test_file_keys VALUES('root','app','x','K',1,NULL);")
    });
    publish(w, scratch, "pass", None);
    write(w, |tx| Ok((register(tx, "a")?, register(tx, "b")?)))
}

#[test]
fn old_peek_records_only_a_then_b_unknown_pass_and_retirement() {
    let (_tmp, scratch, _guard) = fixture();
    let w = Writers::open(&scratch).unwrap();
    let (a, b) = start(&w, &scratch);
    let plan = |pin: &Pin, k: &Known, peek: bool, expected: &[_]| {
        snapshot(&scratch, StoreKind::Main, |tx| {
            let read = live(tx, pin, k)?;
            assert!(read.guard().revalidate(tx)?);
            let roots = news::TempRoots::new(&["/tmp"]);
            let filter = |e: &news::Entry<'_>| e.kind == PassToFail;
            let p = news::plan(
                &read.snapshot(&roots),
                if peek { Some(&filter) } else { None },
            );
            assert_eq!(
                p.entries.iter().map(|e| e.kind).collect::<Vec<_>>(),
                expected
            );
            if k.key.is_some() {
                for entry in &p.entries {
                    assert_eq!(entry.facts.frame.unwrap().line, 3.);
                }
                assert!(
                    p.entries
                        .iter()
                        .all(|e| e.validity == Some(Validity::Current))
                );
            }
            let patch = p.patch;
            read.prepare(patch)
        })
        .unwrap()
    };
    let first = publish(&w, &scratch, "one", Some("A"));
    drop(plan(&a, &first, true, &[PassToFail]));
    let held = plan(&a, &first, true, &[PassToFail]);
    let second = publish(&w, &scratch, "two", Some("B"));
    assert!(!snapshot(&scratch, StoreKind::Main, |tx| held.guard.revalidate(tx)).unwrap());
    accept(&w, held);
    accept(&w, plan(&a, &second, false, &[FailChanged]));
    drop(plan(&a, &second, false, &[]));
    let unknown = publish(&w, &scratch, "lost", None);
    accept(&w, plan(&a, &unknown, false, &[ToUnknown, ToUnknown]));
    let recovered = publish(&w, &scratch, "three", None);
    drop(plan(&a, &recovered, false, &[]));
    drop(plan(&b, &recovered, false, &[]));
    let last = publish(&w, &scratch, "four", Some("C"));
    accept(&w, plan(&b, &last, true, &[PassToFail]));
    write(&w, move |tx| {
        tx.execute("DELETE FROM test_file_keys", [])?;
        results::reclassify(tx, "root", &[TestFileRef::new("app", "x")])?;
        let read = test_news::read(tx, &b, 40, None)?;
        let roots = news::TempRoots::new(&["/tmp"]);
        let p = news::plan(&read.snapshot(&roots), None);
        assert_eq!(p.entries[0].kind, FailRetired);
        let patch = p.patch;
        let h = read.prepare(patch)?;
        assert!(h.view.commit(tx, &h.updates, &[])?);
        assert!(b.view(tx)?.stored().is_empty());
        Ok(())
    });
    w.close().unwrap();
}

#[path = "proof.rs"]
mod proof;

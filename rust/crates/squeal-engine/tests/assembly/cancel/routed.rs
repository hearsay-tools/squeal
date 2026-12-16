use super::*;

// None: stop during admission, before the peer can receive a run at all.
pub(crate) fn cut(t: &Scratch, mut e: WorktreeEngine, split: bool, receipt: Option<bool>) {
    e.enable_kit();
    let origin = Instant::now();
    let marker = if receipt.is_some() {
        " held"
    } else {
        " waiting"
    };
    until(|| {
        let early = pump(&mut e, origin.elapsed().as_millis() as u64);
        assert!(early.is_none(), "{early:?}");
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        fs::read_to_string(t.0.join("calls")).is_ok_and(|s| s.contains(marker))
    });
    let cut = Instant::now();
    assert!(e.cancel_with(CancelCause::Stop).unwrap());
    let run = terminal::finish(&mut e, origin, cut);
    let batch = &run.committed;
    let delivered = receipt.unwrap_or(true);
    assert_eq!(run.end(), Some("completed"));
    assert_eq!(
        run.delivered,
        delivered.then_some(CancelCause::Stop),
        "{batch:?}"
    );
    assert_eq!(
        batch.end,
        if delivered {
            End::Cancelled
        } else {
            End::Completed
        }
    );
    assert_eq!(batch.files.len(), 1 + usize::from(split));
    for file in &batch.files {
        let raw = run.file(&file.file).unwrap();
        if file.file.path == "a.test.mjs" {
            assert!(raw.completed && raw.results[0].outcome == "pass");
            assert_eq!(file.remote, None);
            assert_eq!(file.decision, Decision::Accepted, "{batch:?}");
        } else {
            assert_eq!(file.file.path, "b.test.mjs");
            assert!(!raw.completed && raw.results.is_empty());
            assert_eq!(
                file.decision,
                if delivered {
                    Decision::Cancelled
                } else {
                    Decision::Missing
                }
            );
        }
    }
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    assert_eq!(calls.contains(" cancel\n"), receipt.is_some(), "{calls}");
    if receipt.is_none() {
        assert_eq!(run.raw.unwrap()["notRun"]["kind"], "cancelled");
        fs::remove_file(t.0.join("wait-admission")).unwrap();
    }
    t.write("b.test.mjs", "export default 2;");
    e.reconcile();
    let batch = next(&mut e, origin);
    let run = e.take_kit_run().unwrap();
    assert_eq!(run.delivered, None);
    assert_eq!(batch.end, End::Completed);
    let b = batch
        .files
        .iter()
        .find(|f| f.file.path == "b.test.mjs")
        .unwrap();
    assert_eq!(b.remote.as_deref(), Some("box"));
    assert_eq!(b.decision, Decision::Accepted, "{batch:?}");
    assert!(run.file(&b.file).unwrap().completed);
    assert!(e.status().files.iter().all(|f| f.current));
    e.shutdown().unwrap();
}

pub(crate) fn held_node_test(t: &Scratch, mut e: WorktreeEngine) {
    e.enable_kit();
    let origin = Instant::now();
    until(|| {
        let early = pump(&mut e, origin.elapsed().as_millis() as u64);
        assert!(early.is_none(), "{early:?}");
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        t.0.join("seen").exists()
    });
    let cut = Instant::now();
    assert!(e.cancel_with(CancelCause::Stop).unwrap());
    let run = terminal::finish(&mut e, origin, cut);
    let batch = &run.committed;
    assert_eq!(
        batch.end,
        End::Cancelled,
        "{batch:?}, delivered={:?}, done={}",
        run.delivered,
        t.0.join("done").exists()
    );
    assert!(!t.0.join("done").exists());
    assert_eq!(run.delivered, Some(CancelCause::Stop));
    assert_eq!(run.end(), Some("completed"));
    assert_eq!(batch.files[0].decision, Decision::Cancelled);
    assert!(!run.file(&batch.files[0].file).unwrap().completed);
    assert!(!e.status().files[0].current);

    t.write(
        "a.test.mjs",
        "import test from 'node:test'; test('works', () => {});",
    );
    e.reconcile();
    let batch = next(&mut e, origin);
    let recovered = e.take_kit_run().unwrap();
    assert_eq!(recovered.delivered, None);
    assert_eq!(batch.end, End::Completed);
    let file = &batch.files[0];
    assert_eq!(file.remote.as_deref(), Some("fake"));
    assert_eq!(file.decision, Decision::Accepted, "{batch:?}");
    assert_eq!(file.states[0].outcome, Outcome::Pass);
    assert!(recovered.file(&file.file).unwrap().completed);
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

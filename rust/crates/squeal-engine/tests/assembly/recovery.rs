use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn learns_runtime_growth_then_restores_acknowledged_evidence() {
    let t = Scratch::new("runtime");
    t.write("a.test.mjs",r#"import test from 'node:test'; test('dynamic',async()=>{const name='n';await import('./'+name+'.mjs')});"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut observed = None;
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((id, w)) = e.pending() {
            if let Write::Results(r) = w {
                assert_ne!(r.files[0].decision, Decision::Accepted, "{:?}", e.learned());
                observed = e.learned().cloned();
            }
            e.ack(id).unwrap();
        }
        observed.is_some()
    });
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    let file = e.status().files.pop().unwrap();
    let ledger = e.ledger();
    let seed = Seed {
        revision: 42,
        rows: ledger
            .present()
            .map(|id| {
                (
                    ledger.paths().require(id).unwrap().to_vec(),
                    ledger.record(id).unwrap().clone(),
                )
            })
            .collect(),
        known: vec![(file.file, file.known.unwrap())],
        observed,
    };
    e.shutdown().unwrap();
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    assert_eq!(e.status().revision, 42);
    assert!(e.status().files[0].current, "{:?}", e.status());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn deadline_and_idle_bound_fire_without_an_edit() {
    let t = Scratch::new("clock");
    let mut e = block(&t, Seed::default());
    let batch = result(&mut e, 600_001);
    assert_eq!(batch.end, End::TimedOut);
    assert!(!e.status().files[0].current);
    e.set_idle(true);
    until(|| {
        pump(&mut e, 4_200_001);
        e.status().idle_due
    });
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn host_death_is_visible_and_cannot_settle_selected_work() {
    let t = Scratch::new("lost");
    let mut e = block(&t, Seed::default());
    let pid = e.status().hosts[0];
    assert!(pid > 1);
    assert!(
        Command::new("/bin/kill")
            .env_clear()
            .args(["-KILL", &pid.to_string()])
            .status()
            .unwrap()
            .success()
    );
    fs::write(t.0.join("tmp/done"), "").unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().last_loss.is_some()
    });
    assert!(!e.status().ready);
    let mut batch = None;
    until(|| {
        batch = pump(&mut e, 1_001);
        batch.is_some()
    });
    let batch = batch.unwrap();
    assert_eq!(batch.end, End::Lost);
    assert_ne!(batch.files[0].decision, Decision::Accepted);
    assert_ne!(e.status().files[0].phase, Some(Phase::Settled));
    assert!(e.status().last_loss.is_some());
    e.shutdown().unwrap();
}

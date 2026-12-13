use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn loss_is_retryable_until_ack_even_without_the_root() {
    let t = Scratch::new("missing");
    let mut e = block(&t, Seed::default());
    let root = t.0.join("repo");
    let moved = t.0.join("moved");
    fs::rename(&root, &moved).unwrap();
    fs::write(t.0.join("tmp/done"), "").unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.status().last_loss.is_some()
    });

    e.step(1001, 2001).unwrap();
    let Some((token, Write::Results(batch))) = e.pending() else {
        panic!(
            "expected a terminal write while root is absent: {:?}",
            e.status()
        );
    };
    assert_eq!(batch.end, End::Lost);
    assert_eq!(batch.files.len(), 1);
    assert_eq!(batch.files[0].decision, Decision::Stale);
    assert!(batch.files[0].states.is_empty());
    assert!(batch.files[0].transitions.is_empty());
    let lost = batch.seq;
    assert!(e.ack(token + 1).is_err());
    e.step(2002, 3002).unwrap();
    let Some((retry, Write::Results(batch))) = e.pending() else {
        panic!("lost the unacknowledged result");
    };
    assert_eq!(retry, token);
    assert_eq!(batch.seq, lost);
    assert_eq!(batch.at, 2001);
    assert_eq!(batch.end, End::Lost);
    assert!(e.active_tier().is_some());
    e.ack(token).unwrap();
    assert!(e.ack(token).is_err());
    assert!(e.active_tier().is_none());
    assert!(!matches!(
        e.status().files[0].phase,
        Some(Phase::Running(_))
    ));
    assert!(e.status().files[0].known.is_none());
    assert!(!e.status().files[0].current);
    assert!(pump(&mut e, 3003).is_none());
    assert!(e.pending().is_none());

    fs::rename(&moved, &root).unwrap();
    until(|| {
        assert!(pump(&mut e, 4004).is_none());
        e.status().ready
    });
    let fresh = result(&mut e, 4004);
    assert!(fresh.seq > lost);
    assert_eq!(fresh.files[0].decision, Decision::Accepted);
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

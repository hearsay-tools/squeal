
/// A producer witness alone cannot turn a peer's failure into a local match.
/// The engine normally rejects this at adoption; this isolates the independent
/// reporting guard so the proof.rs mutation cannot hide behind that guard.
#[test]
fn review_a_peer_failure_witness_is_not_a_recorded_local_match() {
    let (_tmp, _s, _writers, mut db, pin, _) = fixture();
    let tx = db.transaction().unwrap();
    tx.execute_batch(
        "DELETE FROM known_states;
        INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed');",
    ).unwrap();
    let mut known = peer();
    for state in &mut known.states {
        state.outcome = Outcome::Fail;
        state.summary = Some("peer failed".into());
        state.fingerprint = Some("peer-failure".into());
    }
    let files = [(TestFileRef::new("p", "x.js"), known)].into();
    assert!(results::dormant::adopt(&tx, "w", &files, 1, 1).unwrap().0.is_empty());
    let result = read(&tx, &pin, 6, None).unwrap();
    assert!(result.recorded_stop().is_err(), "peer failure became a recorded local match");
}

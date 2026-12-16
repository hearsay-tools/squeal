use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn force_reruns_settled_key_without_an_edit() {
    let t = Scratch::new("forced");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let first = result(&mut e, 0);
    let files = [first.files[0].file.clone()];
    assert!(e.status().files[0].current);
    e.request(&files, 5000).unwrap();
    assert_eq!(e.status().files[0].phase, Some(Phase::Settled));
    e.request_forced(&files, 5000).unwrap();
    assert_eq!(e.status().files[0].phase, Some(Phase::Queued));
    e.reconcile(); // A cache hit at republication cannot satisfy this request.
    let second = result(&mut e, 0);
    assert_ne!(first.seq, second.seq);
    assert_eq!(first.files[0].key, second.files[0].key);
    assert_eq!(second.files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

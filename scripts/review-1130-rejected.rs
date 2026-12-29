
#[test]
#[ignore="independent review: new failure needs another lookup"]
fn review_rejected_new_peer_run_is_judged_again() {
    let t=Scratch::new("confirm");
    let mut e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();e.require_claims();
    let version=Arc::new(AtomicUsize::new(1));let now=version.clone();
    let calls=Arc::new(AtomicUsize::new(0));let seen=calls.clone();
    e.dormant_results(move |files| {
        seen.fetch_add(1,Relaxed);
        Ok(files.iter().map(|(f,key)|{let mut k=pass(key);k.states[0].outcome=Outcome::Fail;k.run.run_id=format!("peer-{}",now.load(Relaxed));(f.clone(),k)}).collect())
    });
    until(||{e.step(0,1000).unwrap();if let Some((id,_))=e.pending(){e.ack(id).unwrap();}e.pending_claim().is_some()});
    let (seq,keys)=e.pending_claim().unwrap();assert_eq!(keys.len(),1);
    for (f,key) in &keys {assert_eq!(e.share_claim(f,key),Some((true,Some("peer-1".into()))));}
    version.store(2,Relaxed);
    e.repick(seq,keys.into_iter().map(|(f,k)|(f,k,squeal_scheduler::Peer::Stored("peer-2".into()))).collect()).unwrap();
    until(||{e.step(16_000,1000).unwrap();if let Some((id,_))=e.pending(){e.ack(id).unwrap();}e.pending_claim().is_some()});
    let (seq,keys)=e.pending_claim().unwrap();assert_eq!(keys.len(),1);
    for (f,key) in &keys {assert_eq!(e.share_claim(f,key),Some((true,Some("peer-2".into()))));}
    assert!(calls.load(Relaxed)>=2);
    e.send_prepared(seq,true).unwrap();let run=result(&mut e,16_000);
    assert_eq!(run.files[0].decision,Decision::Accepted);
    println!("RAW_REJECTED new_run=judged_again calls={} accepted_local=true",calls.load(Relaxed));
    e.shutdown().unwrap();
}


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
    let mut clock=1;let mut refusals=0;let mut admitted=None;
    until(||{
        clock+=20;e.take_later(clock);e.step(clock,1000).unwrap();if let Some((id,_))=e.pending(){e.ack(id).unwrap();}
        let Some((seq,keys))=e.pending_claim() else {return false};
        if keys.iter().all(|(f,key)|e.share_claim(f,key)==Some((true,Some("peer-2".into())))) {
            admitted=Some((seq,keys));return true;
        }
        // The real writer sees peer-2 instead of checked peer-1 and sends it
        // to lookup again. Never admit a newly selected tier on an old verdict.
        refusals+=1;
        e.repick(seq,keys.into_iter().map(|(f,k)|(f,k,squeal_scheduler::Peer::Stored("peer-2".into()))).collect()).unwrap();false
    });
    let (seq,_)=admitted.unwrap();assert!(calls.load(Relaxed)>=2);
    e.send_prepared(seq,true).unwrap();let run=result(&mut e,clock);
    assert_eq!(run.files[0].decision,Decision::Accepted);
    println!("RAW_REJECTED new_run=judged_again calls={} extra_refusals={refusals} accepted_local=true",calls.load(Relaxed));
    e.shutdown().unwrap();
}

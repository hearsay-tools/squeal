#[test]
fn review_machine_loss(){
    let t=Scratch::new("lost-end");
    let mut e=held_reader(&t,array![]);
    let name="b.test.mjs";
    let first=lanes::held(&t)[0].0.clone();
    let mut now=0;
    for _ in 0..15 {
        now+=30000;
        for _ in 0..7 { assert!(pump(&mut e,now).is_none()); }
    }
    fs::write(t.0.join("fails"),name).unwrap();
    lanes::kill(&first);
    let start=now;
    let mut rejected=0;
    until(||{
        now+=10;
        if let Some(r)=pump(&mut e,now){for f in r.files {if f.file.path==name{assert_ne!(f.decision,Decision::Accepted);rejected+=1;}}}
        lanes::held(&t).iter().any(|(pid,p)| p==name && *pid!=first)
    });
    lanes::release(&t,name);
    let r=result(&mut e,now);
    let f=&r.files[0];
    assert_eq!(f.file.path,name);
    assert_eq!(f.decision,Decision::Accepted);
    assert_eq!(f.states[0].outcome,Outcome::Fail);
    println!("MACHINE replaced peer in {}ms rejected={rejected}, only accepted={:?}",now-start,f.states[0].outcome);
    e.shutdown().unwrap();
}

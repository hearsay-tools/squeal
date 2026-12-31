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
    until(||{
        now+=5;
        if let Some(r)=pump(&mut e,now) {for f in r.files {
            println!("MACHINE result {} decision={:?} verdict={:?}",f.file.path,f.decision,f.states.first().map(|s|s.outcome));
            if f.file.path!=name || f.decision!=Decision::Accepted {continue;}
            assert_eq!(f.states[0].outcome,Outcome::Fail);
            println!("MACHINE replaced peer through verdict in {}ms rejected={rejected}, only accepted={:?}",now-start,f.states[0].outcome);return true;
        }}false
    });
    e.shutdown().unwrap();
}

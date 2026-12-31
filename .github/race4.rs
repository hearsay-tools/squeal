use super::*;
use squeal_scheduler::Grant;
use squeal_wire::Event;
use std::os::unix::fs::PermissionsExt;
fn commit(t:&Scratch){
    scratch::git(t,&["add","-A"]);
    scratch::git(t,&["-c","user.email=test@example.org","-c","user.name=test","commit","-qm","fixture"]);
}
fn known(e:&WorktreeEngine, wanted:Outcome)->bool {
    let s=e.status();
    s.ready && !e.control().running && s.files.len()==1 && s.files[0].current && s.files[0].known.as_ref().is_some_and(|k|k.states.first().is_some_and(|s|s.outcome==wanted))
}
#[test] fn review_edit(){race("edit")}
#[test] fn review_create(){race("create")}
#[test] fn review_remove(){race("remove")}
fn race(case:&str){
    let t=Scratch::new(case);
    let body=match case {
        "edit"=>"read('tracked','old');",
        "create"=>"if(fs.readdirSync('box').includes('new')) throw Error('new');",
        _=>"read('box/old','old');",
    };
    scratch::project(&t,"",&["tracked","box/old"],&[],body);
    commit(&t);
    let mut e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();
    let mut now=0u64;
    until(||{now+=5;pump(&mut e,now);known(&e,Outcome::Pass)});
    let repo=t.0.join("repo");
    let mut samples=[0usize;3];
    let mut max=0;
    let mut detect=0;
    let mut accepted=0;
    for i in 0..100 {
        let moment=i%3;
        let mut changed=None::<u64>;
        let mut edited_key=String::new();
        let mut seen=false;
        let mut hit=0;
        let mut prior=None;
        let mutate=||{
            match case {
                "edit"=>t.write("tracked",&format!("bad{i}")),
                "create"=>t.write("box/new","x"),
                _=>fs::rename(repo.join("box"),t.0.join("aside")).unwrap(),
            }
        };
        let original=e.status().files[0].key.clone();
        scratch::spec(&t,"a.test.mjs",&format!("{body}/*round {i}*/"));
        let start=now;
        until(||{
            now+=5;
            if now-start>10_000 {panic!("{case} {i} phase={moment} changed={changed:?} key={edited_key} {:?}",e.status());}
            if changed.is_none() && e.control().running {edited_key=e.status().files[0].key.clone();}
            let callback=|event|{
                if matches!(event,Event::FileEnded{..}) && changed.is_none() && moment==0 {
                    mutate();changed=Some(now);samples[0]+=1;
                }
            };
            e.step_with(now,now as i64+1000,|ask|Some(Grant::local(ask.want)),callback).unwrap();
            if let Some((token,write))=e.pending(){
                let mut after=false;
                if let Write::Results(r)=write {
                    let f=&r.files[0];
                    if changed.is_none() && f.decision==Decision::Accepted {
                        assert_eq!(f.states[0].outcome,Outcome::Pass,"{case} {i}");
                        assert_ne!(f.key,original);
                        edited_key=f.key.clone();
                        if moment==1 { mutate(); changed=Some(now);samples[1]+=1; }
                        else {after=true;}
                    } else if changed.is_some() && f.decision==Decision::Accepted {
                        if f.states[0].outcome==Outcome::Pass {accepted+=1;prior=Some(f.key.clone());}
                        if f.states[0].outcome==Outcome::Fail {hit+=1;assert_ne!(Some(&f.key),prior.as_ref());}
                    }
                }
                if let Write::Revision(r)=write && let Some(at)=changed && !seen && r.number().is_some(){seen=true;detect=detect.max(now-at);}
                e.ack(token).unwrap();
                if after {mutate();changed=Some(now);samples[2]+=1;}
            }
            changed.is_some() && hit>0 && known(&e,Outcome::Fail)
        });
        max=max.max(now-changed.unwrap());
        assert_ne!(e.status().files[0].key,edited_key,"old key {case} {i}");
        if i%10==0 {println!("RACE {case} round={i} timing={samples:?} latest_detection={detect} latest_verdict={max} accepted_after_event={accepted}");}
        match case {
            "edit"=>t.write("tracked","old"),
            "create"=>fs::remove_file(repo.join("box/new")).unwrap(),
            _=>fs::rename(t.0.join("aside"),repo.join("box")).unwrap(),
        }
        until(||{now+=5;pump(&mut e,now);known(&e,Outcome::Pass)});
    }
    e.shutdown().unwrap();
    println!("RACE_DONE {case} 100/100 timing={samples:?} latest_detection={detect} latest_verdict={max} accepted_after_event={accepted}");
}

#[test] fn review_learned_ignored(){
    let t=Scratch::new("added");
    scratch::project(&t,"gen/\n",&[],&["gen/value"],"const p=['gen','value'].join('/');read(p,'old');");
    commit(&t);
    let mut e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();
    let mut now=0u64;
    until(||{now+=5;pump(&mut e,now);known(&e,Outcome::Pass)});
    let base=e.status().files[0].key.clone();
    for _ in 0..16 {now+=30000;until(||{pump(&mut e,now);known(&e,Outcome::Pass)});}
    let at=now;
    t.write("gen/value","changed");
    until(||{now+=5;assert!(now-at<30000);pump(&mut e,now);known(&e,Outcome::Fail)});
    assert_ne!(e.status().files[0].key,base);
    println!("LEARNED ignored path seen by {}ms fail",now-at);
    e.shutdown().unwrap();
}

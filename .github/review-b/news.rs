use super::*;
use crate::{results, writer::Effect, random::Random};
fn submit(w: &Writers, f: impl FnOnce(&Transaction<'_>)->Result<Effect> + Send + 'static) {
    let job = Job::journal("w", Priority::Edit, move |tx,_| Ok(((),f(tx)?)));
    let done = w.writer(Main).submit(job).unwrap().wait_until(Instant::now()+Duration::from_secs(8));
    assert!(matches!(done,Completion::Committed(())),"{done:?}");
}
fn publication(w:&Writers, step:i64, fault:bool) {
    submit(w,move|tx| {
        let file = TestFileRef::new("p","x.js");
        let mut known = witnesses::peer();
        known.recorded_at = step*10+5;
        let key = format!("key-{step}");
        known.key=Some(key.clone());
        if step%2==1 {
            let state=&mut known.states[1];
            state.outcome=Outcome::Fail;
            state.fingerprint=Some(format!("failure {step}").into());
            state.summary=Some(format!("bad edit {step}").into());
        }
        tx.execute("UPDATE test_file_keys SET key=?,revision=?,pending=NULL WHERE worktree_id='w'", rusqlite::params![key,step+1])?;
        let files=[(file.clone(),known)].into();
        assert!(results::dormant::adopt(tx,"w",&files,step+1,step*10+5)?.0.is_empty());
        Ok(Effect::Files{dirty:if fault {vec![]} else {vec![file]},inventory:None})
    });
}
fn output(r:&Read) -> (String,news::Patch,Vec<news::Kind>) {
    let roots = news::TempRoots::new(&[std::env::var("TMPDIR").unwrap().as_str()]);
    let plan = news::plan(&r.snapshot(&roots),None);
    let ctx=news::Context{ unread_failing:r.rest().failing,..Default::default() };
    let text=news::render(&plan,&"squeal".into(),100_000,&ctx).map(|s|s.to_string()).unwrap_or_default();
    (text,plan.patch,plan.entries.iter().map(|e|e.kind).collect())
}
fn compare(s:&Scratch,db:&mut Connection,p:&Pin,at:i64,tool:bool) -> (String,Vec<news::Kind>,Prepared) {
    let capture=|tx:&Transaction<'_>| if tool {cache::told(tx,p,at,None,false)} else {read(tx,p,at,None)};
    let fresh=db.transaction().unwrap();
    assert!(writer::epoch(&fresh).is_none());
    let cold=capture(&fresh).unwrap();
    let warm=writer::snapshot(s,Main,|tx|capture(tx)).unwrap();
    let got=output(&warm); let expected=output(&cold);
    assert_eq!(got,expected,"DIFFERENT HOOK at={at} tool={tool}");
    assert_eq!(warm.guard().digest,cold.guard().digest,"DIFFERENT GUARD at={at}");
    (got.0,got.2,warm.prepare(got.1).unwrap())
}
fn accept(w:&Writers,got:Prepared) {
    submit(w, move|tx| {
        let good=match got.advance {
            Some(at)=>got.view.commit_complete(tx,&got.updates,&[],at)?,
            None=>got.view.commit(tx,&got.updates,&[])?
        };
        assert!(good);Ok(Effect::Settlement)
    });
}
fn cohort(db:&mut Connection)->Vec<Pin> {
    let tx=db.transaction().unwrap();
    tx.execute_batch("DELETE FROM known_states; INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed');
      INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (2,'test','p','x.js','sibling',0,1);") .unwrap();
    let mut peers=vec![];
    for id in ["one","two","three","four"] {
        tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity) SELECT ?,id,'pass','stale' FROM checks",[id]).unwrap();
        tx.execute("INSERT INTO test_file_keys VALUES (?,'p','x.js','A',1,NULL)",[id]).unwrap();
        peers.push(consumers::open_at_stop(&tx,&consumers::Key::new(id,"a","main").unwrap(),&consumers::Facts::new(1,Harness::OpenCode)).unwrap().unwrap());
    }
    tx.commit().unwrap(); peers
}
fn has(s:&Scratch, wt:&str)->bool {
    writer::snapshot(s,Main,|tx|{let e=writer::epoch(tx).unwrap(); Ok(e.images.seed(wt,e.commit).is_some())}).unwrap()
}
#[test]
fn review1235b_random() {
    let fault=std::env::var_os("FAULT").is_some();
    for seed in 12351..=12358u64 {
        let mut r=Random::seeded(seed);
        let (_tmp,s,mut w,mut db,a,b)=fixture();
        let peers=cohort(&mut db);
        let mut log=String::new();
        let (mut absent,mut decoded,mut restarts,mut count)=(0,0,0,0);
        for step in 0..=14 {
            if step>0 && !fault {
                // Randomly intersperse required and speculative reads, then force two distinct peer Stops.
                for _ in 0..r.below(8) {
                    let p=&peers[r.below(4)];
                    if r.below(2)==0 { snapshot(&s,p); } else {
                        writer::snapshot(&s,Main,|tx| {
                            if cache::cold(tx,p) {cache::decode(tx,p.key())?;decoded+=1;}
                            Ok(())
                        }).unwrap();
                    }
                }
                if step%3!=0 {snapshot(&s,&peers[0]);snapshot(&s,&peers[1]);}
                absent+=usize::from(!has(&s,"w"));
                if step%2==0 {
                    submit(&w,|tx| {
                        tx.execute("UPDATE test_file_keys SET key=NULL,pending='running' WHERE worktree_id='w'",[])?;
                        Ok(Effect::Files{dirty:vec![TestFileRef::new("p","x.js")],inventory:None})
                    });
                    compare(&s,&mut db,&a,step*10+2,false);count+=1;
                    snapshot(&s,&peers[2]);snapshot(&s,&peers[3]);
                }
            }
            publication(&w,step,fault&&step==1);
            let who=if r.below(2)==0 { [&a,&b] } else { [&b,&a] };
            let at=step*10+6;
            for (i,p) in who.into_iter().enumerate() {
                let (text,kinds,full)=compare(&s,&mut db,p,at,false);
                let (tool,_,_)=compare(&s,&mut db,p,at,true);count+=2;
                if step<3 && seed==12351 {println!("HOOK step={step} side={i} stop={text:?} tool={tool:?}");}
                log.push_str(&format!("{}:{step}:{i}:{text:?}/{tool:?};",p.key().identity().session_id));
                if step>0 {assert!(!kinds.is_empty(),"empty at {step}");}
                accept(&w,full);
                if i==0 && step>0 {
                    if r.below(3)==0 {drop(w);w=Writers::open(&s).unwrap();restarts+=1;}
                    else if !fault {snapshot(&s,&peers[1]);snapshot(&s,&peers[2]);}
                }
                let (_,again,_)=compare(&s,&mut db,p,at+1,false);count+=1;
                assert!(again.is_empty(),"repeated {again:?}");
            }
        }
        use sha2::{Sha256,Digest};
        println!("SERIES {seed} {:x} reads={count} absent={absent} decode_attempts={decoded} restarts={restarts}",Sha256::digest(log.as_bytes()));
    }
}
#[test]
fn review1235b_race() {
    let (_tmp,s,w,mut db,p,_)=fixture();
    let _peers=cohort(&mut db);
    publication(&w,0,false);
    let (a,b)=std::sync::mpsc::channel();
    let (c,d)=std::sync::mpsc::channel();
    cache::DECODING.set(Some(Box::new(move||{a.send(()).unwrap();d.recv_timeout(Duration::from_secs(3)).unwrap();})));
    cache::decode_beside(&s,&p);
    b.recv_timeout(Duration::from_secs(3)).unwrap();
    publication(&w,1,false);
    std::thread::scope(|scope| {
        let stop=scope.spawn(||writer::snapshot(&s,Main,|tx|read(tx,&p,17,None)).unwrap());
        std::thread::sleep(Duration::from_millis(80));
        let waiting=!stop.is_finished();c.send(()).unwrap();
        let r=stop.join().unwrap();
        let fresh=read(&db.transaction().unwrap(),&p,17,None).unwrap();
        println!("RACE waiting={waiting} output={:?}",output(&r).0);
        assert!(waiting);assert_eq!(output(&r),output(&fresh));assert!(!output(&r).2.is_empty());
    });
}
#[test]
fn review1235b_mixed() {
    let (_tmp,s,_w,mut db,p,_)=fixture();
    let peers=cohort(&mut db);
    db.execute_batch("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (3,'test','p','x.js','extra',0,1);
    INSERT INTO known_states(worktree_id,check_id,outcome,validity) SELECT 'w',id,'pass','stale' FROM checks").unwrap();
    let peer=&peers[0];
    writer::snapshot(&s,Main,|tx|cache::decode(tx,peer.key())).unwrap();
    assert!(has(&s,"one"));
    writer::snapshot(&s,Main,|tx| {
        let cold=cache::cold(tx,&p);
        println!("MIXED peer=2 next=3 cold={cold}");
        if cold {cache::decode(tx,p.key())?;}
        Ok(())
    }).unwrap();
    println!("MIXED after_background peer={} next={}",has(&s,"one"),has(&s,"w"));
}

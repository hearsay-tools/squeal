
// Probe on 512a29783f. Use running and ends to open the uncut flight, not the cut fixture.
fn review1384(i: usize, k:usize, seed: u64) {
    use std::os::unix::fs::symlink;
    let fail = i % 2 == 0;
    let value = |bad:bool| if bad {"export default 0;"} else {"export default 1;"};
    let (t, first)=start_files(&format!("rv{i}"), |_|Seed::default());
    first.shutdown().unwrap();
    let root=t.0.join("repo");
    let git=|args:&[&str]| {let r=Command::new("git").args(["-c","user.name=T","-c","user.email=t@example.org"]).args(args).current_dir(&root).output().unwrap(); assert!(r.status.success(),"{r:?}")};
    let read = if k==3 || k==4 {"./pick"} else {"./pick.js"};
    t.write("pick.js",value(if k==4 {!fail} else {fail}));
    if k==4 {t.write("pick.mjs",value(fail))}
    if k==5 {
        t.write("a.js",value(fail)); t.write("b.js",value(!fail));
        fs::rename(root.join("pick.js"),root.join("spare.js")).unwrap();
        symlink("a.js",root.join("pick.js")).unwrap();
    }
    let source=r#"import {it} from 'vitest';import './y.mjs';import value from 'IMPORT';
import {appendFileSync,writeFileSync,existsSync} from 'node:fs';
it('held',{timeout:60000},async()=>{appendFileSync('../did-slow','x');writeFileSync('../entered','1');
while(existsSync('../gate'))await new Promise(r=>setTimeout(r,10)); if(!value)throw Error('real failure');});"#;
    t.write("slow.test.mjs",&source.replace("IMPORT",read));
    if k==0 {
        let inputs=["r0","r1","r2","r3","r4","other","slow"].map(|n|format!(r#""{n}.test.mjs":["*.flag"]"#)).join(",");
        t.write("squeal.config.json",&format!(r#"{{"coverage":{{"enabled":false}},"inputs":{{{inputs}}}}}"#));
    }
    if k==7 || k==8 {
        git(&["add","."]);git(&["commit","-qm","initial"]);
        if k==8 {
            git(&["checkout","-qb","other"]);t.write("pick.js",value(!fail));git(&["commit","-qam","change"]);git(&["checkout","-q","-"]);
        }
    }
    let mut reg=t.reg();reg.whole_listing=0;
    let mut e=WorktreeEngine::start(reg,Seed::default(),0).unwrap();ready(&mut e);
    let mut s=running(&t,&mut e,2);
    let slow=super::busy::file(&e,"slow.test.mjs");
    let original=e.handover().claimed.into_iter().find(|c|c.file.path=="slow.test.mjs").unwrap().run;
    if k==11 {e.request(std::slice::from_ref(&slow.file),now()+90_000).unwrap();}
    if k==12 {e.await_files(&[(slow.file.clone(),slow.key.clone())]);}
    ends(&t,&mut e,&mut s,2);
    if seed%2==1 {s.change(&t,&mut e,"leaf.mjs","export default 3;");}
    s.until(&mut e,|s,_|!s.parts.is_empty());
    let aside=s.parts[0];
    assert_eq!(aside,!matches!(k,11|12),"did not take expected path: {:?}",s.parts);
    if aside {
        assert!(!e.control().ready && e.control().running && e.control().settling);
        assert!(e.named_view().files().all(|f| f.path!="slow.test.mjs" || !f.current));
        assert!(e.holding(e.control().revision,&[(slow.file.clone(),slow.key.clone())]).is_none());
        assert_eq!(e.request(std::slice::from_ref(&slow.file),now()+30_000).unwrap_err().kind(),std::io::ErrorKind::WouldBlock);
        assert!(e.handover().claimed.iter().any(|c| c.run==original));
        if seed%3==0 {s.until(&mut e,|s,_|s.runs("leaf")>0);}
        let observe=|s:&mut Seen,e:&mut WorktreeEngine|{let before=e.control().revision;e.reconcile();s.until(e,|_,e|e.control().revision>before)};
        match k {
            0=>{s.change(&t,&mut e,"transient.flag","x");fs::remove_file(root.join("transient.flag")).unwrap();observe(&mut s,&mut e);},
            1=>s.change(&t,&mut e,"pick.js",value(!fail)),
            2=>{s.change(&t,&mut e,"y.mjs","export default 9;");s.change(&t,&mut e,"y.mjs","export default 2;");},
            3=>s.change(&t,&mut e,"pick.mjs",value(!fail)),
            4=>{fs::remove_file(root.join("pick.mjs")).unwrap();observe(&mut s,&mut e);},
            5=>{symlink("b.js",root.join("new-link")).unwrap();fs::rename(root.join("new-link"),root.join("pick.js")).unwrap();observe(&mut s,&mut e);},
            6=>s.change(&t,&mut e,"squeal.config.json",r#"{"coverage":{"enabled":false},"runner":{"tierSize":3}}"#),
            7=>{git(&["commit","-qam","checkpoint"]);e.reconcile();},
            8=>{git(&["checkout","-q","other"]);observe(&mut s,&mut e);},
            9=>{s.until(&mut e, |s,e|s.runs("leaf")>0 && !e.control().executing);e.hold_until(Some(now()+25_000));s.later=31_000;s.change(&t,&mut e,"leaf.mjs","export default 1;");},
            10=>{for n in 0..(2+seed%5){s.change(&t,&mut e,"leaf.mjs",&format!("export default {};",n+10));}},
            13=>{let owed=e.handover().claimed;e.shutdown().unwrap();let mut reg=t.reg();reg.whole_listing=0;e=WorktreeEngine::start(reg,Seed::default(),0).unwrap();e.owe(owed.into_iter().map(|c|c.file));},
            14=>{s.change(&t,&mut e,"leaf.test.mjs","import {it} from 'vitest'; import v from './pick.js';it('leaf',()=>{if(!v)throw Error('leaf')});");s.until(&mut e,|s,e|s.runs("leaf")>0 && !e.control().executing);s.change(&t,&mut e,"pick.js",value(!fail));},
            _=>{}
        }
    }
    s.until(&mut e,|s,e|s.runs("slow")>0 && e.control().ready && !e.control().running);
    let old=s.saved.iter().find(|(_,b)|b.run.run_id==original).and_then(|(_,b)|b.files.iter().find(|f|f.file==slow.file)).map(|f|f.decision);
    let warm=super::busy::file(&e,"slow.test.mjs");
    let news:usize=s.of("slow").map(|(_,f)|f.transitions.len()).sum();
    let did_slow=did(&t,"slow");
    if k==0 {assert!(old!=Some(Decision::Accepted) && did_slow>1,"BAR_MISSED accepted original={old:?}, runs={did_slow}, lists={:?}",s.parts);}
    let keys=|e:&WorktreeEngine| {let mut rows:Vec<_>=e.status().files.into_iter().map(|f|(f.file.path,f.key)).collect();rows.sort();rows};
    let warm_keys=keys(&e);
    let current=|e:&WorktreeEngine|{let mut rows:Vec<_>=e.status().files.into_iter().filter(|f|f.current).map(|f|(f.file.path,f.key,f.known.unwrap().states[0].outcome)).collect();rows.sort_by(|a,b|a.0.cmp(&b.0));rows};
    let have=current(&e);
    let requested:Vec<_>=e.status().files.into_iter().filter(|f|f.current || f.file==slow.file).map(|f|f.file).collect();
    e.shutdown().unwrap();
    let mut cold=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();ready(&mut cold);
    cold.request(&requested,now()+90_000).unwrap();
    let mut cs=Seen::new();cs.until(&mut cold,|_,e|e.control().ready && !e.control().running && e.status().files.iter().filter(|f|requested.contains(&f.file)).all(|f|f.current));
    let answer=super::busy::file(&cold,"slow.test.mjs");
    let expected=answer.known.as_ref().unwrap().states[0].outcome;
    let cold_keys=keys(&cold);let want=current(&cold);cold.shutdown().unwrap();
    println!("OBS i={i} k={k} seed={seed} fail={fail} aside={aside} saved={old:?} runs={did_slow} news={news} expected={expected:?} current={} parts={:?}",have.len(),s.parts);
    assert!(warm.current,"NO ANSWER");
    assert_eq!(have,want,"WRONG RESULT OR KEY");assert_eq!(warm_keys,cold_keys,"COLD KEY");
    assert_eq!(news,usize::from(expected==Outcome::Fail),"LOST OR DOUBLED NEWS");
    assert!(s.of("slow").all(|(_,f)|f.states[0].outcome==expected),"EARLY WRONG ANSWER");
    if matches!(k,9|10|11|12|15){assert_eq!(did_slow,1,"REPEATED UNCHANGED");}
    if k==9 {assert_eq!(s.parts.last(),Some(&false));}
}
#[test]
#[ignore]
fn review_sequences(){
 let shard:usize=std::env::var("SHARD").unwrap().parse().unwrap();
 let handles:Vec<_>=(0..2).map(|part|std::thread::Builder::new().name(format!("rv{part}")).spawn(move || { let mut bad=vec![];
 for i in (0..176).filter(|i|i%3==shard && (i/3)%2==part) {
    let seed=(1384u64 + i as u64).wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let k=(i*7+i/16)%16;
    println!("BEGIN i={i} k={k} seed={seed}");
    if std::panic::catch_unwind(||review1384(i,k,seed)).is_err() {println!("BAD i={i} k={k} seed={seed}");bad.push(i);}
 }
 bad }).unwrap()).collect(); let bad:Vec<_>=handles.into_iter().flat_map(|h|h.join().unwrap()).collect(); assert!(bad.is_empty(),"{bad:?}");
}
#[test]
#[ignore]
fn review_fault(){ review1384(0,0,1385); }
#[test]
#[ignore]
fn review_two_clocks() {
    let (t,mut e)=start("two-clocks","throw Error('held');");
    let mut s=running(&t,&mut e,2);ends(&t,&mut e,&mut s,2);
    s.until(&mut e,|s,e|s.parts==[true] && s.runs("leaf")>0 && !e.control().executing);
    // Observe the first 30 s expiry, interrupt its whole scan before publication.
    s.later=31_000;
    s.until(&mut e,|s,e|e.closes_listing() || s.runs("slow")>0);
    println!("CLOCK 1 closing={} walks={} lists={:?} slow={}",e.closes_listing(),e.discovered_closures(),s.parts,s.runs("slow"));
    assert!(e.closes_listing() && e.discovered_closures()>4);
    t.write("leaf.mjs","export default 3;"); e.reconcile();
    s.until(&mut e,|s,e|s.runs("slow")>0 || s.runs("leaf")>1 && !e.control().executing);
    println!("CLOCK 1 interrupted lists={:?} slow={}",s.parts,s.runs("slow"));
    assert_eq!(s.parts,[true,true]);
    // A second expiry. This edit must not get a third partial publication.
    s.later=62_000;
    t.write("leaf.mjs","export default 4;"); e.reconcile();
    s.until(&mut e,|s,_|s.runs("slow")>0);
    println!("CLOCK 2 lists={:?} slow={:?} leaf={:?}",s.parts,s.of("slow").map(|(n,f)|(n,f.transitions.len())).collect::<Vec<_>>(),s.of("leaf").map(|(n,_)|n).collect::<Vec<_>>());
    e.shutdown().unwrap();
    assert_eq!(s.parts[2],false,"SECOND EXPIRY DID NOT FORCE A WHOLE LIST");
}

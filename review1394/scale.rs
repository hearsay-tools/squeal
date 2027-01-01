use super::*;
use super::scratch::{project, spec};
fn turn(e:&mut WorktreeEngine,now:u64) {
    let b=pump(e,now);
    if let Some(b)=b {for f in b.files {if f.decision==Decision::Accepted {println!("SAVE {now} {} count={} outcome={:?}",f.file.path,e.count1394(),f.states.first().map(|s|s.outcome));}}}
    assert!(e.control().problem.is_none());
}
fn current(e:&WorktreeEngine,name:&str)->Option<Outcome> {
    let s=e.status();let f=s.files.iter().find(|f| f.file.path==name && f.current)?;
    f.known.as_ref()?.states.first().map(|s|s.outcome)
}
fn exercise(n:usize) {
    let t=Scratch::new(&format!("scale{n}"));
    let body=format!("for(let i=0;i<{n};i++)if(fs.readdirSync(`d${{i}}`).includes('bad.tmp'))throw 1;");
    project(&t,"*.tmp\n",&[],&[],&body);
    t.write("vitest.config.mjs","export default {test:{cache:false,include:['*.test.mjs','d*/*.test.mjs']}};");
    for i in 0..n {fs::create_dir(t.0.join(format!("repo/d{i}"))).unwrap();t.write(&format!("d{i}/keep"),"ok");}
    let mut e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();
    until(||{turn(&mut e,0);current(&e,"a.test.mjs")==Some(Outcome::Pass) && !e.status().running});
    let mut now=0;
    for k in 0..8 {
        now+=120;
        for i in 0..n {t.write(&format!("d{i}/{k}.tmp"),"x");}
        e.reconcile();turn(&mut e,now);
        let s=e.status();println!("ARM n={n} k={k} hidden={} ready={} current={:?}",e.count1394(),s.ready,current(&e,"a.test.mjs"));
        if e.count1394()==n {break;}
    }
    assert_eq!(e.count1394(),n);
    t.write("d0/bad.tmp","x");
    e.reconcile();
    until_in(15,||{turn(&mut e,now);e.control().ready && !e.control().running && current(&e,"a.test.mjs").is_none()});
    let start=Instant::now();
    for _ in 0..2000 {pump(&mut e,now);}
    let idle=start.elapsed().as_micros();let start=Instant::now();
    for _ in 0..10 {e.reconcile();turn(&mut e,now);}
    println!("SCALE n={n} hidden={} idle_us={idle} forced_us={}",e.count1394(),start.elapsed().as_micros());
    let path="d0/new.test.mjs";spec(&t,path,"throw 1");
    let clock=Instant::now();let mut list=None;let mut free=None;
    loop {
        let ms=clock.elapsed().as_millis() as u64;turn(&mut e,now+ms);
        if list.is_none() && e.status_view().files().any(|f|f.path==path){list=Some(ms);}
        if free.is_none() && e.count1394()==0 {free=Some(ms);}
        let a=current(&e,"a.test.mjs");let b=current(&e,path);
        assert_ne!(a,Some(Outcome::Pass),"wrong pass on hidden reader");
        if (a.is_some() && b.is_some()) || ms>35000 {
            println!("NATIVE n={n} listed={list:?} free={free:?} end={ms} reader={a:?} new={b:?}");
            assert_eq!(a,Some(Outcome::Fail));assert_eq!(b,Some(Outcome::Fail));break;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    e.shutdown().unwrap();
}
#[test] fn one(){exercise(1);}
#[test] fn sixteen(){exercise(16);}
#[test] fn many(){exercise(128);}

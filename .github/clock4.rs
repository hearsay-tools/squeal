fn review_idle(t: Scratch, runs:usize) -> Idle {
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"p","include":["*.test.mjs"]}],"runner":{"tierSize":1},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write("a.test.mjs","import test from 'node:test';import n from './n.mjs';test('works',()=>{if(n!==1)throw Error('wrong')})");
    for i in 1..runs {
        t.write(&format!("z{i}.test.mjs"),"import test from 'node:test';test('works',()=>{})");
    }
    let tool=t.0.join("git");
    fs::write(&tool,"#!/bin/sh\ncase \" $* \" in *' status '*) echo status >> \"${0%/*}/count\";;esac\nexec /usr/bin/git \"$@\"\n").unwrap();
    fs::set_permissions(&tool,fs::Permissions::from_mode(0o755)).unwrap();
    commit(&t);
    let e=WorktreeEngine::start(t.reg_with(tool),Seed::default(),0).unwrap();
    let mut idle=Idle{t,e,now:0,ahead:1000,grants:0};
    idle.settle(); idle
}
fn counters(idle:&Idle)->(u64,u64){
    let full=squeal_engine::assembly::review_total();
    let git=fs::read_to_string(idle.t.0.join("count")).unwrap().lines().count() as u64;
    (full,git)
}
#[test]
fn review_twenty(){
    for queued in [false,true] {
        let mut idle=review_idle(Scratch::new("twenty"),1);
        idle.run();
        idle.ends(&Outcome::Pass);
        let (f,g)=counters(&idle);
        let mut during=(0,0);
        let mut after=0;
        let mut sample=vec![];
        for i in 1..=20 {
            let old=idle.e.status().files[0].key.clone();
            idle.grants=0;
            idle.t.write("a.test.mjs",&format!("import test from 'node:test';test('works',()=>{{}}); // {i}"));
            until(||{idle.now+=25;idle.settle();let status=idle.e.status();status.files[0].key!=old && !status.files[0].current});
            if queued {for _ in 0..15 {idle.tick();}}
            let (a,b)=counters(&idle);
            let before=idle.now;
            idle.grants=usize::MAX;
            until(||{idle.now+=25;idle.settle();idle.e.status().files[0].current});
            idle.grants=0;
            idle.ends(&Outcome::Pass);
            println!("ROUND queued={queued} i={i}");
            let (c,d)=counters(&idle);
            during.0+=c-a;during.1+=d-b;
            let ticks:Vec<_>=(1..=8).filter(|_|idle.tick()).collect();
            if i<4 {sample.push((idle.now-before-8*TICK,ticks.clone()));}
            after+=ticks.len();
        }
        let (x,y)=counters(&idle);
        println!("COUNTS delayed={queued} 20 edits, full={} git={} run_only={during:?} after_run={after} first={sample:?}",x-f,y-g);
        idle.e.shutdown().unwrap();
    }
}
#[test]
fn review_without_event(){
    for mode in ["silent","announced","global","dangling","mmap","quiet"] {
        let t=Scratch::new(mode);
        let list=t.0.join("ignores");
        fs::write(&list,"").unwrap();
        git(&t,&["config","core.excludesFile",list.to_str().unwrap()]);
        let mut idle=review_idle(t,5);
        idle.t.write("extra","data");idle.told();
        idle.run();
        let initial=idle.e.status();
        let target=initial.files.iter().find(|f| f.current).unwrap();
        assert_eq!(target.file.path,"a.test.mjs");
        idle.sleep();
        let before=idle.e.ledger().number();
        let at=idle.now;
        let mut pruned=0;
        match mode {
            "global"=>fs::write(&list,"extra\n").unwrap(),
            "dangling"=>{std::os::unix::fs::symlink("nowhere",idle.t.0.join("repo/dangling")).unwrap();pruned=idle.e.review_drop(false);},
            "mmap"=>{
                let m=Command::new("/usr/bin/python3").args(["-c","import mmap,sys; f=open(sys.argv[1],'r+b'); m=mmap.mmap(f.fileno(),0);m[15:16]=b'2';m.flush();m.close();f.close()"])
                    .arg(idle.t.0.join("repo/n.mjs")).status().unwrap();assert!(m.success());
                assert_eq!(fs::read_to_string(idle.t.0.join("repo/n.mjs")).unwrap(),"export default 2;");
                pruned=idle.e.review_drop(false);
            },
            _=>{idle.t.write("n.mjs","export default 2;");pruned=idle.e.review_drop(mode=="announced");assert!(pruned>0);}
        }
        let mut launches=0;
        if mode=="quiet" {
            for _ in 0..10 {idle.tick();if idle.e.ledger().number()>before{break;}}
        } else {
            for _ in 0..4 {
                idle.now+=20000;
                idle.grants=1;
                until(||{idle.now+=25;idle.settle();idle.e.ledger().number()>before || idle.grants==0});
                launches+=1-idle.grants;
                if idle.e.ledger().number()>before{break;}
            }
        }
        let elapsed=idle.now-at;
        println!("DROPPED {mode} elapsed={elapsed}ms pruned={pruned} grants={launches} revision={before}->{}",idle.e.ledger().number());
        assert!(idle.e.ledger().number()>before && elapsed<=300000,"{mode}");
        idle.grants=usize::MAX;
        until(||{idle.now+=25; idle.settle();idle.e.status().files.iter().all(|f|f.current)});
        let s=idle.e.status();
        let a=s.files.iter().find(|f|f.file.path=="a.test.mjs").unwrap();
        let wanted=if matches!(mode,"global"|"dangling"){Outcome::Pass}else{Outcome::Fail};
        let actual=a.known.as_ref().unwrap().states[0].outcome;
        println!("DROPPED_END {mode} {actual:?} changed_key={}",target.key!=a.key);
        assert_eq!(wanted,actual,"{mode}");
        if wanted==Outcome::Fail{assert_ne!(target.key,a.key);}
        idle.e.shutdown().unwrap();
    }
}
#[test]
fn review_busy(){
    let t=Scratch::new("busy");
    let list=t.0.join("exclude");
    fs::write(&list,"").unwrap();
    git(&t,&["config","core.excludesFile",list.to_str().unwrap()]);
    let mut idle=review_idle(t,20);
    idle.t.write("extra","data");idle.told();
    idle.run();idle.sleep();
    let start=idle.now;
    for i in 1..=16 {
        let before=idle.e.ledger().number();
        idle.now+=20000;
        if i%4==0 {fs::write(&list,if i%8==4{"extra\n"}else{""}).unwrap();}
        idle.run();
        let after=idle.e.ledger().number();
        println!("BUSY round={i} age={}ms revision={before}->{after}",idle.now-start);
        assert_eq!(after>before,i%4==0);
    }
    idle.e.shutdown().unwrap();
}

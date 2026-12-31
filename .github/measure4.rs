fn review_idle(t: Scratch, runs:usize) -> Idle {
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"p","include":["*.test.mjs"]}],"runner":{"tierSize":1},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write("a.test.mjs","import test from 'node:test';import n from './n.mjs';test('works',()=>{if(n!==1)throw Error('wrong')})");
    for i in 1..runs {
        t.write(&format!("late-{i}.mjs"),"export default 1;");
        t.write(&format!("z{i}.test.mjs"),&format!("import test from 'node:test';test('works',async()=>{{const n='{i}';await import(['.','late-'+n+'.mjs'].join('/'));}})"));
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
fn review_twenty_backlog(){
    let mut idle=review_idle(Scratch::new("backlog"),21);
    idle.run();
    let (a,b)=counters(&idle);
    let mut ticks=0;
    let mut during=(0,0);
    for i in 1..=20 {
        let rev=idle.e.ledger().number();
        idle.t.write("other.txt",&format!("changed {i}"));
        idle.told();
        assert!(idle.e.ledger().number()>rev);
        for _ in 0..15 {idle.tick();}
        let (c,d)=counters(&idle);
        idle.run();
        let (x,y)=counters(&idle);
        during.0+=x-c;during.1+=y-d;
        ticks+=(1..=8).filter(|_|idle.tick()).count();
        let (f,g)=counters(&idle);
        println!("COUNTER backlog i={i} full={} git={} ticks={ticks}",f-a,g-b);
    }
    let (x,y)=counters(&idle);
    assert!(idle.e.status().files.iter().all(|f| f.current));
    println!("COUNTS backlog full={} git={} during={during:?} ticks={ticks}",x-a,y-b);
    idle.e.shutdown().unwrap();
}

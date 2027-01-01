use super::*;
use super::scratch::{project, spec, git};
use std::{collections::BTreeMap, os::unix::fs::symlink};
type Saved = (String, String, bool);
type Rows = BTreeMap<String, (String,Option<bool>)>;
fn step(e:&mut WorktreeEngine, now:u64, saved:&mut Vec<Saved>) {
    if let Some(b)=pump(e, now) {
        for r in b.files {
            if r.decision==Decision::Accepted {
                saved.push((r.file.path,r.key,r.states.iter().any(|s|s.outcome==Outcome::Fail)));
            }
        }
    }
    assert!(e.control().problem.is_none(),"{:?}",e.control().problem);
}
fn settle(e:&mut WorktreeEngine, now:u64, saved:&mut Vec<Saved>) -> Rows {
    let mut still = 0;let mut steps=0;
    until_in(30,|| {
        step(e,now,saved);
        let s=e.status_view();
        steps+=1;
        if steps==500 {println!("WAITING {:?} {:?}",e.status(),e.unfinished().collect::<Vec<_>>())}
        if s.control().ready && !s.control().running && (s.files().all(|f|!f.queued)||steps>500) {still+=1} else {still=0}
        still>=8
    });
    e.status().files.into_iter().map(|f| {
        let failed=f.known.filter(|_|f.current).map(|k|k.states.iter().any(|s|s.outcome==Outcome::Fail));
        (f.file.path,(f.key,failed))
    }).collect()
}
fn start(t:&Scratch)->WorktreeEngine {WorktreeEngine::start(t.reg(), Seed::default(),0).unwrap()}
struct Scene { t: Scratch, e:WorktreeEngine, now:u64, saved:Vec<Saved> }
impl Scene {
    fn new(t:Scratch)->Self {
        let e=start(&t);
        let mut b=Self{t,e,now:0,saved:vec![]};
        b.check("initial",false);
        b
    }
    fn check(&mut self, what:&str, hidden:bool) {
        println!("AT {what} {}",self.now);
        self.e.reconcile();
        let hot=settle(&mut self.e,self.now,&mut self.saved);
        let mut c=start(&self.t);
        let cold=settle(&mut c,0,&mut vec![]);
        c.shutdown().unwrap();
        assert_eq!(self.e.hidden1394(),hidden,"{what}");
        let brief=|r:&Rows|r.iter().map(|(n,(_,v))|format!("{n}:{}", match v {None=>"-",Some(true)=>"F",_=>"P"})).collect::<Vec<_>>();
        println!("CHECK {what} hidden={hidden} saved={} hot={:?} cold={:?}",self.saved.len(),brief(&hot),brief(&cold));
        let check=|kind:&str,n:&str,k:&str,f:bool| {
            let Some((ck,cf))=cold.get(n) else {panic!("WRONG {what} {kind} removed {n}")};
            if let Some(cf)=cf {assert_eq!(f,*cf,"WRONG {what} {kind} {n}")} else {println!("NO ORACLE {what} {n}");}
            if k!=ck {println!("OLD KEY? {what} {kind} {n} hot={k} cold={ck}");}
        };
        for (n,k,f) in self.saved.drain(..) {check("stored",&n,&k,f);}
        for (n,(k,f)) in &hot {if let Some(f)=f {check("current",n,k,*f);}}
        assert!(hot.keys().eq(cold.keys()),"inventory {what}");
        for n in ["a.test.mjs","late.test.mjs","a.test.js"] {
            if let Some((_,f))=hot.get(n) {
                if hidden {assert!(f.is_none(),"HIDDEN KEY {what} {n}");}
                else if cold[n].1.is_some() {assert!(f.is_some(),"missing {what} {n}");}
            }
        }
    }
    fn moves(&mut self) {
        for i in 0..8 {
            self.now+=120;
            self.t.write(&format!("data/m{i}.tmp"),"x");
            self.e.reconcile();
            step(&mut self.e,self.now,&mut self.saved);
            if self.e.hidden1394(){break}
        }
        assert!(self.e.hidden1394(),"writer failed to hide");
        self.check("just hidden",true);
    }
    fn wake(&mut self){
        for _ in 0..5 {
            self.now+=32_000;
            settle(&mut self.e,self.now,&mut self.saved);
            if !self.e.hidden1394(){break}
        }
        assert!(!self.e.hidden1394(),"not free");
        self.check("timer",false);
    }
    fn end(mut self){self.e.shutdown().unwrap();}
}
const LIST:&str="if(fs.readdirSync('data').includes('bad.tmp'))throw Error('bad')";
fn basic(name:&str)->Scratch {
    let t=Scratch::new(name);
    project(&t,"*.tmp\ncache/\n",&["data/file","data/sub/keep"],&["data/cache/keep"],LIST);
    t
}
fn head()->bool {std::env::var("SIDE").unwrap()=="head"}
fn arm(b:&mut Scene) {
    for i in 0..3 {
        b.now+=120;b.t.write(&format!("data/m{i}.tmp"),"x");
        b.e.reconcile();step(&mut b.e,b.now,&mut b.saved);
        println!("EDGE {i} hidden={} ready={} state={:?}",b.e.hidden1394(),b.e.status().ready,b.e.status().files.iter().map(|f|(&f.file.path,f.current)).collect::<Vec<_>>());
    }
}
fn config_case(name:&str,add:bool){
    let t=basic("config");let fixture="if(process.env.BAD==='1')throw Error('cfg')";
    t.write("vitest.config.mjs",&format!("import fs from 'node:fs';export default {{test:{{cache:false,include:['*.test.mjs'],env:{{BAD:fs.readdirSync('data').includes('{name}')?'1':'0'}}}}}};"));
    spec(&t,"cfg.test.mjs",fixture);
    let mut b=Scene::new(t);arm(&mut b);let hidden=b.e.hidden1394();b.check("config armed",hidden);
    b.t.write(&format!("data/{name}"),"x");if add {spec(&b.t,"fresh.test.mjs",fixture);}
    let mut wrong=0;
    for (stage,offset) in [("immediate",0),("released",32000),("confirmed",33000)] {
        b.now+=offset;
        if stage!="released" {b.e.reconcile();}
        let hot=settle(&mut b.e,b.now,&mut b.saved);let mut c=start(&b.t);let cold=settle(&mut c,0,&mut vec![]);c.shutdown().unwrap();
        println!("CFG {name} add={add} {stage} hidden={} saved={:?}",b.e.hidden1394(),b.saved);
        for (n,(_,cf)) in &cold {
            let f=hot.get(n).and_then(|v|v.1);
            let stale=f.is_some() && cf.is_some() && f!=*cf;
            let bad=b.saved.iter().any(|(path,_,fail)|n==path && cf.is_some_and(|want|want!=*fail));
            println!("CFG {name} add={add} {stage} {n} warm={f:?} cold={cf:?} wrong_current={stale} wrong_stored={bad}");
            if stale || bad {wrong+=1;}
        }
        b.saved.clear();
    }
    b.end();assert_eq!(wrong,0,"warm and cold disagreed");
}
#[test] fn config_ignored(){config_case("bad.tmp",false);}
#[test] fn config_untracked(){config_case("bad.mjs",false);}
#[test] fn config_new_reader(){config_case("bad.tmp",true);}

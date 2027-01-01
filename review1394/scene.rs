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
    let mut still = 0;
    until_in(30,|| {
        step(e,now,saved);
        let s=e.status_view();
        if s.control().ready && !s.control().running && s.files().all(|f|!f.queued) {still+=1} else {still=0}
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
        for n in ["a.test.mjs","late.test.mjs","a.test.js","test_sample.py"] {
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
#[test]
fn reader(){
    let mut b=Scene::new(basic("reader"));
    b.moves();
    spec(&b.t,"late.test.mjs",LIST);
    b.t.write("data/bad.tmp","x");
    b.check("second reader",true);
    b.wake();
    fs::remove_file(b.t.0.join("repo/data/bad.tmp")).unwrap();
    b.check("restored",false);
    b.end();
}
#[test]
fn dependencies(){
    let t=basic("deps");
    symlink("data",t.0.join("repo/link")).unwrap();
    t.write("squeal.config.json",r#"{"inputs":{"glob.test.mjs":["data/cache/**"]},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    for (n,s) in [
        ("file","read('data/file','old')"),("missing","if(fs.existsSync('data/late.tmp'))throw 1"),
        ("child","if(fs.readdirSync('data/sub').includes('bad'))throw 1"),
        ("link","if(fs.readdirSync('link').includes('bad.tmp'))throw 1"),
        ("glob","if(execFileSync('/bin/ls',['data/cache']).toString().includes('new'))throw 1"),
        ("deep","if(fs.readdirSync('data',{recursive:true}).some(x=>x.endsWith('bad')))throw 1"),
        ("cfg","read('data/settings','ok')")
    ] {spec(&t,&format!("{n}.test.mjs"),s);}
    t.write("data/settings","ok");
    let change=|t:&Scratch,bad:bool|{
        t.write("data/file",if bad {"new"} else {"old"});
        t.write("data/settings",if bad {"bad"} else {"ok"});
        for n in ["data/late.tmp","data/bad.tmp","data/sub/bad","data/cache/new"] {
            if bad {t.write(n,"new")} else {fs::remove_file(t.0.join("repo").join(n)).unwrap()}
        }
    };
    let mut b=Scene::new(t);
    change(&b.t,true);b.check("before",false);
    change(&b.t,false);b.check("before-back",false);
    b.moves();
    change(&b.t,true);b.check("during",true);
    b.e.lost1394();b.check("loss",true);
    b.t.write("data/.gitignore","extras/\n");b.check("ignore",true);
    b.wake();
    change(&b.t,false);b.check("after",false);
    b.end();
}
#[test]
fn replacement(){
    let t=basic("replace");
    spec(&t,"file.test.mjs","read('data/file','old')");
    let root=t.0.join("repo");let d=root.join("data");let away=t.0.join("away");
    fs::create_dir(root.join("other")).unwrap();t.write("other/file","different");t.write("other/bad.tmp","");
    let mut b=Scene::new(t); b.moves();
    fs::rename(&d,&away).unwrap();b.check("removed",true);
    fs::create_dir(&d).unwrap();b.t.write("data/file","new");b.t.write("data/bad.tmp","");b.check("other",true);
    fs::rename(&d,root.join("second")).unwrap();symlink("other",&d).unwrap();b.check("link",true);
    fs::remove_file(&d).unwrap();fs::rename(away,&d).unwrap();b.check("back",true);
    b.wake();b.end();
}
#[test]
fn jest(){
    let (_home,kit)=jest_looks::kit(); let t=Scratch::new("jest");
    cancel::link(&t,"jest",kit);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    fs::create_dir(t.0.join("repo/data")).unwrap();t.write(".gitignore","node_modules/\n*.tmp\n");
    t.write("package.json",r#"{"name":"kit","private":true}"#);
    t.write("squeal.config.json",r#"{"jest":[{"name":"kit","config":"jest.config.js"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write("jest.config.js","module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.js','<rootDir>/f.test.js']};");
    t.write("a.test.js",&format!("const fs=require('fs');test('x',()=>{{{LIST}}});"));
    t.write("f.test.js","test('f',()=>expect(require('./data/v')).toBe(1));");
    t.write("data/v.js","module.exports=1;");
    let mut b=Scene::new(t);b.moves();b.t.write("data/bad.tmp","");b.t.write("data/v.js","module.exports=2;");
    b.check("jest",true);b.wake();b.end();
}
#[test]
fn py(){
    let t=Scratch::new("py");python::python(&t);
    fs::create_dir(t.0.join("repo/data")).unwrap();
    t.write(".gitignore",".venv/\n.pytest_cache/\n__pycache__/\n*.tmp\n");
    t.write("test_sample.py","import os\ndef test_it(): assert 'bad.tmp' not in os.listdir('data')\n");
    let mut b=Scene::new(t);b.moves();b.t.write("data/bad.tmp","");b.check("py",true);b.wake();b.end();
}

use super::*;
use super::scratch::{project, spec, git};
use squeal_keys::files::{blob_hash, names_hash, ObjectFormat};
use squeal_engine::revision::Content;

fn names(t:&Scratch,dir:&str)->String {
    let names:Vec<_>=fs::read_dir(t.0.join("repo").join(dir)).unwrap().map(|e|e.unwrap().file_name().into_string().unwrap()).collect();
    names_hash(&names)
}
fn has(e:&WorktreeEngine,p:&str,h:&str)->bool {
    let l=e.ledger();
    l.paths().lookup(p.as_bytes()).is_some_and(|id| l.hash(id)==Content::Present(h))
}
struct Writer {t:Scratch,e:WorktreeEngine,clock:Instant}
impl Writer {
    fn step(&mut self)->bool {
        pump(&mut self.e,self.clock.elapsed().as_millis() as u64);
        assert!(self.e.control().problem.is_none(),"{:?}",self.e.control().problem);
        self.e.hidden1394()
    }
    fn sample(&mut self,what:&str,dir:&str,files:Vec<String>,tests:Vec<String>) {
        let start=Instant::now();let mut hidden=false;
        let target=names(&self.t,dir);
        let listing=format!("{dir}/");
        let blobs:Vec<_>=files.iter().map(|p|(p,blob_hash(&fs::read(self.t.0.join("repo").join(p)).unwrap(),ObjectFormat::Sha1))).collect();
        let mut disk=None;let mut inventory=None;
        loop {
            hidden|=self.step();
            let now=start.elapsed().as_millis();
            if disk.is_none() && self.e.hash1394(&listing)==Some(target.as_str()) && blobs.iter().all(|(p,h)|has(&self.e,p,h)) { disk=Some(now); }
            if inventory.is_none() && !tests.is_empty() && tests.iter().all(|p|self.e.status_view().files().any(|f| f.path==p.as_str())) {inventory=Some(now);}
            if (disk.is_some() && (tests.is_empty() || inventory.is_some())) || now>4500 {break;}
            std::thread::sleep(Duration::from_millis(4));
        }
        println!("EDIT {what} disk={} listed={} hidden={hidden}",disk.map_or(-1,|x|x as i64),inventory.map_or(if tests.is_empty(){-2}else{-1},|x|x as i64));
    }
    fn quiet(&mut self,label:&str) {
        let start=Instant::now();let mut count=0;let mut hidden=false;
        loop {
            hidden|=self.step();let s=self.e.status();
            if s.ready && !s.running && s.files.iter().any(|f|f.file.path=="a.test.mjs" && f.current) {count+=1;} else {count=0;}
            if count>=10 || start.elapsed().as_secs()>=25 {
                println!("SETTLE {label} hidden={hidden} ms={} reader={} files={}",start.elapsed().as_millis(),count>=10,s.files.len());break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    }
}
#[test]
fn ordinary() {
    let t=Scratch::new("ordinary");let repo=t.0.join("repo");
    let dirs=["src","tests","generated","unpack","checkout","install","editor","empty","isrc","itests","staged","stests"];
    let body=format!("for(const p of {dirs:?}) fs.readdirSync(p);");
    project(&t,"*.tmp\nskip-*.test.mjs\n",&[],&[],&body);
    t.write("vitest.config.mjs","export default {test:{cache:false,include:['*.test.mjs','*/*.test.mjs']}};");
    for d in dirs {fs::create_dir(repo.join(d)).unwrap();t.write(&format!("{d}/old"),"1");}
    t.write("install/package.json",r#"{"name":"fixture","version":"1.0.0","dependencies":{"local":"file:../editor"}}"#);
    t.write("editor/package.json",r#"{"name":"local","version":"1.0.0"}"#);
    git(&t,&["add","-A"]);git_look::commit(&t,"before");
    let checkout:Vec<_>=(0..60).map(|i|format!("checkout/f{i}")).collect();
    for p in &checkout {t.write(p,"new");}
    spec(&t,"checkout/new.test.mjs","");git(&t,&["add","-A"]);git_look::commit(&t,"after");
    git(&t,&["branch","after"]);git(&t,&["checkout","--detach","HEAD^"]);
    let mut b=Writer{e:WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap(),t,clock:Instant::now()};
    b.quiet("start");
    for d in dirs {println!("INITIAL {d} {}",b.e.hash1394(&format!("{d}/"))==Some(&names(&b.t,d) as &str));}
    git(&b.t,&["checkout","after"]);b.sample("checkout","checkout",checkout,vec!["checkout/new.test.mjs".into()]);
    let files:Vec<_>=(0..200).map(|i|format!("generated/g{i}.js")).collect();
    for p in &files {b.t.write(p,"export const x=1;");}
    b.sample("generate","generated",files.clone(),vec![]);
    for args in [["-cf","../../pack.tar","."],["-xf","../../pack.tar",""]] {
        let mut cmd=Command::new("tar");cmd.current_dir(repo.join(if args[2]=="."{"generated"}else{"unpack"})).args(&args[..2]);if args[2]!=""{cmd.arg(".");}
        assert!(cmd.status().unwrap().success());
    }
    b.sample("unpack","unpack",files.iter().map(|s|s.replace("generated","unpack")).collect(),vec![]);
    assert!(Command::new("pnpm").current_dir(repo.join("install")).args(["install","--ignore-workspace","--offline","--ignore-scripts","--no-frozen-lockfile"]).status().unwrap().success());
    b.sample("install","install",vec!["install/pnpm-lock.yaml".into()],vec![]);
    b.quiet("tools");
    for i in 0..6 {
        b.t.write("editor/save.tmp",&format!("value{i}"));fs::rename(repo.join("editor/save.tmp"),repo.join("editor/old")).unwrap();
        b.sample(&format!("save{i}"),"editor",vec!["editor/old".into()],vec![]);
    }
    for (d,ignored,add,test) in [("staged",false,true,false),("stests",false,true,true),("src",false,false,false),("tests",false,false,true),("isrc",true,false,false),("itests",true,false,true)] {
        for i in 0..6 {
            let suffix=if test{"test.mjs"}else if ignored{"tmp"}else{"mjs"};let pre=if ignored{"skip-"}else{"f"};
            let p=format!("{d}/{pre}{i}.{suffix}");
            if test {spec(&b.t,&p,"");} else {b.t.write(&p,"export default 1");}
            if add {git(&b.t,&["add",&p]);}
            b.sample(&format!("{d}{i}"),d,if ignored{vec![]}else{vec![p.clone()]},if test{vec![p]}else{vec![]});
        }
        b.quiet(d);
    }
    for i in 0..4 {
        fs::create_dir(repo.join(format!("empty/d{i}"))).unwrap();
        b.sample(&format!("empty{i}"),"empty",vec![],vec![]);
    }
    b.quiet("end");b.e.shutdown().unwrap();
}

//! Independent, disposable row-1130 probes. Raw rows go to the CI log.
use super::*;
use squeal_engine::outcomes::Outcome;
use std::process::Command;
struct Scratch(PathBuf);
impl Scratch {fn write(&self,file:&str,body:&str){fs::write(self.0.join("repo").join(file),body).unwrap();}}
#[path="../../../../squeal-engine/tests/assembly/python.rs"]
#[allow(dead_code)]
mod python;

impl Hosted {
    fn wide(repo: Store, label: &str, limit: usize) -> Self {
        let dir=hp::Runtime::new(label);let config=dir.0.join("config");fs::create_dir(&config).unwrap();
        let gate=Gate::default();
        let runtime=Arc::new(Runtime::start(Options{limit:limit.try_into().unwrap(),registrations:16.try_into().unwrap(),origin:Instant::now(),platform:Platform{cpu:CpuSource::Absent,..Platform::current()},pause:squeal_daemon::host_pool::runtime::PAUSE}).unwrap());
        let owners=Owners::hosted(repo.scratch.clone(),repo.writer.clone(),Host{runtime:runtime.clone(),resolve:resolver(gate.clone(),8),private:None},repo.temp(),Duration::from_secs(30)).unwrap();
        Self{repo,dir,config,gate,runtime,owners}
    }
}

fn code(version: usize, fail: bool, delay: u64) -> String {
    format!(r#"import test from 'node:test';
import {{appendFileSync}} from 'node:fs';
import {{setTimeout}} from 'node:timers/promises';
test('v{version}',async()=>{{
appendFileSync('../starts',JSON.stringify({{root:import.meta.dirname.split('/').pop(),file:import.meta.url,version:{version},pid:process.pid}})+'\n');
await setTimeout({delay});
if ({fail}) throw Error('version-{version}');
}});"#)
}

fn fixture(files: usize, roots: usize, version: usize, fail: bool, delay: u64) -> (Hosted, Vec<PathBuf>, PathBuf) {
    let repo = Store::live();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let config = format!(r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},"nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],"coverage":{{"enabled":false}}}}"#);
    fs::write(repo.root.join("squeal.config.json"), config).unwrap();
    fs::write(repo.root.join(".gitignore"),"node_modules/\n").unwrap();
    for i in 0..files { fs::write(repo.root.join(format!("{i}.test.mjs")),code(version,fail,delay)).unwrap(); }
    crate::common::git(&repo.root,&["add","."]);
    crate::common::git(&repo.root,&["commit","-qm","files"]);
    let mut paths=vec![repo.root.clone()];
    for i in 1..roots {
        let name=format!("../peer-{i}");
        crate::common::git(&repo.root,&["worktree","add","-q","--detach",&name]);
        paths.push(repo.root.parent().unwrap().join(format!("peer-{i}")));
    }
    for p in &paths {fs::create_dir(p.join("node_modules")).unwrap();}
    let starts=repo.root.parent().unwrap().join("starts");
    (Hosted::wide(repo,"rev1130",6),paths,starts)
}

fn result(h: &Handle, count: usize) -> Option<Vec<bool>> {
    let s=h.status(true,end()).ok()?.detail?;
    if s.files.len()!=count || s.files.iter().any(|f|!f.current) {return None;}
    Some(s.files.into_iter().map(|f|f.known.unwrap().states.iter().any(|s|s.outcome==Outcome::Fail)).collect())
}
fn settle(h: &Handle, count: usize) -> Vec<bool> {
    let by=Instant::now()+Duration::from_secs(180);
    loop {
        if let Some(r)=result(h,count) {return r;}
        assert!(Instant::now()<by,"results missing after 180s: {:?}",h.status(true,end()));
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn cold(version: usize, fail: bool, delay:u64) -> bool {
    let (h,paths,_)=fixture(1,1,version,fail,delay);
    let a=h.start(&paths[0]).unwrap();
    let answer=settle(&a,1)[0];
    assert!(!retire(&a).failed);drop(a);assert_eq!(h.finish(),Health::Ended);answer
}
fn next(r:&mut u64)->u64 {*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}

#[test]
#[ignore="independent GitHub probe"]
fn review_random_series() {
    let shard=std::env::var("REVIEW_SHARD").unwrap_or("0".into()).parse::<usize>().unwrap();
    let mut rng=0x1130abcd93u64+(shard as u64)*7123;
    let mut faults=0;
    for series in shard*125..(shard+1)*125 {
        let n=2+(next(&mut rng)%9)as usize;
        let mode=(next(&mut rng)%7)as usize;
        let delay=30+next(&mut rng)%100;
        let pause=next(&mut rng)%80;
        let fail=mode==4;
        let before=Instant::now();
        let attempt=std::panic::catch_unwind(|| {
            let (h,paths,starts)=fixture(1,n,0,fail,delay);
            let mut versions=vec![0;n];
            if mode==1 {for (i,p) in paths.iter().enumerate().skip(1) {if i%2==1 {fs::write(p.join("0.test.mjs"),code(1,false,delay)).unwrap();versions[i]=1;}}}
            let mut handles=paths.iter().map(|p|Some(h.start(p).unwrap())).collect::<Vec<_>>();
            std::thread::sleep(Duration::from_millis(pause));
            if mode==2 || mode==3 {
                let i=(pause as usize)%n;
                fs::write(paths[i].join("0.test.mjs"),code(1,false,delay)).unwrap();versions[i]=1;
                if mode==3 {
                    crate::common::git(&paths[i],&["add","0.test.mjs"]);
                    crate::common::git(&paths[i],&["commit","-qm","switch"]);
                    crate::common::git(&paths[i],&["checkout","-q","--detach","HEAD~1"]);versions[i]=0;
                }
            }
            if mode==5 || mode==6 {
                let i=(pause as usize)%n;
                let old=handles[i].take().unwrap();
                assert!(!retire(&old).failed);drop(old);
                if mode==6 && i>0 {crate::common::git(&paths[0],&["worktree","remove","--force",paths[i].to_str().unwrap()]);}
                else {handles[i]=Some(h.start(&paths[i]).unwrap());}
            }
            let oracle0=cold(0,fail,delay);
            let oracle1=if versions.contains(&1){cold(1,false,delay)}else{false};
            let mut completed=0;
            for (i,a) in handles.iter().enumerate() {if let Some(a)=a {assert_eq!(settle(a,1)[0],if versions[i]==0 {oracle0}else{oracle1},"series={series} root={i}");completed+=1;}}
            let lines=fs::read_to_string(starts).unwrap_or_default().lines().count();
            let floor=if fail {completed}else{if versions.contains(&1){2}else{1}};
            println!("RAW_RANDOM series={series} roots={n} mode={mode} delay_ms={delay} event_ms={pause} completed={completed} starts={lines} lower_bound={floor} elapsed_ms={}",before.elapsed().as_millis());
            for a in handles.into_iter().flatten(){assert!(!retire(&a).failed);}
            assert_eq!(h.finish(),Health::Ended);
        });
        if attempt.is_err(){faults+=1;println!("RAW_RANDOM_FAULT series={series} roots={n} mode={mode}");}
    }
    println!("RAW_RANDOM_TOTAL shard={shard} series=125 faults={faults}");assert_eq!(faults,0);
}

#[test]
#[ignore="independent GitHub probe"]
fn review_scale() {
    let count=std::env::var("REVIEW_FILES").unwrap_or("60".into()).parse::<usize>().unwrap();
    let (h,paths,starts)=fixture(count,10,0,false,5);
    let began=Instant::now();
    let handles=paths.iter().map(|p|h.start(p).unwrap()).collect::<Vec<_>>();
    for (i,a) in handles.iter().enumerate(){settle(a,count);println!("RAW_SCALE files={count} root={i} current={count} elapsed_ms={}",began.elapsed().as_millis());}
    let lines=fs::read_to_string(starts).unwrap().lines().count();
    println!("RAW_SCALE_TOTAL files={count} roots=10 starts={lines} lower_bound={count} elapsed_ms={}",began.elapsed().as_millis());
    // Process CPU includes every native owner, journal and writer thread.
    fn cpu()->u64 {let text=fs::read_to_string("/proc/self/stat").unwrap();let fields=text.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();fields[11].parse::<u64>().unwrap()+fields[12].parse::<u64>().unwrap()}
    let before=cpu();let at=Instant::now();std::thread::sleep(Duration::from_secs(10));
    println!("RAW_IDLE files={count} roots=10 wall_ms={} cpu_ticks={}",at.elapsed().as_millis(),cpu()-before);
    for a in handles{assert!(!retire(&a).failed);}assert_eq!(h.finish(),Health::Ended);
}

#[test]
#[ignore="independent GitHub probe"]
fn review_pytest_owed_same_key() {
    let (h,paths,_)=fixture(1,1,0,false,0);
    fs::remove_file(paths[0].join("0.test.mjs")).unwrap();
    python::python(&Scratch(paths[0].parent().unwrap().into()));
    fs::write(paths[0].join("test_sample.py"),"def test_sample():\n    assert True\n").unwrap();
    crate::common::git(&paths[0],&["add","."]);
    crate::common::git(&paths[0],&["commit","-qm","python"]);
    let first=h.start(&paths[0]).unwrap();
    assert_eq!(settle(&first,1),[false]);
    let old=first.status(true,end()).unwrap().detail.unwrap().files.remove(0).known.unwrap().run.run_id;
    assert!(!retire(&first).failed);drop(first);
    let changed=h.repo.fault_db().execute("UPDATE test_file_keys SET pending='queued' WHERE worktree_id=? AND key IS NOT NULL",[id(&paths[0])]).unwrap();assert_eq!(changed,1);
    let second=h.start(&paths[0]).unwrap();
    let began=Instant::now();let mut ran=false;let mut current=false;
    while began.elapsed()<Duration::from_secs(30) {
        if let Ok(s)=second.status(true,end()) {if let Some(d)=s.detail {if let Some(f)=d.files.first(){current=f.current;ran=f.known.as_ref().is_some_and(|k|k.run.run_id!=old);if current&&ran{break;}}}}
        std::thread::sleep(Duration::from_millis(20));
    }
    println!("RAW_OWED current={current} new_run={ran} elapsed_ms={}",began.elapsed().as_millis());
    assert!(!retire(&second).failed);drop(second);assert_eq!(h.finish(),Health::Ended);
    assert!(current&&ran,"owed file never ran after restarting with an own result at the same key");
}

#[test]
#[ignore="independent GitHub probe"]
fn review_recovery_twenty_each() {
    for mode in ["stop","edit","removed","runner-killed","timeout","refused"] {
        if std::env::var("REVIEW_RECOVERY_MODE").is_ok_and(|s|s!=mode){continue;}
        for repeat in 0..20 {
            let (h,paths,starts)=fixture(1,2,0,false,0);
            let config=fs::read_to_string(paths[0].join("squeal.config.json")).unwrap().replacen('{',r#"{"runner":{"timeoutMs":1500},"#,1);
            for p in &paths {fs::write(p.join("squeal.config.json"),&config).unwrap();}
            let body=r#"import test from 'node:test';
import {appendFileSync,existsSync} from 'node:fs';
import {setTimeout} from 'node:timers/promises';
test('one',async()=>{
 const here=import.meta.dirname.split('/').pop();appendFileSync('../starts',here+'\n');
 if(here==='peer-1') {while(!existsSync('../release')) await setTimeout(10);if(existsSync('../kill'))process.kill(process.pid,'SIGKILL');}
});"#;
            for p in &paths {fs::write(p.join("0.test.mjs"),body).unwrap();crate::common::git(p,&["add","."]);crate::common::git(p,&["commit","-qm","block"]);}
            let owner=h.start(&paths[1]).unwrap();
            crate::engine::wait(||starts.exists());
            let other=h.start(&paths[0]).unwrap();
            // Wait until the second inventory is visible, without promoting it.
            crate::engine::wait(||other.status(true,end()).ok().and_then(|s|s.detail).is_some_and(|s|s.files.len()==1));
            std::thread::sleep(Duration::from_millis(100));
            let before=Instant::now();let mut owner=Some(owner);
            match mode {
                "stop"=>{let a=owner.take().unwrap();assert!(!retire(&a).failed);},
                "removed"=>{fs::remove_dir_all(&paths[1]).unwrap();let a=owner.take().unwrap();let _=retire(&a);},
                "edit"=>{fs::write(paths[1].join("0.test.mjs"),code(1,false,0)).unwrap();},
                "refused"=>{fs::write(paths[1].join("0.test.mjs"),format!("{body}\n// changed during the run\n")).unwrap();fs::write(paths[0].parent().unwrap().join("release"),"").unwrap();},
                "runner-killed"=>{fs::write(paths[0].parent().unwrap().join("kill"),"").unwrap();fs::write(paths[0].parent().unwrap().join("release"),"").unwrap();},
                _=>(),
            }
            assert_eq!(settle(&other,1),[false]);
            println!("RAW_RECOVERY mode={mode} repeat={repeat} run_ms={} starts={}",before.elapsed().as_millis(),fs::read_to_string(&starts).unwrap().lines().count());
            if let Some(a)=owner {let _=retire(&a);}assert!(!retire(&other).failed);drop(other);assert_eq!(h.finish(),Health::Ended);
        }
    }
}

#[test]
#[ignore="independent GitHub probe"]
fn review_edit_latency() {
    for count in [60,1000] {for pair in 0..3 {
        let side=std::env::var("REVIEW_SIDE").unwrap_or("head".into());
        let (h,paths,starts)=fixture(count,10,0,false,if count==60{100}else{5});
        let handles=paths.iter().map(|p|h.start(p).unwrap()).collect::<Vec<_>>();
        let target=&handles[9];let mut before=String::new();
        crate::engine::wait(||{before=target.status(true,end()).ok().and_then(|s|s.detail).and_then(|s|s.files.into_iter().find(|f|f.file.path=="0.test.mjs")).map(|f|f.key).unwrap_or_default();!before.is_empty()});
        let at=Instant::now();let started=fs::read_to_string(&starts).unwrap_or_default().lines().count();
        fs::write(paths[9].join("0.test.mjs"),code(1,false,0)).unwrap();
        crate::engine::wait(||target.status(true,end()).ok().and_then(|s|s.detail).is_some_and(|s|s.files.iter().any(|f|f.file.path=="0.test.mjs"&&f.current&&f.key!=before)));
        println!("RAW_LATENCY side={side} files={count} roots=10 pair={pair} before_starts={started} edit_ms={}",at.elapsed().as_millis());
        for a in handles{assert!(!retire(&a).failed);}assert_eq!(h.finish(),Health::Ended);
    }}
}

fn facts(h:&Handle)->(String,Vec<(String,String)>) {
    let f=h.status(true,end()).unwrap().detail.unwrap().files.remove(0);assert!(f.current);
    let mut states=f.known.unwrap().states.into_iter().map(|s|(format!("{:?}",s.check),format!("{:?}",s.outcome))).collect::<Vec<_>>();states.sort();(f.key,states)
}
fn cold_facts(version:usize,fail:bool,delay:u64)->(String,Vec<(String,String)>) {
    let (h,paths,_)=fixture(1,1,version,fail,delay);let a=h.start(&paths[0]).unwrap();settle(&a,1);let f=facts(&a);assert!(!retire(&a).failed);drop(a);assert_eq!(h.finish(),Health::Ended);f
}

#[test]
#[ignore="independent GitHub probe"]
fn review_running_random_series() {
    let shard=std::env::var("REVIEW_SHARD").unwrap_or("0".into()).parse::<usize>().unwrap();
    let mut rng=0x1130feed83u64+shard as u64*18343;let mut faults=0;
    for series in shard*125..(shard+1)*125 {
        let n=2+(next(&mut rng)%9)as usize;let mode=(next(&mut rng)%8)as usize;let delay=350+next(&mut rng)%300;let pause=next(&mut rng)%400;
        let at=Instant::now();let attempt=std::panic::catch_unwind(|| {
            let fail=mode==4;let (h,paths,starts)=fixture(1,n,0,fail,delay);let mut versions=vec![0;n];
            if mode==1 {for (i,p) in paths.iter().enumerate().skip(1){if i%2==1{fs::write(p.join("0.test.mjs"),code(1,false,delay)).unwrap();versions[i]=1;}}}
            let first=h.start(&paths[0]).unwrap();crate::engine::wait(||starts.exists());
            let first_row=fs::read_to_string(&starts).unwrap().lines().next().unwrap().to_owned();let first_row=squeal_json::parse(&first_row).unwrap();let pid=first_row["pid"].as_i64().unwrap();
            let mut handles=vec![Some(first)];for p in paths.iter().skip(1){handles.push(Some(h.start(p).unwrap()));}
            std::thread::sleep(Duration::from_millis(pause));
            match mode {
                2=>{fs::write(paths[0].join("0.test.mjs"),code(1,false,delay)).unwrap();versions[0]=1;},
                3=>{crate::common::git(&paths[0],&["branch","old"]);fs::write(paths[0].join("0.test.mjs"),code(1,false,delay)).unwrap();crate::common::git(&paths[0],&["commit","-qam","switch"]);crate::common::git(&paths[0],&["checkout","-q","--detach","old"]);},
                5=>{let killed=Command::new("kill").args(["-KILL",&pid.to_string()]).status().unwrap();assert!(killed.success());let a=handles[0].take().unwrap();let _=retire(&a);handles[0]=Some(h.start(&paths[0]).unwrap());},
                6=>{let a=handles[n-1].take().unwrap();let _=retire(&a);crate::common::git(&paths[0],&["worktree","remove","--force",paths[n-1].to_str().unwrap()]);},
                7=>{fs::write(paths[0].join("0.test.mjs"),code(1,false,delay)).unwrap();std::thread::sleep(Duration::from_millis(30));fs::write(paths[0].join("0.test.mjs"),code(0,false,delay)).unwrap();},
                _=>(),
            }
            let oracle0=cold_facts(0,fail,delay);let oracle1=versions.contains(&1).then(||cold_facts(1,false,delay));let mut completed=0;
            for (i,a) in handles.iter().enumerate(){if let Some(a)=a{settle(a,1);assert_eq!(facts(a),if versions[i]==0{oracle0.clone()}else{oracle1.clone().unwrap()},"series={series} root={i}");completed+=1;}}
            let count=fs::read_to_string(starts).unwrap().lines().count();let floor=if fail{completed}else if versions.contains(&1){2}else{1};
            println!("RAW_RUNNING series={series} roots={n} mode={mode} delay_ms={delay} event_ms={pause} completed={completed} starts={count} lower_bound={floor} elapsed_ms={}",at.elapsed().as_millis());
            for a in handles.into_iter().flatten(){let _=retire(&a);}assert_eq!(h.finish(),Health::Ended);
        });
        if attempt.is_err(){faults+=1;println!("RAW_RUNNING_FAULT series={series} roots={n} mode={mode}");}
    }
    println!("RAW_RUNNING_TOTAL shard={shard} series=125 faults={faults}");assert_eq!(faults,0);
}

#[test]
#[ignore="independent GitHub probe"]
fn review_idle_thousand() {
    let (h,paths,starts)=fixture(1000,10,0,false,5);
    for p in &paths {let cfg=fs::read_to_string(p.join("squeal.config.json")).unwrap().replace("lookup-then-run-missing","lookup-only");fs::write(p.join("squeal.config.json"),cfg).unwrap();}
    let handles=paths.iter().map(|p|h.start(p).unwrap()).collect::<Vec<_>>();let by=Instant::now()+Duration::from_secs(90);
    while !handles.iter().all(|a|a.last().is_ok_and(|s|s.quiet)){assert!(Instant::now()<by,"did not become idle");std::thread::sleep(Duration::from_millis(100));}
    fn ticks()->u64 {let s=fs::read_to_string("/proc/self/stat").unwrap();let f=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();f[11].parse::<u64>().unwrap()+f[12].parse::<u64>().unwrap()}
    let cpu=ticks();let at=Instant::now();std::thread::sleep(Duration::from_secs(10));println!("RAW_IDLE files=1000 roots=10 policy=lookup-only wall_ms={} cpu_ticks={} starts={}",at.elapsed().as_millis(),ticks()-cpu,fs::read_to_string(starts).unwrap_or_default().lines().count());
    for a in handles{assert!(!retire(&a).failed);}assert_eq!(h.finish(),Health::Ended);
}

#[test]
#[ignore="independent GitHub round 2 probe"]
fn review_round2_owed() {
    let runner=std::env::var("REVIEW_RUNNER").unwrap();
    let mut missing=0;let mut not_started=0;let mut failed=0;
    let repeats=std::env::var("REVIEW_REPEATS").ok().and_then(|s|s.parse::<usize>().ok()).unwrap_or(20);
    for repeat in 0..repeats {
        let (h,paths,starts)=fixture(1,1,0,false,0);
        if runner=="pytest" {
            fs::remove_file(paths[0].join("0.test.mjs")).unwrap();
            python::python(&Scratch(paths[0].parent().unwrap().into()));
            fs::write(paths[0].join("test_sample.py"),"def test_sample():\n    assert True\n").unwrap();
        } else if runner=="vitest" {
            fs::write(paths[0].join("package.json"),r#"{"type":"module"}"#).unwrap();
            fs::write(paths[0].join("squeal.config.json"),r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"lint":{"enabled":false}}"#).unwrap();
            fs::write(paths[0].join("vitest.config.mjs"),"export default {test:{cache:false,include:['*.test.mjs']}};").unwrap();
            fs::write(paths[0].join("0.test.mjs"),"import {test} from 'vitest';test('works',()=>{})").unwrap();
            let vitest=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
            std::os::unix::fs::symlink(vitest.canonicalize().unwrap(),paths[0].join("node_modules/vitest")).unwrap();
        }
        crate::common::git(&paths[0],&["add","."]);crate::common::git(&paths[0],&["commit","--allow-empty","-qm","owed fixture"]);
        let first=h.start(&paths[0]).unwrap();assert_eq!(settle(&first,1),[false]);
        let old=first.status(true,end()).unwrap().detail.unwrap().files.remove(0).known.unwrap().run.run_id;
        assert!(!retire(&first).failed);drop(first);
        let changed=h.repo.fault_db().execute("UPDATE test_file_keys SET pending='queued' WHERE worktree_id=? AND key IS NOT NULL",[id(&paths[0])]).unwrap();assert_eq!(changed,1);
        let second=h.start(&paths[0]).unwrap();let at=Instant::now();let mut ran=false;let mut current=false;let mut cleared=false;let mut pass=false;
        while at.elapsed()<Duration::from_secs(30) {
            if let Ok(s)=second.status(true,end()) {if let Some(d)=s.detail {if let Some(f)=d.files.first(){current=f.current;ran=f.known.as_ref().is_some_and(|k|k.run.run_id!=old);pass=f.known.as_ref().is_some_and(|k|k.states.iter().all(|s|s.outcome==Outcome::Pass));}}}
            cleared=h.repo.read(|tx|tx.query_row("SELECT pending IS NULL FROM test_file_keys WHERE worktree_id=? AND key IS NOT NULL",[id(&paths[0])],|r|r.get::<_,bool>(0)));
            if current&&pass&&cleared&&(runner!="pytest"||ran){break;}
            std::thread::sleep(Duration::from_millis(20));
        }
        if !ran {not_started+=1;}if !current||!cleared{missing+=1;}if !pass{failed+=1;}
        println!("RAW_OWED2 runner={runner} repeat={repeat} current={current} new_run={ran} cleared={cleared} pass={pass} elapsed_ms={} node_starts={}",at.elapsed().as_millis(),fs::read_to_string(&starts).unwrap_or_default().lines().count());
        assert!(!retire(&second).failed);drop(second);assert_eq!(h.finish(),Health::Ended);
    }
    println!("RAW_OWED2_TOTAL runner={runner} repeats={repeats} never_starts={not_started} missing={missing} failed={failed}");
    if repeats==1 {assert_eq!(missing+failed,0);if runner=="pytest" {assert_eq!(not_started,0);}}
}

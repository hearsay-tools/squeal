//! Independent cost probe, installed only in a GitHub probe checkout.
use crate::engine::journal::*;
use squeal_daemon::journal::{Journal, Progress};
use squeal_engine::outcomes::Outcome;
use std::{fs, path::Path, thread, time::{Duration, Instant}};

fn sample() -> (u64, f64, f64) {
    let io=fs::read_to_string("/proc/self/io").unwrap();
    let wchar=io.lines().find(|l|l.starts_with("wchar:")).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
    let stat=fs::read_to_string("/proc/self/stat").unwrap();
    let fields:Vec<_>=stat.rsplit_once(") ").unwrap().1.split_whitespace().collect();
    let ticks=|a:usize,b:usize|fields[a].parse::<f64>().unwrap()+fields[b].parse::<f64>().unwrap();
    // Linux runners use USER_HZ=100. /proc stat children count reaped children.
    fn descendants(pid:u32, seen:&mut std::collections::HashSet<u32>)->f64 {
        if !seen.insert(pid){return 0.;}
        let mut cpu=0.;
        if let Ok(stat)=fs::read_to_string(format!("/proc/{pid}/stat")){
            if let Some((_,tail))=stat.rsplit_once(") "){
                let f:Vec<_>=tail.split_whitespace().collect();
                cpu=[11,12,13,14].iter().filter_map(|&i|f.get(i).and_then(|v|v.parse::<f64>().ok())).sum::<f64>()/100.;
            }
        }
        if let Ok(tasks)=fs::read_dir(format!("/proc/{pid}/task")){
            for task in tasks.flatten(){
                if let Ok(ids)=fs::read_to_string(task.path().join("children")){
                    for id in ids.split_whitespace().filter_map(|id|id.parse::<u32>().ok()){
                        cpu+=descendants(id,seen);
                    }
                }
            }
        }
        cpu
    }
    let mut seen=std::collections::HashSet::from([std::process::id()]);
    let mut children=ticks(13,14)/100.;
    for task in fs::read_dir("/proc/self/task").unwrap().flatten(){
        if let Ok(ids)=fs::read_to_string(task.path().join("children")){
            for id in ids.split_whitespace().filter_map(|id|id.parse::<u32>().ok()){
                children+=descendants(id,&mut seen);
            }
        }
    }
    (wchar,ticks(11,12)/100.,children)
}
fn runs(repo:&Repo)->i64 {repo.read(|tx|tx.query_row("SELECT count(*) FROM runs",[],|r|r.get(0)))}
fn now()->u64 {
    static START:std::sync::OnceLock<Instant>=std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis()as u64
}
fn settled(j:&mut Journal) {
    let start=Instant::now();
    loop {
        assert!(start.elapsed()<Duration::from_secs(240),"{:?}",j.engine().control());
        if j.engine().pending().is_none(){j.sync_shared().unwrap();}
        j.engine_mut().step(now(),1000).unwrap();
        j.poll(1000).unwrap();
        let s=j.engine().status();
        if j.engine().control().ready&&!s.running&&s.files.len()==1000&&s.files.iter().all(|f| f.current){
            assert!(s.files.iter().all(|f| f.known.as_ref().unwrap().states.iter().all(|s|s.outcome==Outcome::Pass)));
            return;
        }
        thread::sleep(Duration::from_millis(2));
    }
}
fn project(root:&Path){
    fs::write(root.join("package.json"),r#"{"type":"module"}"#).unwrap();
    fs::write(root.join("squeal.config.json"),r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#).unwrap();
    fs::write(root.join("vitest.config.mjs"),"export default {test:{include:['*.test.mjs'],cache:false,maxWorkers:2}};").unwrap();
    fs::write(root.join(".gitignore"),"node_modules/\n.hidden/\n").unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    std::os::unix::fs::symlink(concat!(env!("CARGO_MANIFEST_DIR"),"/../../../node_modules/vitest"),root.join("node_modules/vitest")).unwrap();
    fs::write(root.join("a.part.mjs"),"export default 1;").unwrap();
    fs::write(root.join("via.mjs"),"export const found=import.meta.glob('./*.part.mjs',{eager:true,import:'default'});").unwrap();
    fs::write(root.join("other.mts"),"export default 1;").unwrap();
    for i in 0..1000{
        let extra=if i==0{"import fs from 'node:fs';const v=fs.readFileSync('.hidden/input-'+fs.readFileSync('.hidden/which','utf8'),'utf8');if(v!=='1')throw Error('wrong');"}else{""};
        fs::write(root.join(format!("{i}.test.mjs")),format!("import {{test,expect}} from 'vitest';import {{found}} from './via.mjs';{extra}test('ok',()=>expect(Object.values(found)).toEqual([1]));")).unwrap();
    }
}
fn hidden(root:&Path){
    fs::create_dir(root.join(".hidden")).unwrap();
    fs::write(root.join(".hidden/which"),"0").unwrap();
    for i in 0..8{fs::write(root.join(format!(".hidden/input-{i}")),"1").unwrap();}
}
#[test]
#[ignore="GitHub-only independent measurement"]
fn independent_three_tree_cost(){
    let repo=Repo::init(project);
    hidden(&repo.root);
    let peer=repo.linked();
    fs::remove_dir(peer.join("node_modules")).unwrap();
    std::os::unix::fs::symlink(repo.root.join("node_modules"),peer.join("node_modules")).unwrap();
    hidden(&peer);
    let third=repo.root.parent().unwrap().join("third");
    crate::common::git(&repo.root,&["worktree","add","-q","--detach",third.to_str().unwrap()]);
    std::os::unix::fs::symlink(repo.root.join("node_modules"),third.join("node_modules")).unwrap();
    hidden(&third);
    let mut trees=[repo.start("cost-own-host"),repo.at(&peer,"cost-peer-host"),repo.at(&third,"cost-third-host")];
    for j in &mut trees{settled(j);}
    for j in &mut trees{settled(j);}
    for i in 0..6{
        let before=(repo.writer.stats().committed_changes,sample(),runs(&repo));
        if std::env::var("REVIEW_COST").as_deref()==Ok("1186"){
            fs::write(repo.root.join(".hidden/which"),(i+1).to_string()).unwrap();
        }else{
            fs::write(repo.root.join("other.mts"),format!("export default {};",i+2)).unwrap();
        }
        for j in &mut trees{j.engine_mut().reconcile();settled(j);}
        let after=(repo.writer.stats().committed_changes,sample(),runs(&repo));
        eprintln!("COST edit={i} rows={} wchar={} daemon_cpu={} child_cpu={} runs={}",after.0-before.0,after.1.0-before.1.0,after.1.1-before.1.1,after.1.2-before.1.2,after.2-before.2);
    }
    let before=(repo.writer.stats().committed_changes,sample(),runs(&repo));
    let idle=Instant::now();
    while idle.elapsed()<Duration::from_secs(60){
        for j in &mut trees{
            if j.engine().pending().is_none(){j.sync_shared().unwrap();}
            j.engine_mut().step(now(),1000).unwrap();
            if let Progress::Committed(_)=j.poll(1000).unwrap(){}
        }
        thread::sleep(Duration::from_millis(20));
    }
    let after=(repo.writer.stats().committed_changes,sample(),runs(&repo));
    eprintln!("COST idle=60 rows={} wchar={} daemon_cpu={} child_cpu={} runs={}",after.0-before.0,after.1.0-before.1.0,after.1.1-before.1.1,after.1.2-before.1.2,after.2-before.2);
    for j in trees{j.retire().unwrap();}
}

//! Independent three-worktree absent-input comparison.
use crate::engine::journal::*;
use squeal_daemon::journal::Journal;
use squeal_engine::outcomes::Outcome;
use std::{fs, path::Path, process::Command, thread, time::{Duration, Instant}};
fn now()->u64 {
    static START:std::sync::OnceLock<Instant>=std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis()as u64
}
fn current(j:&mut Journal){
    let at=Instant::now();
    loop {
        assert!(at.elapsed()<Duration::from_secs(90),"{:?}",j.engine().control());
        if j.engine().pending().is_none(){j.sync_shared().unwrap();}
        j.engine_mut().step(now(),1000).unwrap();
        j.poll(1000).unwrap();
        if j.engine().control().ready&&j.engine().status().files.iter().all(|f|f.current){return;}
        thread::sleep(Duration::from_millis(5));
    }
}
fn fresh(root:&Path)->bool{
    Command::new(std::env::var("SQUEAL_NODE").unwrap()).args(["--test","x.test.mjs"]).current_dir(root).output().unwrap().status.success()
}
#[test]
#[ignore="GitHub independent review"]
fn independent_absent_input_appears_in_only_one_of_three_trees(){
    let body="import test from 'node:test';import assert from 'node:assert/strict';test('value',async()=>{let value=1;try{const p=['.hidden','new.cjs'].join('/');value=(await import('./'+p)).default;}catch(e){if(e.code!=='ERR_MODULE_NOT_FOUND')throw e;}assert.equal(value,1);});";
    let repo=Repo::live(body,true);
    fs::write(repo.root.join(".gitignore"),"node_modules/\n.hidden/\n").unwrap();
    crate::common::git(&repo.root,&["add",".gitignore"]);
    crate::common::git(&repo.root,&["-c","user.name=T","-c","user.email=t@example.org","commit","-qm","ignore data"]);
    let peer=repo.linked();
    let third=repo.root.parent().unwrap().join("third");
    crate::common::git(&repo.root,&["worktree","add","-q","--detach",third.to_str().unwrap()]);
    fs::create_dir(third.join("node_modules")).unwrap();
    for root in [&repo.root,&peer,&third]{fs::create_dir(root.join(".hidden")).unwrap();}
    let mut trees=[repo.start("absent-own-host"),repo.at(&peer,"absent-peer-host"),repo.at(&third,"absent-third-host")];
    for j in &mut trees{current(j);}
    for j in &mut trees{current(j);}
    fs::write(peer.join(".hidden/new.cjs"),"module.exports=2;").unwrap();
    for j in &mut trees{j.engine_mut().reconcile();current(j);}
    for (i,(root,j)) in [&repo.root,&peer,&third].into_iter().zip(&trees).enumerate(){
        let file=&j.engine().status().files[0];
        let pass=file.known.as_ref().unwrap().states.iter().all(|s|s.outcome==Outcome::Pass);
        let direct=fresh(root);
        eprintln!("THREE_ABSENT tree={i} current={} shown_pass={pass} fresh_pass={direct}",file.current);
        assert_eq!(direct,i!=1);
        assert_eq!(pass,direct,"tree {i}");
    }
    for j in trees{j.retire().unwrap();}
}

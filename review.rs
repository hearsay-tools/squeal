use super::*;
use crate::common::git;
use std::cell::Cell;
fn start<'a>(repo: &'a Repo, root: &'a Path, name: &str) -> Tree<'a> {
 let mut t = Tree { repo, root, j: repo.at(root,name) };
 t.current(); t
}
fn row(t:&Tree<'_>)->(Option<String>,Vec<String>) {
 t.repo.read(|tx|{
  let key=tx.query_row("SELECT key FROM test_file_keys WHERE worktree_id=? AND path='x.test.mjs'",[t.id()], |r| r.get(0))?;
  let mut q=tx.prepare("SELECT s.validity||':'||s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.test_path='x.test.mjs' ORDER BY 1")?;
  Ok((key,q.query_map([t.id()], |r|r.get(0))?.collect::<rusqlite::Result<_>>()?))
 })
}
fn ask(n:usize)->String {format!(r#"import test from 'node:test';const load='imp'+'ort("./none'+{n}+'/file.mjs")';test('asks',async()=>{{await eval(load).catch(()=>0)}});"#)}
fn put(root:&Path,n:usize){let dir=root.join(format!("none{n}"));fs::create_dir_all(&dir).unwrap();fs::write(dir.join("file.mjs"),"export default 2;").unwrap()}
#[test]
fn review_races(){
 for which in ["before","after","busy","older","prior","commit","second","kill","listing","pair"] {
 let r=repo();let peer=r.linked();
 let mut idle=start(&r,&peer,"idle"); let mut a=start(&r,&r.root,"owner");
 let old=row(&idle);
 let third = peer.parent().unwrap().join("third");
 let mut b=if which=="pair" { git(&r.root,&["worktree","add","-q","--detach","../third"]);fs::create_dir(third.join("node_modules")).unwrap();Some(start(&r,&third,"other")) } else {None};
 if which=="listing" {idle.j.engine_mut().reconcile();drive(&mut idle.j,|j|matches!(j.engine().pending(),Some((_,Write::Inventory(_)))));}
 a.edit("x.test.mjs",&ask(10));a.current();
 assert!(row(&idle).0.is_none(),"not withdrawn {which}");
 if which=="before" {put(&peer,10);}
 if which=="prior" {fs::write(peer.join("m0.cjs"),"throw Error('new')").unwrap();}
 if which!="listing" {drive(&mut idle.j,|j|j.engine().pending().is_some());}
 let is_revision=matches!(idle.j.engine().pending(),Some((_,Write::Revision(_))));
 let is_kept=REVIEW_IS_KEPT;
 if matches!(which,"busy"|"older"|"commit"|"second"|"kill") {r.rollback(&mut idle.j);}
 match which {
 "busy"|"kill"=>put(&peer,10),
 "second"=>{a.edit("x.test.mjs",&ask(11));a.current();put(&peer,11);},
 "pair"=>{let b=b.as_mut().unwrap();b.current();b.edit("x.test.mjs",&ask(12));b.current();put(&peer,12);},
 "older"|"commit"=>{fs::write(peer.join("m0.cjs"),"throw Error('new')").unwrap();if which=="commit" {git(&peer,&["commit","-qam","edit"]);}},
 _=>()}
 if which=="kill" {let id=idle.id();drop(idle.j);squeal_daemon::journal::fence(&r.writer,&id).unwrap();idle.j=r.at(&peer,"recovered");} else {commit(&mut idle.j);}
 let cut=row(&idle);let ready=idle.j.engine().control().ready;
 if which=="after" {put(&peer,10);}
 eprintln!("ROW {which} rev={is_revision} kept={is_kept} ready={ready} at_ack={cut:?} old={old:?}");
 if ready {let ok=idle.j.engine_mut().confirm_inputs(1001).unwrap();eprintln!("COMPARE {which} {ok}");}
 idle.current();let end=row(&idle);idle.proven();idle.j.retire().unwrap();idle.j=r.at(&peer,"again");idle.current();let fresh=row(&idle);
 eprintln!("END {which} {end:?} restart={fresh:?}"); assert_eq!(end,fresh,"{which}");assert_ne!(old.0,end.0,"{which}");
 idle.j.retire().unwrap();a.j.retire().unwrap();if let Some(b)=b{b.j.retire().unwrap();}
 }
}
#[test]
fn review_gain(){
 let r=Repo::init(|root|{
 let node=std::env::var("SQUEAL_PEER_NODE").unwrap();
 fs::write(root.join("squeal.config.json"),format!(r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},"nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],"coverage":{{"enabled":false}}}}"#)).unwrap();
 fs::create_dir(root.join("node_modules")).unwrap();fs::write(root.join(".gitignore"),"node_modules/\n").unwrap();
 for n in 0..200 {fs::write(root.join(format!("t{n}.test.mjs")),PASS).unwrap();}
 });let peer=r.linked();let mut idle=r.at(&peer,"idle");let mut a=r.start("owner");
 let lists=Cell::new(0);let revs=Cell::new(0);let kept=Cell::new(0);
 let all=|j:&Journal|j.engine().control().ready && j.engine().status().files.len()==200 && j.engine().status().files.iter().all(|f| f.current);
 drive(&mut idle,all);drive(&mut a,all);
 let id=idle.engine().worktree().to_owned();
 for n in 0..200 {
 fs::write(r.root.join(format!("t{n}.test.mjs")),ask(n)).unwrap();a.engine_mut().reconcile();drive(&mut a,all);
 let lost:i64=r.read(|tx|tx.query_row("SELECT count(*) FROM test_file_keys WHERE worktree_id=? AND key IS NULL",[&id],|row|row.get(0)));assert_eq!(lost,1,"{n}");
 let last=Cell::new(None);
 drive(&mut idle,|j|{
 if let Some((token,w))=j.engine().pending() && last.replace(Some(token))!=Some(token) {
 match w {Write::Inventory(_)=>lists.set(lists.get()+1),Write::Revision(_)=>revs.set(revs.get()+1), Write::Results(_)=>panic!("ran"),REVIEW_KEPT_COUNT}
 } all(j)});
 if n%25==24 {eprintln!("GAIN n={} lists={} revs={} kept={}",n+1,lists.get(),revs.get(),kept.get());}
 }
 a.retire().unwrap();idle.retire().unwrap();
}

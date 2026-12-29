//! Independent cross-worktree wrong-pass probe; identical script runs at base.
use super::fixture::*;
use squeal_daemon::{inventory,journal::Journal};
use squeal_engine::assembly::Write;
use std::{fs,path::Path};

const TEST:&str=r#"import test from 'node:test';
import path from 'node:path';
import fs from 'node:fs';
test('loads', async () => {
 const name=path.basename(process.cwd());
 await import('./'+name+'.mjs');
 fs.appendFileSync(path.join(path.dirname(process.cwd()),'ran-'+name),'1');
});"#;
fn count(root:&Path)->usize {fs::read(root.parent().unwrap().join("ran-repo")).map_or(0,|v|v.len())}
fn inventory_cut(j:&mut Journal) {
 drive(j,|j|matches!(j.engine().pending(),Some((_,Write::Inventory(_)))));
}
#[test]
#[ignore="requires explicit Node executables"]
fn review_1113_wrong_pass_200_rounds() {
 let mut rows=[0usize;4];
 let start:usize=std::env::var("REVIEW_FROM").unwrap_or("0".into()).parse().unwrap();
 let rounds:usize=std::env::var("REVIEW_COUNT").unwrap_or("200".into()).parse().unwrap();
 for round in start..start+rounds {
  let mode=round%4;
  let repo=Repo::live(TEST,true);let peer=repo.linked();
  let mut b=repo.start("B");settle(&mut b);
  assert_eq!(count(&repo.root),1,"baseline physically ran T");
  let old=b.engine().status().files[0].key.clone();
  match mode {
   0=>{b.engine_mut().reconcile();b.engine_mut().step(1,1001).unwrap();assert!(matches!(b.engine().pending(),Some((_,Write::Revision(_)))));},
   1=>{b.engine_mut().reconcile();inventory_cut(&mut b);},
   2=>{b.engine_mut().reconcile();inventory_cut(&mut b);repo.rollback(&mut b);},
   3=>{assert!(b.engine_mut().quiet().unwrap());},
   _=>unreachable!()
  }
  let before=repo.read(inventory::stamp);
  let mut a=repo.at(&peer,"A");settle(&mut a);
  assert!(repo.read(inventory::stamp)>before,"A learned a new read");
  let observed=repo.read(inventory::load).observed.unwrap();
  let observed=squeal_json::to_string(&observed);
  assert!(observed.contains("peer.mjs"),"A's run learns F");
  fs::write(repo.root.join("peer.mjs"),format!("export default {};",round+200)).unwrap();
  let n=count(&repo.root);
  if b.engine().pending().is_some(){commit(&mut b);}
  if b.engine().pending().is_none(){b.refresh_shared().unwrap();b.engine_mut().confirm_inputs(1002).unwrap();}
  if mode==3 {assert!(b.engine_mut().look_after_rest());}
  settle(&mut b);
  let ran=count(&repo.root)-n;
  assert!(ran>0,"kept old pass: round {round} mode {mode}");
  assert_ne!(b.engine().status().files[0].key,old);
  assert!(b.engine().status().files[0].current);
  rows[mode]+=1;
  eprintln!("WRONG_PASS,{round},{},{n},{ran},0",["listing","planning","capturing","resting"][mode]);
  b.retire().unwrap();a.retire().unwrap();repo.close().unwrap();
 }
 eprintln!("WRONG_PASS_TOTAL,{rounds},{},{},{},{},0",rows[0],rows[1],rows[2],rows[3]);
}

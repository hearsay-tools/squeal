//! Inputs and events are recorded independently of the product's result lookup.
use super::*;
use rusqlite::OptionalExtension;
use super::review_1118::puball;
use std::io::Write;
use squeal_json::{Value,array,object,to_string};
struct Tree {inv:Inventory,env:String,bodies:Vec<String>,live:bool}
fn key(t:&Tree,i:usize)->String {format!("input:{}:{}",t.env,t.bodies[i])}
fn inputs(t:&Tree,i:usize)->Value {array![&t.env,&t.bodies[i]]}
fn emit(log:&mut impl Write,v:Value){writeln!(log,"{}",to_string(&v)).unwrap();}
fn publish(s:&mut Store,t:&mut Tree,log:&mut impl Write) {
 for i in 0..4 {let fresh=key(t,i);if let Some(row)=t.inv.files.get_mut(&file(i)){if row.key.is_some(){row.key=Some(fresh);}}}
 t.inv.projects.get_mut("app").unwrap().hash=t.env.clone();t.inv.at+=1;t.inv.revision+=1;t.inv.tentative=false;puball(s,&t.inv);t.live=true;
 let rows:Vec<Value>=(0..4).map(|i|object!{"path"=>format!("t{i}"),"key"=>t.inv.files[&file(i)].key.as_ref(),"inputs"=>inputs(t,i)}).collect();
 emit(log,object!{"kind"=>"publish","wt"=>&t.inv.worktree,"files"=>Value::Array(rows)});
}
fn run(s:&mut Store,t:&Tree,i:usize,id:&str,fail:bool,log:&mut impl Write) {
 let Some(k)=&t.inv.files[&file(i)].key else{return;};
 let held:Option<String>=s.db.query_row("SELECT key FROM test_file_keys WHERE worktree_id=? AND project='app' AND path=?",params![t.inv.worktree,format!("t{i}")],|r|r.get(0)).optional().unwrap().flatten();
 if held.as_ref()!=Some(k){return;}
 let tx=s.db.transaction().unwrap();crate::results::review_record(&tx,&t.inv.worktree,&file(i),k,id,t.inv.at,fail).unwrap();tx.commit().unwrap();
 emit(log,object!{"kind"=>"run","id"=>id,"wt"=>&t.inv.worktree,"path"=>format!("t{i}"),"key"=>k,"inputs"=>inputs(t,i),"outcome"=>if fail{"fail"}else{"pass"}});
}
#[test]
fn review_result_oracle_1000() {
 let mut log=std::io::BufWriter::new(std::fs::File::create(std::env::var("REVIEW_ORACLE_EVENTS").unwrap()).unwrap());
 let mut dice=1u64;let mut roll=|n:usize|{dice^=dice<<13;dice^=dice>>7;dice^=dice<<17;(dice%n as u64)as usize};let ids=["a","b","c","d","e","f"];
 for seed in 0usize..1000 {
  let n=2+roll(5);let mut s=Store::new();let mut trees:Vec<_>=ids[..n].iter().map(|id|Tree{inv:listing(id,4),env:"env".into(),bodies:(0..4).map(|i|format!("initial-{i}")).collect(),live:true}).collect();let mut last=[0usize;4];
  emit(&mut log,object!{"kind"=>"begin","seed"=>seed as i64,"n"=>n as i64});
  for w in 0..n {publish(&mut s,&mut trees[w],&mut log);last.fill(w);}
  for i in 0..4 {run(&mut s,&trees[0],i,&format!("oracle-{seed}-initial-{i}"),false,&mut log);}
  // The trace, not SQL or product code, records which result runs exist and why one ends.
  for step in 0usize..60 {
   let who=roll(n);let i=roll(4);let op=if step<12{step}else{roll(12)};let mut reason="publication";
   match op {
    0=>{publish(&mut s,&mut trees[who],&mut log);last.fill(who);for f in 0..4 {run(&mut s,&trees[who],f,&format!("oracle-{seed}-{step}-{who}-{f}"),false,&mut log);}},
    1=>{trees[who].bodies[i]=format!("edited-{seed}-{step}-{i}");trees[who].inv.files.get_mut(&file(i)).unwrap().key=Some(key(&trees[who],i));publish(&mut s,&mut trees[who],&mut log);last.fill(who);},
    2=>{trees[who].bodies[i]=format!("rekey-{seed}-{step}-{i}");trees[who].inv.files.get_mut(&file(i)).unwrap().key=Some(key(&trees[who],i));publish(&mut s,&mut trees[who],&mut log);last.fill(who);},
    3=>{trees[who].bodies[i]=format!("initial-{i}");trees[who].inv.files.get_mut(&file(i)).unwrap().key=Some(key(&trees[who],i));publish(&mut s,&mut trees[who],&mut log);last.fill(who);},
    4=>{
     reason=match (seed+step)%5 {0=>"local-input-moved",1=>"later-failure-at-same-key",2=>"untrusted-run-selection",3=>"retired-result-run",_=>"broken-settings-local"};
     if reason=="later-failure-at-same-key" {for f in 0..4 {run(&mut s,&trees[who],f,&format!("oracle-{seed}-{step}-failure-{f}"),true,&mut log);}}
     if matches!(reason,"untrusted-run-selection"|"retired-result-run") {
      let all=s.db.prepare("SELECT DISTINCT run_id FROM results WHERE worktree_id=?").unwrap().query_map([&trees[who].inv.worktree],|r|r.get::<_,String>(0)).unwrap().collect::<Result<Vec<_>>>().unwrap();
      for id in all {s.db.execute(if reason=="untrusted-run-selection"{"UPDATE runs SET test_files='[]' WHERE id=?"}else{"DELETE FROM runs WHERE id=?"},[&id]).unwrap();emit(&mut log,object!{"kind"=>"invalidate-run","id"=>&id,"reason"=>reason});}
     }
     let tx=s.db.transaction().unwrap();results::invalidate(&tx,&trees[who].inv.worktree,None).unwrap();tx.commit().unwrap();trees[who].live=false;
     if reason=="local-input-moved" {for f in 0..4 {trees[who].bodies[f]=format!("withdrawn-edit-{seed}-{step}-{f}");trees[who].inv.files.get_mut(&file(f)).unwrap().key=Some(key(&trees[who],f));}}
     emit(&mut log,object!{"kind"=>"withdraw","wt"=>&trees[who].inv.worktree,"reason"=>reason});
    },
    5=>{reason="retired-worktree-only";let tx=s.db.transaction().unwrap();while !crate::service::removal::review_remove_keys(&tx,&trees[who].inv.worktree).unwrap(){}tx.commit().unwrap();trees[who].live=false;emit(&mut log,object!{"kind"=>"withdraw","wt"=>&trees[who].inv.worktree,"reason"=>reason});},
    6|7=>{forget();reason="stop-or-restart";},
    8=>{s.other.execute("INSERT OR REPLACE INTO meta VALUES('foreign',?)",[step.to_string()]).unwrap();reason="foreign-metadata-only";},
    9=>{mirror::age();let tx=s.db.transaction().unwrap();trees[who].inv.sweep_all(&tx).unwrap();tx.commit().unwrap();reason="hourly-walk-cleaner";},
    10=>{let tx=s.db.transaction().unwrap();let mut batch=results::Invalidation::new(&tx).unwrap();for t in &trees {batch.project(&t.inv.worktree,"app").unwrap();}batch.finish().unwrap();tx.commit().unwrap();for t in &mut trees {t.live=false;}reason="shared-input-invalidated-all";emit(&mut log,object!{"kind"=>"withdraw-all","reason"=>reason});},
    11=>{trees[who].env=format!("environment-{seed}-{step}");for f in 0..4 {trees[who].inv.files.get_mut(&file(f)).unwrap().key=Some(key(&trees[who],f));}publish(&mut s,&mut trees[who],&mut log);last.fill(who);},
    _=>unreachable!()
   }
   emit(&mut log,object!{"kind"=>"step","seed"=>seed as i64,"step"=>step as i64,"op"=>op as i64,"reason"=>reason});
   let tx=s.db.transaction().unwrap();let mut records=vec![];
   for w in 0..n {for f in 0..4 {
    let (held,trusted):(Option<String>,bool)=tx.query_row("SELECT k.key,coalesce(k.key IS NOT NULL AND (t.updated_by=k.worktree_id OR p.key=k.key),0) FROM test_file_keys k JOIN test_files t USING(project,path) LEFT JOIN test_file_keys p ON p.worktree_id=t.updated_by AND p.project=k.project AND p.path=k.path WHERE k.worktree_id=? AND k.project='app' AND k.path=?",params![trees[w].inv.worktree,format!("t{f}")],|r|Ok((r.get(0)?,r.get(1)?))).optional().unwrap().unwrap_or((None,false));
    let old=last[f];let base=held.is_some() && (old==w || (trees[old].live && trees[old].inv.files[&file(f)].key==held));
    let candidate=if trusted&&!base {crate::results::review_candidate(&tx,&file(f),held.as_deref().unwrap()).unwrap()}else{None};
    records.push(object!{"wt"=>&trees[w].inv.worktree,"path"=>format!("t{f}"),"key"=>held.as_ref(),"trust"=>trusted,"measured"=>trusted&&!base,"run"=>candidate.as_ref().map(|x|&x.0),"pass"=>candidate.as_ref().map(|x|x.1)});
   }}tx.commit().unwrap();emit(&mut log,object!{"kind"=>"inspect","seed"=>seed as i64,"step"=>step as i64,"records"=>Value::Array(records)});
  }
 }
}

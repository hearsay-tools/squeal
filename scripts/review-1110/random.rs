//! Branch-only differential driver. No edit, watcher or runner process is stepped.
use super::bed::*;
use crate::assembly::{host::facts::{At, Place}, *};
use squeal_scheduler::{End, Grant, Group, Lane, Moment, Origin, Policy, Report, Scheduler, Step, Tier, Work};
use std::io::Write as _;
fn next(r: &mut u64) -> u64 { *r ^= *r << 13; *r ^= *r >> 7; *r ^= *r << 17; *r }
fn mix(h: &mut u64, s: &str) { for b in s.bytes() { *h ^= b as u64; *h = h.wrapping_mul(1099511628211); } }
#[test]
fn no_edit_random_public_calls() {
 let _turn=Turn::take();
 let path=std::env::var("TRACE").unwrap();
 let mut out=std::fs::File::create(path).unwrap();
 let mut ops=[0u64;20]; let mut starts=0; let mut cancels=0; let mut saves=0;
 for grouped in [false,true] {
  let more=if grouped {r#""checks":[{"name":"suite","runner":"vitest","at":"manual"}],"#}else{""};
  let mut bed=Bed::new(At{runner:Some(squeal_policy::Kind::Vitest),place:Place::JsHere},more);
  bed.publish();
  let e=&mut bed.e;
  let (real,file)=e.inventory.files(&e.ledger).next().unwrap();
  let original=e.work(&e.inventory,real,&file);
  for seed in 0..2500u64 {
   let mut r=1+seed+u64::from(grouped)*2500; let mut hash=14695981039346656037;
   let mut works=vec![original.clone()];
   for n in 1..4 {let mut w=Work::new(FileId{project:u32::MAX,path:n},format!("k{n}"),1,Lane(n%2));w.group=original.group;works.push(w);}
   let fresh=|| {let mut s=Scheduler::new(Policy::new(1+(seed%3)as usize,4,None));if let Some(g)=original.group {s.configure_group(g,Group::slow(if seed%2==0{Moment::Manual}else{Moment::Commit},2));}s};
   e.scheduler=fresh(); e.now=1000;
   for w in &works {e.scheduler.enqueue(e.now,w.clone(),Origin::Backlog);}
   let mut flights:Vec<Tier>=vec![];
   for turn in 0..100 {
    let op=(next(&mut r)%20)as usize;let at=(next(&mut r)%4)as usize;let choice=next(&mut r);ops[op]+=1;
    e.now+=1+choice%1500;let now=e.now;let w=&works[at];
    let mut observation=String::new();
    match op {
     0=>observation=format!("{:?}",e.request(std::slice::from_ref(&file),now+if choice%2==0{5}else{30000}).map_err(|x|x.kind())),
     1=>observation=format!("{:?}",e.request_again(std::slice::from_ref(&file),false).map_err(|x|x.kind())),
     2=>observation=format!("{:?}",e.request_live_forced(std::slice::from_ref(&file)).map_err(|x|x.kind())),
     3=>observation=format!("{:?}",e.request_backlog(std::slice::from_ref(&file)).map_err(|x|x.kind())),
     4=>e.await_files(&[(file.clone(),if choice%2==0{original.key.clone()}else{"stale".into()})]),
     5=>observation=format!("{:?}",e.request_groups(&[if choice%3==0{"absent"}else{"suite"}.into()]).map_err(|x|x.kind())),
     6=>{observation=format!("{:?}",e.request_commit(std::slice::from_ref(&file)).map_err(|x|x.kind()));},
     7=>{let step=e.scheduler.step(now,|ask|if choice%3==0{None}else{Some(Grant::local(ask.want))});observation=format!("{step:?}");match step{Step::Start(t)=>{starts+=1;flights.push(t);},Step::Cancel(..)=>cancels+=1,_=>()};},
     8|9|10=>{if !flights.is_empty(){let i=(choice as usize)%flights.len();let f=flights.remove(i);let end=[End::Completed,End::Cancelled,End::TimedOut,End::Lost,End::NotStarted,End::Returned][(choice as usize/4)%6];let reports=f.files.iter().enumerate().filter(|(i,_)|(choice>>i)%3!=0).map(|(i,&id)|(id,[Report::Accepted,Report::Unstable,Report::Unknown][(i+choice as usize)%3]));observation=format!("{}",e.scheduler.finish(f.id,end,reports));saves+=1;}},
     11=>{e.scheduler.enqueue(now,w.clone(),Origin::Backlog);},
     12=>{e.scheduler.forget(w.id);},
     13=>{e.scheduler.unlist(w.id);},
     14=>{let old=std::mem::replace(&mut e.scheduler,fresh());e.scheduler.number_after(&old);flights.clear();for w in &works{e.scheduler.enqueue(now,w.clone(),Origin::Backlog);}},
     15=>e.scheduler.promote(now,&[w.id],now+choice%100),
     16=>{e.scheduler.hold_until((choice%2==0).then_some(now+2000));},
     17=>{observation=format!("{}",e.scheduler.cached(w.clone()));},
     18=>{e.scheduler.set_idle(choice%2==0);if let Some(g)=original.group{e.scheduler.set_overloaded(g,choice%3==0);}},
     19=>{if let Some(f)=flights.get((choice as usize)%flights.len().max(1)){if let Some(&id)=f.files.first(){observation=format!("{}",e.scheduler.file_ended(now,f.id,id));}}},
     _=>unreachable!(),
    }
    mix(&mut hash,&format!("{turn}:{op}:{observation}"));
    for w in &works {mix(&mut hash,&format!("{:?}",e.scheduler.state(w.id).map(|(w,p)|(w.id,w.revision,p,w.forced,w.second))));}
   }
   writeln!(out,"{} {hash:016x}",seed+u64::from(grouped)*2500).unwrap();
  }
  bed.end();
 }
 println!("R3_RANDOM sequences=5000 operations=500000 opcode_counts={ops:?} starts={starts} cancels={cancels} finishes={saves}");
}

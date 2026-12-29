//! Named mutation discriminators, head only, no private scheduler fields.
use squeal_scheduler::*;
fn w(key:&str)->Work {Work::new(FileId{project:0,path:0},key.into(),1,Lane(0))}
fn s()->Scheduler {let mut s=Scheduler::new(Policy::new(1,4,None));s.enqueue(0,w("k"),Origin::Backlog);s}
fn start(s:&mut Scheduler)->Tier {match s.step(0,|a|Some(Grant::local(a.want))){Step::Start(t)=>t,x=>panic!("{x:?}")}}
#[test]
fn join_records_live_demand(){let mut s=s();s.await_result(w("k").id,"k");assert!(s.has_request(),"join lost demand");}
#[test]
fn unknown_result_clears_demand_before_same_key_requeue(){let mut s=s();s.await_result(w("k").id,"k");let t=start(&mut s);s.finish(t.id,End::Completed,[(w("k").id,Report::Unknown)]);assert!(!s.has_request());s.enqueue(1,w("k"),Origin::Backlog);assert!(!s.has_request(),"answered demand resurrected");}
#[test]
fn named_batch_keeps_demand_over_rekey(){let mut s=s();s.promote(0,&[w("k").id],10);s.enqueue(1,w("new"),Origin::Backlog);assert!(s.has_request(),"rekey lost named batch demand");}
#[test]
fn stale_await_key_is_not_demand(){let mut s=s();s.await_result(w("k").id,"stale");assert!(!s.has_request(),"stale key became demand");}

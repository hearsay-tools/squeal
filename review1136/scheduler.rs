use squeal_scheduler::*;
fn rng(n: &mut u64) -> u64 { *n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); *n }
fn report() -> Report { REFUSAL }
fn new() -> Scheduler { Scheduler::new(Policy::new(1,10,None)) }
#[test]
fn review_random_600() {
 for seed in 0..600u64 {
  let mut random=seed+19;
  let mode=rng(&mut random)%9;
  let cause_until=3_650_000+rng(&mut random)%100_000;
  let mut schedulers=[new(),new()];
  let id=FileId{project:0,path:0};
  let mut keys=["a".to_string(),"a".to_string()];
  let mut starts=[Vec::new(),Vec::new()];
  let mut accepted=[Vec::new(),Vec::new()];
  let mut injected=[false,false];
  for s in &mut schedulers { s.enqueue(0,Work::new(id,"a".into(),1,Lane(0)),Origin::Edit); }
  let event_at=4_000_000+rng(&mut random)%10_000;
  for tick in 0..11_500u64 {
   let now=tick*1000;
   for w in 0..2 {
    if !injected[w] && now>=event_at {
     injected[w]=true;
     match mode {
      0|1|2=>(),
      3=>{keys[w]="b".into();let mut work=Work::new(id,keys[w].clone(),2,Lane(0));work.edited=true;schedulers[w].enqueue(now,work,Origin::Edit);},
      4=>{schedulers[w].forget(id);schedulers[w].enqueue(now,Work::new(id,keys[w].clone(),2,Lane(0)),Origin::Edit);},
      5=>{schedulers[w].request(id,&keys[w]);},
      6=>{schedulers[w]=new();schedulers[w].enqueue(now,Work::new(id,keys[w].clone(),2,Lane(0)),Origin::Edit);},
      7=>{keys[w]="settings".into();let mut work=Work::new(id,keys[w].clone(),2,Lane(0));work.edited=true;schedulers[w].enqueue(now,work,Origin::Edit);},
      _=>{let mut work=Work::new(id,keys[w].clone(),2,Lane(0));work.forced=true;schedulers[w].enqueue(now,work,Origin::Edit);}
     }
    }
    for _ in 0..4 {
     match schedulers[w].step(now,|a|Some(Grant::local(a.want))) {
      Step::Start(t)=>{
       starts[w].push(now);
       let n=starts[w].len();
       let refusal=match mode {0=>true,1=>n%5!=0,2=>now<cause_until,_=>!injected[w]};
       let r=if refusal {report()} else {accepted[w].push(now);Report::Accepted};
       assert!(schedulers[w].finish(t.id,End::Completed,[(id,r)]));
      },
      Step::Idle(_)=>break,
      Step::Cancel(run,_)=>{schedulers[w].finish(run,End::Cancelled,[]);}
     }
    }
   }
  }
  println!("ROW seed={seed} mode={mode} writer_stops={cause_until} event_at={event_at} starts={starts:?} accepted={accepted:?}");
 }
}

mod review1297 {
use super::*;
use std::{sync::mpsc,thread};
use squeal_scheduler::Grant;
fn rings(t:&Scratch,peer:Value)->(WorktreeEngine,mpsc::Receiver<()>) { let(tx,rx)=mpsc::channel();let mut reg=t.reg();reg.ring=Arc::new(move||{let _=tx.send(());});let e=configured(t,lane("box","not-run"),peer,None,reg);e.wake_remote(true).unwrap();(e,rx) }
fn steps(e:&mut WorktreeEngine,r:&mpsc::Receiver<()>,s:Instant,mut done:impl FnMut(&mut WorktreeEngine)->bool){while !done(e){assert!(s.elapsed()<Duration::from_secs(20),"{:?}",e.status());let (w,_,_)=turn(e,s.elapsed().as_millis()as u64);sleep(r,w.saturating_sub(s.elapsed().as_millis()as u64).min(25));}}
fn side()->String{std::env::var("SIDE").unwrap()}
fn calls(t:&Scratch)->String{fs::read_to_string(t.0.join("calls")).unwrap_or_default()}
fn start(t:&Scratch,own:bool,n:i64,stream:bool)->(WorktreeEngine,mpsc::Receiver<()>,Instant){
 if own{t.write("squeal.config.json",r#"{"checks":[{"name":"suite","runner":"vitest","at":"stop"}],"coverage":{"enabled":false},"runner":{"timeoutMs":15000},"baseline":{"onStart":"lookup-then-run-missing"}}"#)}else{t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"runner":{"timeoutMs":15000},"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#)}
 if stream && n == -1 {let text=fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();t.write("squeal.config.json",&text.replace("15000","1200"));}
 fs::write(t.0.join("hold-run-a.test.mjs"),"").unwrap();
 let (mut e,r)=rings(t,object!{"files"=>array!["a.test.mjs"],"burst"=>n,"endless"=>stream});
 let s=Instant::now();if own{steps(&mut e,&r,s,|e|e.control().ready); assert_eq!(e.request_groups(&["suite".into()]).unwrap(),1);}
 steps(&mut e,&r,s,|_|calls(t).contains(" open a.test.mjs"));while r.try_recv().is_ok(){} (e,r,s)
}
fn turn(e:&mut WorktreeEngine,now:u64)->(u64,usize,Option<ResultBatch>){
 let mut seen=0;let w=e.step_with(now,1000+now as i64,|a|Some(Grant::local(a.want)),|ev|{if matches!(ev,squeal_wire::Event::FileEnded{..}){seen+=1}}).unwrap();
 let mut b=None;if let Some((id,v))=e.pending(){if let Write::Results(r)=v{b=Some(r.clone())}e.ack(id).unwrap()}
 (w,seen,b)
}
fn sleep(rx:&mpsc::Receiver<()>,n:u64){if n>0{let _=rx.recv_timeout(Duration::from_millis(n));}while rx.try_recv().is_ok(){}}
fn case(own:bool,what:&str,n:i64){
 let t=Scratch::new("finite");let(mut e,bell,start)=start(&t,own,n,true);
 fs::remove_file(t.0.join("hold-run-a.test.mjs")).unwrap();until(||calls(&t).contains("all sent"));thread::sleep(Duration::from_millis(100));
 let offset=if what=="limit"{e.active_tier().unwrap().deadline.unwrap()-start.elapsed().as_millis()as u64}else{0};
 let go=Instant::now();match what{"stop"=>e.stop_runs().unwrap(),"cut"=>{t.write("a.test.mjs","export default 2;");e.reconcile()},_=>{}}
 let(mut seen,mut step,mut signal,mut result)=(0,0,None,None);
 while go.elapsed()<Duration::from_secs(6){
 let now=start.elapsed().as_millis()as u64+offset;let(w,count,b)=turn(&mut e,now);step+=1;seen+=count;
 if signal.is_none()&&calls(&t).contains(" cancel\n"){signal=Some(go.elapsed().as_millis())}
 if let Some(b)=b{result=Some((go.elapsed().as_millis(),b.end));break}
 sleep(&bell,w.saturating_sub(start.elapsed().as_millis()as u64+offset).min(25));
 }
 eprintln!("FINITE {} own={own} what={what} n={n} seen={seen} steps={step} cancelled_ms={signal:?} result={result:?}",side());
 let _=e.shutdown();
}
#[test] fn finite_controls(){for own in [true,false]{for n in [6400,2048,65,64,63,0]{for action in ["stop","cut","limit"]{case(own,action,n)}}}}
}

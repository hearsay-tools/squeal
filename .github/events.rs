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
fn burst(own:bool,n:i64,tx:mpsc::Sender<()>,rx:mpsc::Receiver<()>,gap:bool){
 let t=Scratch::new(if own{"pass"}else{"shared"});let(mut e,bell,start)=start(&t,own,n,false);
 tx.send(()).unwrap();rx.recv_timeout(Duration::from_secs(20)).unwrap();
 let held=t.0.join("hold-run-a.test.mjs");if !gap{fs::remove_file(&held).unwrap()}else{fs::write(t.0.join("seam"),"").unwrap()}
 let go=Instant::now();let(mut full,mut later,mut seen,mut result,mut step_count,mut idle,mut zeros,mut longest)=(0,0,0,None,0,0,0,0);
 loop{
 assert!(go.elapsed()<Duration::from_secs(12),"{own} {n} {} {seen}",calls(&t));
 let now=start.elapsed().as_millis()as u64;let(w,count,b)=turn(&mut e,now);step_count+=1;seen+=count;
 if count>=64{full+=1;if w>now{later+=1}}
 if let Some(b)=b{assert!(result.is_none());assert_eq!(b.files[0].decision,Decision::Accepted,"{b:?}");assert_eq!(b.files[0].remote.as_deref(),Some("box"));result=Some((go.elapsed().as_micros(),seen,step_count));}
 if result.is_some() && seen>=n as usize {if w>now{idle+=1;zeros=0}else{zeros+=1;longest=longest.max(zeros)}if idle>=8||longest>=200{break}}
 sleep(&bell,w.saturating_sub(start.elapsed().as_millis()as u64).min(25));
 }
 eprintln!("BURST {} own={own} n={n} seam={gap} result_us_seen_steps={result:?} total={seen} full={full} notImmediate={later} idle={idle} longestZero={longest}",side());
 assert_eq!(seen,n as usize);assert!(longest<200);assert!(e.status().files[0].current);e.shutdown().unwrap();
}
fn pair(n:i64,gap:bool){let(a,b)=mpsc::channel();let(c,d)=mpsc::channel();let j=thread::Builder::new().name("owned".into()).spawn(move||burst(true,n,a,d,gap)).unwrap();burst(false,n,c,b,false);j.join().unwrap()}
#[test] fn bursts(){for n in [0,63,64,65,2048,6400]{pair(n,false)}}
#[test] fn seam(){pair(65,true)}
fn flood(own:bool,what:&str,pace:u64){
 let t=Scratch::new("stream");let(mut e,r,start)=start(&t,own,if what=="wall"{-1}else{0},true);
 fs::remove_file(t.0.join("hold-run-a.test.mjs")).unwrap();until(||calls(&t).contains("streaming"));thread::sleep(Duration::from_millis(180));
 let offset=if what=="limit"{e.active_tier().unwrap().deadline.unwrap()-start.elapsed().as_millis()as u64}else{0};
 let go=Instant::now();eprintln!("DUE own={own} {what} now={:?} deadline={:?}",start.elapsed(),e.active_tier().unwrap().deadline);match what{"stop"=>e.stop_runs().unwrap(),"cut"=>{t.write("a.test.mjs","export default 2;");e.reconcile()},_=>{}}
 let(mut seen,mut full,mut total,mut signal,mut result)=(0,0,0,None,None);
 while go.elapsed()<Duration::from_millis(if what=="wall"{2200}else{600}){
 let now=start.elapsed().as_millis()as u64+offset;let(w,count,b)=turn(&mut e,now);total+=1;seen+=count;if count>=64{full+=1}
 if signal.is_none()&&calls(&t).contains(" cancel\n"){signal=Some(go.elapsed().as_millis())}
 if let Some(b)=b{result=Some((go.elapsed().as_millis(),b.end));break}
 sleep(&r,w.saturating_sub(start.elapsed().as_millis()as u64+offset).min(25)); if pace>0{thread::sleep(Duration::from_millis(pace));}
 }
 eprintln!("STREAM {} own={own} what={what} pace={pace} elapsed={} seen={seen} full={full}/{total} cancelled_ms={signal:?} result={result:?} offset={offset}",side(),go.elapsed().as_millis());
 fs::write(t.0.join("drain"),"").unwrap();let emptied=Instant::now();
 while result.is_none()&&emptied.elapsed()<Duration::from_secs(4){let(_,count,b)=turn(&mut e,start.elapsed().as_millis()as u64+offset);seen+=count;if let Some(b)=b{result=Some((go.elapsed().as_millis(),b.end))} if count==0{thread::sleep(Duration::from_millis(1));}}
 eprintln!("AFTER {} own={own} {what} pace={pace} seen={seen} cancel={} result={result:?}",side(),calls(&t).contains(" cancel\n"));e.shutdown().unwrap();
}
#[test]fn real_deadline(){flood(true,"wall",1);flood(false,"wall",1)}
#[test]fn neighbor(){let j=thread::Builder::new().name("other".into()).spawn(||flood(true,"limit",1)).unwrap();let(a,b)=mpsc::channel();a.send(()).unwrap();thread::sleep(Duration::from_millis(270));burst(false,65,a,b,false);j.join().unwrap()}
}

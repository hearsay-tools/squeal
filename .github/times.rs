mod review1297 {
use super::*;
use std::{process::{Command,Stdio},time::{SystemTime,UNIX_EPOCH},sync::atomic::AtomicUsize};
fn run(mode:&str,offset:i64,bound:u64){
 let mut cmd=Command::new(std::env::var("GUEST").unwrap());
 let frame=encode_line(Message::Reply{id:1,result:Ok(Value::Null)}).unwrap();
 let stamp=std::env::var("STAMP").unwrap();let _=std::fs::remove_file(&stamp);
 let child=SshChild::spawn(cmd.arg(mode).env("FRAME",frame).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())).unwrap();
 let mut c=ended();let exit=Arc::new(AtomicBool::new(false));let (state,wake)=State::new(HostRunner::Vitest,exit.clone()).unwrap();
 c.state=Arc::new(state);let (tx,rx)=mpsc::channel();c.send=Some(tx.clone());let s=c.state.clone();
 let count=Arc::new(AtomicUsize::new(0));let n=count.clone();s.started(Arc::new(move |_|{n.fetch_add(1,Ordering::SeqCst);}));
 let force=Force{hook:Arc::new(|_,_,_|()),send:tx};
 let join=thread::spawn(move||pump(child,rx,wake,s,Deadlines::default(),Arc::new(|_|()),force));
 if mode=="stop"{thread::spawn(move||{thread::sleep(Duration::from_millis(80));exit.store(true,Ordering::Release)});}
 let from=Instant::now();let limit=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as i64+bound as i64*1000000;
 let args=vec![Value::from(format!("when:{}",limit+offset*1000000))];
 let a=c.request(Method::Environment,args,bound);let waited=from.elapsed().as_micros();
 if let Err(ref err)=a {assert_eq!(c.request(Method::Environment,vec![],bound).unwrap_err(),*err);}
 drop(c);join.join().unwrap();let loss=count.load(Ordering::SeqCst);
 let real=std::fs::read(&stamp).ok().and_then(|v|v.try_into().ok()).map(|b|(i64::from_ne_bytes(b)-limit)/1000);
 eprintln!("TIMED {} {mode} bound={bound} offset={offset} actual_us={real:?} wait_us={waited} notices={loss} {a:?}",std::env::var("SIDE").unwrap());
 assert_eq!(loss,usize::from(a.is_err()));
}
#[test] fn exits(){for m in ["closed","held"]{for d in [0,60,110,150,200,250,300,340,400]{run(m,-d,600)} for d in [150,300]{run(m,-d,680)}}}
#[test] fn edge(){for d in 1..=15{run("reply",-d,85);run("reply",d,85)}}
#[test] fn limits(){run("never",0,600);run("stop",0,30000);let mut c=ended();let (send,_rx)=mpsc::channel();c.send=Some(send);let start=Instant::now();let a=c.request(Method::Environment,vec![],100);eprintln!("STUCK {} bound=100 waited={:?} {a:?}",std::env::var("SIDE").unwrap(),start.elapsed());}
}

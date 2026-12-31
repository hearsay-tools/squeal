#[cfg(test)] pub(super) mod review1285 {
 use super::*;
 use std::process::{Command,Stdio};
 type Gate=(mpsc::Sender<()>,mpsc::Receiver<()>);
 static WAIT:Mutex<Option<Gate>>=Mutex::new(None);
 pub fn gate(){let g=WAIT.lock().unwrap().take(); if let Some((at,go))=g{at.send(()).unwrap();go.recv_timeout(Duration::from_secs(5)).unwrap();}}
 fn guest(script:&str)->(Channel,mpsc::Sender<()>) {
   let mut cmd=Command::new("sh");cmd.args(["-c",script]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
   let child=crate::ssh::test_child(&mut cmd);
   let (send,recv)=mpsc::channel();let (end,done)=mpsc::channel();let deadlines=Deadlines::default();
   let force=Force{hook:Arc::new(|_,_,done|{thread::spawn(move||{thread::sleep(Duration::from_millis(40));done()});}),send:send.clone()};
   INIT_STATE
   let state=Arc::new(state);let shared=state.clone();
   let (at,hit)=mpsc::channel();let (go,release)=mpsc::channel(); *WAIT.lock().unwrap()=Some((at,release));
   thread::spawn(move||{pump(child,recv,WAKE_ARG shared,deadlines,Arc::new(|_|()),force);let _=end.send(());});
   let c=Channel{next:AtomicI64::new(1),send:Some(send),done:Mutex::new(done),state,deadlines};
   hit.recv_timeout(Duration::from_secs(5)).unwrap();(c,go)
 }
 fn ms(start:Instant)->u128 {start.elapsed().as_millis()}
 #[test] fn review1285_pipe(){
   let r=|id|encode_line(Message::Reply{id,result:Ok(Value::Null)}).unwrap();let line=|id|format!("printf '%s' '{}'",r(id));
   for what in ["edge","saturated","cancel","full","forced","eof","dead","inherited","stop","deadline","closed_err","inherited_deadline","drain"] {
    let notice=encode_line(Message::Event(Event::BeforeForce{run:1,env:squeal_json::object!{}})).unwrap();
    let script=match what {
     "cancel"=>format!("read a; read b; {}; {}; exit 7",line(2),line(1)),
     "full"=>format!("sleep 0.1; read a; read b; {}; {}; exit 7",line(2),line(1)),
     "forced"=>format!("read a; printf '%s' '{notice}'; read b; {}; exit 7",line(1)),
     "dead"=>"read a; sleep 0.03; exit 7".into(),
     "drain"=>"read a; exec 1>&-; sleep 2".into(),
     "inherited"|"inherited_deadline"=>"read a; sleep 0.03; sleep 2 & exit 7".into(),
     "stop"|"deadline"=>"read a; exec sleep 8".into(),
     "closed_err"=>format!("exec 2>&-; read a; sleep 0.05; {}; exit 7",line(1)),
     "eof"=>format!("read a; {}; exit 7",line(1)),
     _=>format!("read a; {}; exec sleep 1",line(1))
    };
    let (c,go)=guest(&script);
    if what=="saturated" { FILL_WAKE }
    let args=if what=="full"{vec![Value::from("x".repeat(2_000_000))]}else{vec![]};
    let run=c.submit(Method::Run,args,if matches!(what,"drain"|"deadline"|"inherited_deadline"){75}else{10000},false).unwrap();
    let start=Instant::now();go.send(()).unwrap();
    if matches!(what,"full"|"cancel"){thread::sleep(Duration::from_millis(25));let now=Instant::now();let a=c.request(Method::Cancel,vec![],1500);eprintln!("REVIEW cancel {what} {:?} {}ms",a,ms(now));}
    if what=="stop"{thread::sleep(Duration::from_millis(20));c.state.exit.store(true,Ordering::Release);}
    let ans=run.wait();let elapsed=ms(start);if matches!(what,"eof"|"closed_err"){thread::sleep(Duration::from_millis(64));}
    eprintln!("REVIEW pump {what}: {elapsed}ms answer={ans:?} loss={:?}",c.state.lost());drop(c);
   }
 }
}

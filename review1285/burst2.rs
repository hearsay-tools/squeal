#[test]
fn review1285_burst(){
 for count in [0,64,256,2048] {
 let t = Scratch::new("burst");
 t.write("squeal.config.json",r#"{"checks":[{"name":"suite","runner":"vitest","at":"stop"}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
 let (ring,rung)=std::sync::mpsc::channel::<()>(); let mut reg=t.reg();reg.ring=Arc::new(move||{let _=ring.send(());});
 let mut e=configured(&t,lane("box","not-run"),object!{"files"=>array!["a.test.mjs"],"burst"=>count},None,reg);
 e.wake_remote(true).unwrap();until(||{pump(&mut e,0);e.control().ready});
 assert_eq!(e.request_groups(&["suite".into()]).unwrap(),1);
 let start=Instant::now();let now=||start.elapsed().as_millis() as u64;let mut ticks=vec![];let mut seen=0;
 loop {
  let n=now();assert!(n<12000);let before=seen;
  let next=e.step_with(n,1000+n as i64,|_|Some(squeal_scheduler::Grant::local(1)),|_|seen+=1).unwrap();
  if seen!=before{ticks.push((n,next-n,seen-before));}
  if let Some((token,write))=e.pending(){let got=matches!(write,Write::Results(_));e.ack(token).unwrap();if got {break;}}
  let _=rung.recv_timeout(Duration::from_millis(next.saturating_sub(now()).min(25)));while rung.try_recv().is_ok(){}
 }
 let at=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
 let calls=fs::read_to_string(t.0.join("calls")).unwrap();let reply:u128=calls.lines().filter_map(|s|s.split_once(" finished ")).last().unwrap().1.parse().unwrap();
 eprintln!("REVIEW burst count={count} seen={seen} end_result={} ticks={ticks:?}",at-reply);
 e.shutdown().unwrap();
 }
}
#[test]
fn review1285_burst_loss(){
 for (alive,depart) in [(160,35),(160,120),(800,35),(30000,35)] {
 let t = Scratch::new("inherit");
 let config=t.0.join(".config/squeal"); fs::create_dir_all(&config).unwrap();
 let pools=object!{"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>lane("box","not-run")}}; fs::write(config.join("pools.json"),to_string(&pools)).unwrap();
 let mut e=with_peer(&t,object!{"files"=>array!["a.test.mjs"],"depart"=>depart,"trace"=>true},None,t.reg(),move|o|{
    let next=o.start_host.clone();o.start_host=Arc::new(move|mut opts|{opts.launch.deadlines.alive_ms=alive;next(opts)});
 });
 e.wake_remote(true).unwrap();let start=Instant::now();let mut b=None;
 until_in(44,||{b=pump(&mut e,start.elapsed().as_millis() as u64);b.is_some()});
 let calls=fs::read_to_string(t.0.join("calls")).unwrap();let result=b.unwrap();let took=start.elapsed().as_millis();eprintln!("REVIEW depart={depart} limit={alive} took={took} starts={} runs={} files={:?}",calls.matches(" start ").count(),calls.matches(" run ").count(),result.files.iter().map(|f|(&f.decision,&f.remote)).collect::<Vec<_>>());
 e.shutdown().unwrap();
 }
}

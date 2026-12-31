#[test] fn review1297_retry(){
 for method in ["closure","admit"] { for mode in ["once","twice","never"]{
 let d=tempfile::tempdir().unwrap();let env=setup(d.path());let msgs=Arc::new(Mutex::new(Vec::new()));let logs=msgs.clone();
 let o=peer_logged(&env,&format!(r#"if(m==='{method}'){{fs.appendFileSync('tries','x');if('{mode}'==='never')return;
 if('{mode}'==='twice'||fs.statSync('tries').size===1){{require('child_process').spawn('sleep',['1.3'],{{stdio:'inherit'}}).unref();return setTimeout(()=>process.exit(7),560)}}}}"#),Arc::new(move|msg|logs.lock().unwrap().push(msg.to_string())));
 let lane=Lane::new(o);let out=lane.run(&[file()],&request(&env,"r")).unwrap();let tries=fs::read(env.home().join("tries")).unwrap().len();let _=lane.close();
 eprintln!("RETRIES {} {method} {mode} tries={tries} remote={:?} notRun={:?} log={:?}",std::env::var("SIDE").unwrap(),out["remote"],out["notRun"],msgs.lock().unwrap());
 }
}}

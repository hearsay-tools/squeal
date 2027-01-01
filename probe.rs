use super::*;
use std::{thread,os::unix::fs::PermissionsExt};
fn shim(r:&Repo, cmd:&str) {
 let bin=r.home.join("bin");fs::create_dir(&bin).unwrap();
 let path=bin.join("git");
 fs::write(&path,format!(r#"#!/bin/sh
read t rest < /proc/uptime
fail=n
if [ ! -e "$HOME/good" ]; then
 case '{cmd}' in
 late|all) if [ -f "$HOME/listed" ] && {{ [ '{cmd}' = all ] || [ "$1" = rev-list ]; }}; then fail=y; fi;;
 "$1") fail=y;;
 esac
fi
echo "$t $1 $fail" >> "$HOME/calls"
if [ "$fail" = y ]; then exit 128; fi
if [ "$1" = ls-remote ]; then : > "$HOME/listed"; fi
exec /usr/bin/git "$@"
"#)).unwrap();fs::set_permissions(path,fs::Permissions::from_mode(0o755)).unwrap();
}
fn fail_times(r:&Repo)->Vec<f64>{calls(r).lines().filter(|l|l.ends_with(" y")).map(|l|l.split_whitespace().next().unwrap().parse().unwrap()).collect()}
fn cpu(pid:u32)->f64 {
 let s=fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
 s.split_whitespace().skip(13).take(4).map(|x|x.parse::<u64>().unwrap()).sum::<u64>() as f64/100.
}
fn case(cmd:&str, recovery:u64){
 let (_from,r)=if matches!(cmd,"late"|"all") {let (from,remote,_)=ready("");(from,clone(&remote))} else {acceptance::fixture_of("",acceptance::elsewhere)};
 shim(&r,cmd); let mut child=r.start();let start=Instant::now();
 if recovery>0 {until(||!fail_times(&r).is_empty());} else {until(||r.home.join("listed").exists());}
 let began=Instant::now();let s=r.status(&["--wait","10000"],0);let waited=began.elapsed().as_millis();
 assert_eq!(s["wait"]["outcome"],"quiet");assert!(s["wait"]["takingResults"].is_null());assert_eq!(s["testFileCounts"]["unknown"],1);
 let span=if recovery==0 {120} else {recovery};
 thread::sleep(Duration::from_secs(span).saturating_sub(start.elapsed()));
 let times=fail_times(&r);let n=calls(&r).lines().count();let used=cpu(child.id());
 let before=r.status(&[],0);assert_eq!(before["testFileCounts"]["unknown"],1);
 let mut t=0.;
 if recovery>0 {
 fs::write(r.home.join("good"),"").unwrap();
 let deadline=match recovery{10=>36,45=>96,_=>218};
 loop {
 let s=r.status(&[],0); if s["testFileCounts"]["current"]==1 {break;}
 assert!(start.elapsed().as_secs()<deadline,"{cmd} {recovery} {times:?} late");thread::sleep(Duration::from_millis(240));
 }
 t=start.elapsed().as_secs_f64(); current(&r);let after=r.status(&["--wait","10000"],0);assert_eq!(after["wait"]["outcome"],"quiet");assert!(after["wait"]["takingResults"].is_null());
 }
 assert!(!times.is_empty());let f:Vec<_>=times.iter().take(6).map(|x|x-times[0]).collect();
 eprintln!("RESULT {cmd} repair={recovery} calls={n} failed={} cpu={used:.2} first_gaps={f:.2?} wait_ms={waited} current_s={t:.2}",times.len());
 r.stop();assert!(child.wait().unwrap().success());
}
#[test]
#[ignore]
fn placeholder(){}
#[test]
fn persistent(){thread::scope(|s|for cmd in ["all","late"] {s.spawn(move||case(cmd,0));});}
#[test]
fn recovery(){thread::scope(|s|for cmd in ["rev-list","fetch","ls-tree"] {for secs in [10,45,180]{s.spawn(move||case(cmd,secs));}});}
const LOOK:&str=r#","lookAgain":{"everySeconds":1,"forSeconds":15}"#;
fn healthy(r:&Repo){fs::write(r.home.join("good"),"").unwrap();}
fn output(r:&Repo,args:&[&str])->String {
 let out=r.cmd("/usr/bin/git").args(args).output().unwrap();assert!(out.status.success(),"{out:?}");String::from_utf8(out.stdout).unwrap().trim().into()
}
fn close(r:&Repo,mut child:std::process::Child){r.stop(); assert!(child.wait().unwrap().success());}
fn wait_failed(r:&Repo){until(|| !fail_times(r).is_empty());let s=r.status(&["--wait","10000"],0);assert_eq!(s["wait"]["outcome"],"quiet");assert!(s["wait"]["takingResults"].is_null());assert_eq!(s["testFileCounts"]["unknown"],1);}
// Start at M with an export at its parent A only. Give M a different passing file.
#[test]
fn switch_tree(){
 let look=r#","lookAgain":{"everySeconds":2,"forSeconds":45}"#;
 let (from,_unused)=acceptance::fixture_of(look,acceptance::elsewhere);
 let branch=output(&from,&["symbolic-ref","HEAD"]);
 from.git(&["switch","--detach","-q","HEAD^"]);
 fs::write(from.root.join("x.test.mjs"),format!("{TEST}\n// M")).unwrap();
 from.git(&["commit","-qam","M"]);from.git(&["push","-q","origin",&format!("HEAD:{branch}")]);
 let c=from.start();from.run(&["run","--all","--wait"],0);close(&from,c);
 let bundle_path=from.home.join("M.gz");from.run(&["export","--out",bundle_path.to_str().unwrap()],0);
 let b=squeal_ci::codec::read_bundle(&fs::read(bundle_path).unwrap()).unwrap();
 let text=acceptance::elsewhere(&from,&b,squeal_json::to_string(&b));
 let name="squeal-results.json.gz";
 fs::write(from.root.join(name),squeal_ci::codec::gzip(text.as_bytes())).unwrap();from.git(&["add","-f",name]);from.git(&["commit","-qm","M export"]);
 let r=clone(&from.home.join("remote.git"));shim(&r,"ls-tree");let child=r.start();wait_failed(&r);
 // Allow a second failure, then publish the exact ref during the longer pause.
 until(||fail_times(&r).len()>=2);
 from.git(&["push","-q","origin",&format!("HEAD:refs/squeal/{}",b["header"]["commit"].as_str().unwrap())]);
 until(||r.count("SELECT count(*) FROM imports")>=2);
 assert_eq!(r.status(&[],0)["testFileCounts"]["unknown"],1);
 let times=fail_times(&r);let began=Instant::now();healthy(&r);current(&r);
 let gap=began.elapsed().as_secs_f64();
 eprintln!("TREE first fails={times:.2?} seconds to current after new export failed={gap:.2}, expected ~2; log={}",calls(&r).replace('\n',";"));
 close(&r,child);
}
// Same target, different published object, both fetches fail. The next interval must reset.
#[test]
fn switch_oid(){
 let (from,r)=acceptance::fixture_of(LOOK,acceptance::elsewhere);
 shim(&r,"fetch");let child=r.start();wait_failed(&r);until(||fail_times(&r).len()>=2);
 let commit=output(&from,&["rev-parse","HEAD^"]);from.git(&["commit","-qm","next export","--allow-empty"]);
 from.git(&["push","-q","origin",&format!("HEAD:refs/squeal/{commit}")]);
 until(||fail_times(&r).len()>=3);healthy(&r);current(&r);
 let f=fail_times(&r);let c=calls(&r); let ok=c.lines().find(|l|l.ends_with("fetch n")).unwrap().split_whitespace().next().unwrap().parse::<f64>().unwrap();
 let gap=ok-f[2];eprintln!("OID {f:.2?} reset delay={gap:.2}");close(&r,child);assert!((0.93..2.0).contains(&gap),"OID_RESET_FAILED: {gap}");
}
fn verify(r:&Repo,red:bool,id:u64){
 // A named *snapshot* cannot request a run. Once the edit has settled a pass is never allowed for red.
 let want=if red{"fail"}else{"pass"};let code=i32::from(red);
 let test="x.test.mjs";
 let began=Instant::now();
 loop {
  let out=r.cmd(env!("CARGO_BIN_EXE_squeal")).args(["status","--json",test]).output().unwrap();
  let snap=parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();let value=snap["selection"]["result"].as_str().unwrap_or("");
  if value=="pass" || value=="fail" { assert_eq!(value,want,"sequence {id}: {snap:?}");break; }
  assert!(began.elapsed().as_secs()<15,"seq {id}: unsettled {snap:?} {}",calls(r));thread::sleep(Duration::from_millis(100));
 }
 let s=r.status(&[test],code);
 let fresh=clone(&r.root);
 // clone omits local edits. Compare the same bytes and all tracked input files.
 fs::copy(r.root.join(test),fresh.root.join(test)).unwrap();
 for name in [test,"squeal.config.json"] {assert_eq!(fs::read(r.root.join(name)).unwrap(),fs::read(fresh.root.join(name)).unwrap());}
 let c=fresh.start();fresh.run(&["run","--all","--force","--wait"],code);
 let f=fresh.status(&[test],code);
 assert_eq!(s["selection"]["result"],f["selection"]["result"],"seq={id}");
 assert_eq!(s["selection"]["testFiles"][0]["verdict"],f["selection"]["testFiles"][0]["verdict"],"seq={id}");
 close(&fresh,c);
}
fn sequence(id:u64, rand:u64){
 let cmd=["fetch","ls-tree","rev-list"][(id%3) as usize];
 let (from,r)=acceptance::fixture_of(LOOK,acceptance::elsewhere);
 let branch=output(&from,&["symbolic-ref","HEAD"]);let main=branch.strip_prefix("refs/heads/").unwrap();
 let old=output(&from,&["rev-parse","HEAD^"]);
 let variant=(id/3)%5;
 if variant==2 {r.git(&["switch","-qc","topic"]);r.git(&["commit","--allow-empty","-qm","topic"]);}
 let peer=if variant==3 || rand%5==1 {Some(r.peer())} else {None};
 shim(&r,cmd);let mut child=r.start();wait_failed(&r);
 let red=variant==4 || rand%4==0;
 let restart=variant==0 || rand%7==1;
 let rename=variant==1 || rand%3==0;
 thread::sleep(Duration::from_millis(rand%210));
 // Rotate an export and advance the remote default branch. The new commit is empty so the file still matches.
 from.git(&["commit","--allow-empty","-qm","new object"]);
 from.git(&["push","-q","origin",&format!("HEAD:refs/squeal/{old}")]);
 from.git(&["switch","--detach","-q",&old]);from.git(&["commit","--allow-empty","-qm","advance"]);
 from.git(&["push","-q","origin",&format!("HEAD:{branch}")]);
 output(&r,&["fetch","-q","origin"]);
 if rename {r.git(&["remote","rename","origin","upstream"]);}
 let remote=if rename{"upstream"}else{"origin"};let target=format!("{remote}/{main}");
 if rand%2==0 {healthy(&r);}
 match variant {
  0=>r.git(&["commit","-q","--allow-empty","-m","local"]),
  1=>r.git(&["switch","-q","-c","new",&target]),
  2=>r.git(&["rebase","--reapply-cherry-picks",&target]),
  3=>r.git(&["merge","-q","--ff-only",&target]),
  _=>r.git(&["switch","-q","--detach",&target]),
 }
 if red {fs::write(r.root.join("x.test.mjs"),format!("{TEST}\ntest('broken',()=>{{throw Error('broken {id}')}});\n")).unwrap();}
 if restart && red {until(|| !r.status(&[],0)["knownFailures"].as_array().unwrap().is_empty());}
 if restart {close(&r,child);healthy(&r);child=r.start();}
 if let Some(p)=&peer {p.run(&["start"],0);}
 healthy(&r);
 if red {until(|| !r.status(&[],0)["knownFailures"].as_array().unwrap().is_empty());}
 verify(&r,red,id);
 if let Some(p)=&peer {verify(p,false,id);}
 eprintln!("SEQ id={id} {cmd} variant={variant} peer={} restart={restart} rename={rename} red={red} fail_count={} OK",peer.is_some(),fail_times(&r).len());
 close(&r,child);
}
#[test]
fn sequences(){
 let mut seed=1349267u64;
 for batch in 0..15 {thread::scope(|s|for i in 0..4 {
  seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);let x=seed>>17;
  s.spawn(move||sequence(batch*4+i,x));
 });}
}
#[test]
fn pairs(){
 let (_from,_unused)=acceptance::fixture_of("",acceptance::elsewhere);
 for i in 0..20 {let r=clone(&_from.home.join("remote.git"));shim(&r,"noop");
 let start=Instant::now();let c=r.start();
 let v=r.status(&["--wait","10000"],0);let t=start.elapsed().as_millis();
 assert_eq!(v["testFileCounts"]["current"],1);assert!(v["wait"]["takingResults"].is_null());let n=calls(&r).lines().count();current(&r);
 eprintln!("PAIR {i} ms={t} calls={n}");close(&r,c);
 }
}

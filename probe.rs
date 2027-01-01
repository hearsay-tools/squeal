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
if [ "$1" = ls-tree ]; then echo "$t $5 $fail" >> "$HOME/trees"; fi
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
 if cmd=="late" {until(||r.home.join("listed").exists());}else{until(||!fail_times(&r).is_empty());}
 let began=Instant::now();let s=r.status(&["--wait","10000"],0);let waited=began.elapsed().as_millis();
 assert_eq!(s["wait"]["outcome"],"quiet");assert!(s["wait"]["takingResults"].is_null());assert_eq!(s["testFileCounts"]["unknown"],1);
 let span=if recovery==0 {60} else {recovery};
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
 let f:Vec<_>=times.iter().take(6).map(|x|x-times[0]).collect();
 eprintln!("RESULT {cmd} repair={recovery} calls={n} failed={} cpu={used:.2} first_gaps={f:.2?} wait_ms={waited} current_s={t:.2}",times.len());
 r.stop();assert!(child.wait().unwrap().success());
}
#[test]
#[ignore]
fn placeholder(){}
#[test]
fn persistent(){thread::scope(|s|for cmd in ["rev-list","fetch","ls-tree","late"] {s.spawn(move||case(cmd,0));});}
const LOOK:&str=r#","lookAgain":{"everySeconds":1,"forSeconds":15}"#;
fn healthy(r:&Repo){fs::write(r.home.join("good"),"").unwrap();}
fn output(r:&Repo,args:&[&str])->String {
 let out=r.cmd("/usr/bin/git").args(args).output().unwrap();assert!(out.status.success(),"{out:?}");String::from_utf8(out.stdout).unwrap().trim().into()
}
fn close(r:&Repo,mut child:std::process::Child){r.stop(); assert!(child.wait().unwrap().success());}
fn wait_failed(r:&Repo){until(|| !fail_times(r).is_empty());let s=r.status(&["--wait","10000"],0);assert_eq!(s["wait"]["outcome"],"quiet");assert!(s["wait"]["takingResults"].is_null());assert_eq!(s["testFileCounts"]["unknown"],1);}
// Start at M with an export at its parent A only. Give M a different passing file.
fn change(n:usize,back:bool){
 let look=r#","lookAgain":{"everySeconds":2,"forSeconds":45}"#;
 let (from,_unused)=acceptance::fixture_of(look,acceptance::elsewhere);
 let branch=output(&from,&["symbolic-ref","HEAD"]);
 from.git(&["switch","--detach","-q","HEAD^"]);
 let a=output(&from,&["rev-parse","HEAD"]);if n==1 && !back {fs::write(from.root.join("x.test.mjs"),format!("{TEST}\n// M")).unwrap();}
 from.git(&["commit","--allow-empty","-qam","M"]);from.git(&["push","-q","origin",&format!("HEAD:{branch}")]);
 let c=from.start();from.run(&["run","--all","--wait"],0);close(&from,c);
 let bundle_path=from.home.join("M.gz");from.run(&["export","--out",bundle_path.to_str().unwrap()],0);
 let b=squeal_ci::codec::read_bundle(&fs::read(bundle_path).unwrap()).unwrap();
 let text=acceptance::elsewhere(&from,&b,squeal_json::to_string(&b));
 let name="squeal-results.json.gz";
 fs::write(from.root.join(name),squeal_ci::codec::gzip(text.as_bytes())).unwrap();from.git(&["add","-f",name]);from.git(&["commit","-qm","M export"]);
 let r=clone(&from.home.join("remote.git"));shim(&r,"ls-tree");let child=r.start();wait_failed(&r);
 until(||fail_times(&r).len()>=n);
 assert_eq!(r.count("SELECT count(*) FROM imports"),1);
 from.git(&["push","-q","origin",&format!("HEAD:refs/squeal/{}",b["header"]["commit"].as_str().unwrap())]);
 until(||r.count("SELECT count(*) FROM imports")>=2);
 assert_eq!(r.status(&[],0)["testFileCounts"]["unknown"],1);
 let exact=b["header"]["commit"].as_str().unwrap();
 let trees=||fs::read_to_string(r.home.join("trees")).unwrap_or_default().lines().map(|l|{let v:Vec<_>=l.split_whitespace().collect();(v[0].parse::<f64>().unwrap(),if v[1]==a {"A"}else if v[1]==exact {"B"}else {"?"},v[2]=="y")}).collect::<Vec<_>>();
 if back {
  let track=output(&r,&["symbolic-ref","refs/remotes/origin/HEAD"]);
  output(&r,&["update-ref",&track,&a]);
  until(|| trees().iter().rev().take_while(|x|x.1=="A").count()>=2 && trees().last().unwrap().1=="A");
 }
 healthy(&r);within(30,||r.status(&[],0)["testFileCounts"]["current"]==1);assert_eq!(r.count(RUNS),0);
 let v=trees();let k=v.len();let delta=v[k-1].0-v[k-2].0;
 let events:Vec<_>=v.iter().map(|(at,label,fail)|(at-v[0].0,*label,*fail)).collect();
 eprintln!("SWITCH n={n} back={back} log={events:.2?} lastgap={delta:.2} total={}",calls(&r).lines().count());
 assert!(v[..k-1].iter().all(|x|x.2) && !v[k-1].2);
 if back {
  let pos=v.iter().position(|x|x.1=="B").unwrap();
  assert!(v[..pos].iter().all(|x|x.1=="A") && v[pos+1..].iter().all(|x|x.1=="A"));
  assert!(v[pos+1..].windows(2).all(|p|p[1].0-p[0].0>=1.96));
  assert!(calls(&r).lines().count()<180);
 }else{
  assert_eq!(k,n+2);assert!(v[..n].iter().all(|x|x.1=="A") && v[n..].iter().all(|x|x.1=="B"));
 }
 close(&r,child);
 if !back {assert!((1.95..3.25).contains(&delta),"N1_INHERITED n={n} gap={delta:.2}");}
}
#[test] fn switch_tree_one(){change(1,false)}
#[test] fn switch_tree_three(){change(3,false)}
#[test] fn aba(){change(1,true)}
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

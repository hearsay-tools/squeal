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
 until(||!fail_times(&r).is_empty());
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
 let f:Vec<_>=times.iter().take(6).map(|x|x-times[0]).collect();
 eprintln!("RESULT {cmd} repair={recovery} calls={n} failed={} cpu={used:.2} first_gaps={f:.2?} wait_ms={waited} current_s={t:.2}",times.len());
 r.stop();assert!(child.wait().unwrap().success());
}
#[test]
#[ignore]
fn placeholder(){}
#[test]
fn persistent(){thread::scope(|s|for cmd in ["rev-list","fetch","ls-tree","all","late"] {s.spawn(move||case(cmd,0));});}
#[test]
fn recovery(){thread::scope(|s|for cmd in ["rev-list","fetch","ls-tree"] {for secs in [10,45,180]{s.spawn(move||case(cmd,secs));}});}

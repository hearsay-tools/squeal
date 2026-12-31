mod idle_review {
use super::*;
use super::linked_folders::{npm,package,write};
use std::path::Path;
fn cmd(c:&mut Command){let o=c.output().unwrap();assert!(o.status.success(),"{c:?} {o:?}");}
fn g(dir:&Path,a:&[&str]){cmd(Command::new("/usr/bin/git").current_dir(dir).env_clear().args(["-c","protocol.file.allow=always","-c","user.email=t@example.org","-c","user.name=t"]).args(a))}
fn commit(dir:&Path){g(dir,&["add","."]);g(dir,&["commit","-qm","snapshot"]);}
fn drive(e:&mut WorktreeEngine,now:u64)->usize{wall(e,now,1000)}
fn wall(e:&mut WorktreeEngine,now:u64,delta:i64)->usize{
 let mut looks=0;
 until(||{
  e.step(now,now as i64+delta).unwrap();
  if let Some((token,w))=e.pending(){
   if matches!(w,Write::Revision(_)){looks+=1;}
   e.ack(token).unwrap();return false
  }
  let c=e.control();c.ready && !c.running
 }); looks
}
fn state(e:&WorktreeEngine)->String{
 let s=e.status(); let Some(f)=s.files.first() else{return "absent".into()};
 if !f.current {return "not-current".into()}
 format!("{:?}",f.known.as_ref().unwrap().states[0].outcome)
}
struct Unmount(PathBuf);
impl Drop for Unmount{fn drop(&mut self){cmd(Command::new("sudo").args(["-n","umount"]).arg(&self.0))}}
fn mount(src:&Path,dest:&Path,kind:&str)->Unmount{
 let mut c=Command::new("sudo");c.args(["-n","mount"]);
 if kind=="bind"{c.arg("--bind").arg(src);}else{c.args(["-t","tmpfs","-o","size=1m,mode=1777","tmpfs"]);}
 cmd(c.arg(dest));Unmount(dest.to_owned())
}
#[test]
fn mounts(){
 let which=std::env::var("CASE").unwrap();let case=which.as_str();
 let t=Scratch::new(case);let repo=t.0.join("repo");let src=t.0.join("source");let other=t.0.join("other");
 let orig="export default 1;";let changed="export default 222;";
 write(&repo.join("src/v.mjs"),orig);write(&repo.join("trigger/stays"),"same");write(&other.join("v.mjs"),changed);write(&t.0.join("trigger/stays"),"same");
 t.write("a.test.mjs","import test from 'node:test';import n from './src/v.mjs';test('read',()=>{if(n!==1)throw Error('wrong input '+n)})");
 commit(&repo);fs::rename(&repo,&src).unwrap();g(&t.0,&["clone","--no-local","-q","source","repo"]);
 let mut e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();let _=result(&mut e,0);drive(&mut e,0);assert_eq!(state(&e),"Pass");
 let mut now=0;let idle=|e:&mut WorktreeEngine,now:&mut u64,n|{let mut scans=vec![];for i in 1..=n{*now+=30000;if drive(e,*now)>0{scans.push(i);}}println!("IDLE ticks={scans:?} state={} limit={:?} loss={:?}",state(e),e.watch_limit(),e.control().last_loss);scans};
 let pre=idle(&mut e,&mut now,15);assert_eq!(pre,[1,3,7,15]);
 let compare=|e:&mut WorktreeEngine,now:&mut u64,desc:&str|{
  let raw=Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).arg("a.test.mjs").current_dir(&repo).output().unwrap();
  let text=String::from_utf8_lossy(&raw.stdout).to_string()+&String::from_utf8_lossy(&raw.stderr);let want=if raw.status.success(){"Pass"}else{assert!(text.contains("wrong input 222"),"{text}");"Fail"};
  println!("DIRECT {case} {desc} {want} reason={:?}",text.lines().find(|l|l.contains("wrong input")));
  let key=e.status().files[0].key.clone();let mut first=None;
  for ms in [0,25,100,500,30000,60000,90000,120000,150000,180000,210000,240000,270000,300000]{
   let looks=drive(e,*now+ms);let got=state(e);let same=e.status().files[0].key==key;
   println!("SAMPLE {case} {desc} +{ms} looks={looks} current={got} key_same={same} revision={} loss={:?}",e.status().revision,e.control().last_loss);
   if got==want{first.get_or_insert(ms);} if ms>=30000 && got==want{*now+=ms;break;}
  }
  println!("RESULT {case} {desc} match_ms={first:?}");assert!(first.is_some_and(|n|n<=30000));
 };
 match case{
 "bind"|"file"=>{
  let (from,to)=if case=="file"{(other.join("v.mjs"),repo.join("src/v.mjs"))}else{(other.clone(),repo.join("src"))};
  let m=mount(&from,&to,"bind");compare(&mut e,&mut now,"mount");
  let v=idle(&mut e,&mut now,15);if case=="file"{assert_eq!(v.len(),15);}
  write(&other.join("v.mjs"),orig);compare(&mut e,&mut now,"write-source");
  write(&other.join("v.mjs"),changed);compare(&mut e,&mut now,"write-again");
  idle(&mut e,&mut now,25);drop(m);compare(&mut e,&mut now,"unmount");
  idle(&mut e,&mut now,15);t.write("src/v.mjs",changed);compare(&mut e,&mut now,"after");
 },
 "between"=>{
  let m=mount(&other,&repo.join("src"),"bind");assert_eq!(fs::read_to_string(repo.join("src/v.mjs")).unwrap(),changed);drop(m);
  assert_eq!(fs::read_to_string(repo.join("src/v.mjs")).unwrap(),orig);let n=idle(&mut e,&mut now,1);assert!(n.is_empty());
  t.write("src/v.mjs",changed);compare(&mut e,&mut now,"after-transient");
 },
 "beside"=>{
  let dir=t.0.join("repo-neighbour");fs::create_dir(&dir).unwrap();let mut scans=vec![];
  for round in 0..30{let m=mount(&other,&dir,"bind");now+=30000;if drive(&mut e,now)>0{scans.push(2*round+1);}drop(m);now+=30000;if drive(&mut e,now)>0{scans.push(2*round+2);}}
  println!("CHURN scans={scans:?} loss={:?} state={}",e.control().last_loss,state(&e));assert_eq!(scans,[10,20,30,40,50,60]);assert!(e.control().last_loss.is_none());
  let mut mounted=vec![];for i in 0..300{let folder=t.0.join(format!("beside-{i}"));fs::create_dir(&folder).unwrap();mounted.push(mount(&other,&folder,"bind"));}
  let yes=idle(&mut e,&mut now,10);assert_eq!(yes,[10]);
  cmd_for_cost(&repo);drop(mounted);
 },
 "during"|"fleeting"=>{
  let marker=t.0.join("arm");fs::write(&marker,case).unwrap();let m=mount(&t.0.join("trigger"),&repo.join("trigger"),"bind");
  if case=="during"{
   now+=30000;let looks=drive(&mut e,now);println!("REARM looks={looks} current={} loss={:?}",state(&e),e.control().last_loss);assert_eq!(state(&e),"Fail");assert!(!marker.exists());let m2=Unmount(repo.join("src"));
   idle(&mut e,&mut now,25);write(&other.join("v.mjs"),orig);compare(&mut e,&mut now,"after-rearm");drop(m2);
  }else{
   let _=idle(&mut e,&mut now,1);assert!(!marker.exists());assert_eq!(fs::read_to_string(repo.join("src/v.mjs")).unwrap(),orig);assert_eq!(state(&e),"Pass");
   idle(&mut e,&mut now,25);t.write("src/v.mjs",changed);compare(&mut e,&mut now,"after-rearm");
  }drop(m);
 },_=>panic!()}
 e.shutdown().unwrap();
}
fn cmd_for_cost(repo:&Path){let bin=std::env::temp_dir().join("bins/cost");assert!(Command::new(bin).arg(repo).status().unwrap().success());}
}

//! Branch-only R2: identify the old held flight and fence each edit clock.
use super::*;
use super::busy::{self, now};

fn tick(e:&mut WorktreeEngine){pump(e,now());assert!(e.control().problem.is_none(),"{:?}",e.status());}
fn wait(e:&mut WorktreeEngine, seconds:u64, mut done:impl FnMut(&WorktreeEngine)->bool)->bool{
 let at=Instant::now();while !done(e){tick(e);if at.elapsed().as_secs()>=seconds{return false}std::thread::sleep(Duration::from_millis(4));}true
}
fn git(t:&Scratch,args:&[&str]){crate::scratch::git(t,args)}
fn commit(t:&Scratch){git(t,&["add","-A"]);git(t,&["-c","user.name=test","-c","user.email=test@example.com","commit","-qm","fixture"]);}
fn reg(t:&Scratch)->Registration{
 let mut reg=t.reg();let bundle=squeal_json::Value::from(reg.cli.to_str().unwrap());let prefix=squeal_json::Value::from(squeal_wire::MARKER);
 reg.cli=t.0.join("wrap.mjs");
 fs::write(&reg.cli,format!(r#"const bundle={bundle},prefix={prefix};
import {{existsSync,writeFileSync}} from 'node:fs';
const write=process.stdout.write.bind(process.stdout);
process.stdout.write=(chunk,...rest)=>{{const line=String(chunk);
if(line.startsWith(prefix)&&JSON.parse(line.slice(prefix.length)).r?.completedFiles&&existsSync('../held-end')){{
writeFileSync('../frame-held','');const timer=setInterval(()=>{{if(existsSync('../held-end'))return;clearInterval(timer);write(chunk);}},5);return true;}}
return write(chunk,...rest);}};await import(bundle);"#)).unwrap();
 reg.whole_listing=2;reg.long_listing=0;reg
}
fn current(e:&WorktreeEngine,path:&str)->bool{e.status().files.iter().any(|f|f.file.path==path&&f.current)}

#[test]
#[ignore="R2 review, GitHub only"]
fn identified_late_cut(){
 let side=std::env::var("SIDE").unwrap();let round:usize=std::env::var("ROUND").unwrap().parse().unwrap();
 let mode:usize=std::env::var("CASE").unwrap().parse().unwrap();
 let hold_ms=if round%2==0{3000}else{6000};
 let t=Scratch::new(&format!("r2-late-{mode}-{round}"));
 let mut e=busy::busy_with(&t,reg(&t),r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
 // The first pass has not run yet; all sixty files are in the initial listing.
 for i in 0..57{t.write(&format!("extra{i:02}.test.mjs"),"import {it} from 'vitest';it('extra',()=>{});");}
 if mode==5{
  git(&t,&["switch","-c","original"]);commit(&t);git(&t,&["switch","-c","broken"]);
  t.write("other.test.mjs","import {it} from 'vitest';it('broken',()=>{throw Error('branch')});");commit(&t);git(&t,&["switch","original"]);
 }
 assert!(wait(&mut e,25,|e|e.control().ready));
 let files:Vec<_>=e.status().files.into_iter().map(|f|f.file).collect();assert_eq!(files.len(),60);
 e.request_backlog(&files).unwrap();assert!(wait(&mut e,25,|_|t.0.join("entered").exists()));
 let flight=e.active_tier().unwrap().id;
 let before=e.control().revision;t.write("notes.txt","list beside background");
 assert!(wait(&mut e,20,|e|e.control().ready&&e.control().revision>before));
 assert!(e.control().executing&&e.active_tiers().any(|f|f.id==flight));
 fs::write(t.0.join("held-end"),"").unwrap();
 let rev=e.control().revision;let at=Instant::now();t.write("leaf.mjs","export default 2;");
 let mut secondary=mode==0||mode==6;let mut secondary_rev=None;let mut secondary_at=None;
 let mut first_ms=None;let mut second_ms=None;let mut asserted=false;let mut released=false;let mut partial=false;let mut stopped=false;let mut stopissued=false;let mut restarted=false;
 loop{
  tick(&mut e);let ms=at.elapsed().as_millis() as u64;partial|=e.partial_inventory();
  if !asserted&&ms>=2000{
   assert!(e.active_tiers().any(|f|f.id==flight),"the original flight ended before two seconds");
   assert!(e.control().executing&&t.0.join("held-end").exists()&&t.0.join("frame-held").exists(),"no held completion at two seconds");
   asserted=true;
  }
  if !secondary&&ms>=2500{
   secondary_rev=Some(e.control().revision);secondary_at=Some(ms);
   match mode{
    1=>t.write("leaf.mjs","export default 1; // second save"),
    2=>t.write("other.test.mjs","import {it} from 'vitest';it('second',()=>{throw Error('second')});"),
    3=>fs::remove_file(t.0.join("repo/leaf.test.mjs")).unwrap(),
    4=>fs::rename(t.0.join("repo/leaf.test.mjs"),t.0.join("repo/renamed.test.mjs")).unwrap(),
    5=>git(&t,&["switch","-f","broken"]),_=>unreachable!()
   };secondary=true;
  }
  if mode==6&&!stopissued&&ms>=2500{e.stop_runs().unwrap();stopped=true;stopissued=true;}
  if !released&&ms>=hold_ms{
   fs::remove_file(t.0.join("held-end")).unwrap();fs::remove_file(t.0.join("gate")).unwrap();released=true;
  }
  let view=e.status();
  if first_ms.is_none()&&(view.revision>rev||restarted)&&current(&e,"leaf.test.mjs"){
   let fail=view.files.iter().find(|f|f.file.path=="leaf.test.mjs").and_then(|f|f.known.as_ref()).is_some_and(|k|k.states.iter().any(|s|s.outcome==Outcome::Fail));
   if fail{first_ms=Some(ms);}
  }
  if let Some(r)=secondary_rev{if second_ms.is_none()&&view.revision>r&&e.control().ready{
   let good=match mode{1=>current(&e,"leaf.test.mjs"),2|5=>current(&e,"other.test.mjs"),3=>!view.files.iter().any(|f|f.file.path=="leaf.test.mjs"),4=>current(&e,"renamed.test.mjs"),_=>false};
   if good{second_ms=Some(ms-secondary_at.unwrap());}
  }}
  if released&&stopped&&!e.has_unsaved_runs(){
   e.shutdown().unwrap();e=WorktreeEngine::start(reg(&t),Seed::default(),0).unwrap();stopped=false;restarted=true;
  }
  if released&&secondary&&e.control().ready&&!e.control().running&&!e.partial_inventory()&&e.status().files.iter().all(|f|f.current){break;}
  e.commit_moment();
  assert!(ms<45000,"unfinished side={side} mode={mode} round={round} {:?}",e.control());
  std::thread::sleep(Duration::from_millis(4));
 }
 let status=e.status();let elapsed=at.elapsed().as_millis();e.shutdown().unwrap();
 let node=std::env::var("SQUEAL_NODE").unwrap();let cli=concat!(env!("CARGO_MANIFEST_DIR"),"/../../../node_modules/vitest/vitest.mjs");
 let plain=Command::new(node).args([cli,"run","--reporter=json","--outputFile=../plain.json"]).current_dir(t.0.join("repo")).output().unwrap();
 let v=squeal_json::parse(&fs::read_to_string(t.0.join("plain.json")).unwrap()).unwrap();let mut mismatches=Vec::new();
 for r in v["testResults"].as_array().unwrap(){let name=std::path::Path::new(r["name"].as_str().unwrap()).file_name().unwrap().to_str().unwrap();let pass=r["status"].as_str()==Some("passed");let got=status.files.iter().find(|f|f.file.path==name).and_then(|f|f.known.as_ref()).map(|k|k.states.iter().all(|s|s.outcome==Outcome::Pass));if got!=Some(pass){mismatches.push(format!("{name}:{pass}:{got:?}"));}}
 println!("R2_LATE side={side} round={round} case={mode} hold_ms={hold_ms} original_active_at_2s={asserted} first_ms={first_ms:?} second_ms={second_ms:?} drain_ms={elapsed} partial={partial} files={} plain_exit={:?} mismatches={mismatches:?}",status.files.len(),plain.status.code());
 assert!(mismatches.is_empty());
}

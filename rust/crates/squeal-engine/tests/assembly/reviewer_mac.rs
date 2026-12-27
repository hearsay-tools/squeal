//! Independent randomized directory-input review. Plain runner output is the oracle.
use super::*;
use std::os::unix::fs::symlink;
const LOOK: &str = r#"import fs from 'node:fs';import{createHash}from'node:crypto';
export function look(){const names=fs.readdirSync('sub/data').sort();return createHash('sha256').update(JSON.stringify(names.map(n=>[n,fs.readFileSync('sub/data/'+n,'utf8')]))).digest('hex').slice(0,20)}"#;
fn git(root:&std::path::Path,args:&[&str]) {
 let s=Command::new("git").current_dir(root).args(["-c","user.name=review","-c","user.email=review@example.invalid","-c","protocol.file.allow=always"]).args(args).status().unwrap();assert!(s.success(),"{args:?}");
}
fn fixture(name:&str)->Scratch {
 let parent=std::env::var_os("REVIEW_FIXTURE_ROOT").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
 let root=parent.join(format!("squeal-review-{}-{name}",std::process::id()));fs::create_dir(&root).unwrap();
 let t=Scratch(root.canonicalize().unwrap());fs::write(t.0.join("case-check"),"1").unwrap();eprintln!("REVIEW filesystem case-sensitive={}",!t.0.join("CASE-CHECK").exists());fs::remove_file(t.0.join("case-check")).unwrap();fs::create_dir(t.0.join("tmp")).unwrap();fs::create_dir(t.0.join("repo")).unwrap();git(&t.0.join("repo"),&["init","-q"]);t
}
fn random(r:&mut u64,n:usize)->usize{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;(*r as usize)%n}
fn scenario(vitest:bool,kind:&str){
 let rounds=std::env::var("REVIEW_ROUNDS").unwrap_or("60".into()).parse::<usize>().unwrap();
 let mut rng=0x5ef7ae37u64;let t=fixture(&format!("{vitest}-{kind}"));let repo=t.0.join("repo");
 t.write("package.json",r#"{"type":"module"}"#);t.write(".gitignore","node_modules/\n");
 t.write("squeal.config.json",if vitest {r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"complexity":{"enabled":false}}"#}else{r#"{"inputs":["sub/data/**"],"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"complexity":{"enabled":false}}"#});
 let modules=PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"),"/../../../node_modules"));
 if vitest{symlink(fs::canonicalize(modules).unwrap(),repo.join("node_modules")).unwrap();t.write("vitest.config.mjs","export default {test:{include:['*.test.mjs'],fileParallelism:false,maxWorkers:1}};");}
 let sub=repo.join("sub");
 if kind=="nested"{fs::create_dir(&sub).unwrap();git(&sub,&["init","-q"]);}else{
  let lib=t.0.join("library");fs::create_dir(&lib).unwrap();git(&lib,&["init","-q"]);fs::write(lib.join("kept"),"1").unwrap();git(&lib,&["add","."]);git(&lib,&["commit","-qm","seed"]);
  match kind{
   "submodule"=>git(&repo,&["submodule","add","-q",lib.to_str().unwrap(),"sub"]),
   "worktree"=>git(&lib,&["worktree","add","-q","--detach",sub.to_str().unwrap()]),
   "link"=>symlink(&lib,&sub).unwrap(),_=>panic!("kind")
  }
 }
 fs::create_dir(sub.join("data")).unwrap();for i in 0..8{fs::write(sub.join(format!("data/start{i}.txt")),format!("value{i}")).unwrap();}
 t.write("look.mjs",LOOK);
 let from=if vitest{"vitest"}else{"node:test"};
 let body=if vitest{"const value=look();test('snapshot:'+value,()=>{});"}else{"test('looks',async t=>{await t.test('snapshot:'+look(),()=>{})});"};
 t.write("a.test.mjs",&format!("import{{test}}from'{from}';import{{look}}from'./look.mjs';{body}"));
 if kind=="nested"{git(&sub,&["add","."]);git(&sub,&["commit","-qm","nested fixture"]);}
 git(&repo,&["add","."]);git(&repo,&["commit","-qm","fixture"]);
 let mut e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();let clock=Instant::now();let now=||clock.elapsed().as_millis()as u64;
 let node=PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());let mut judged=0;
 for round in 0..=rounds{
  let action=if round==0{4}else{(round-1)%4};let data=sub.join("data");let mut files:Vec<_>=fs::read_dir(&data).unwrap().map(|x|x.unwrap().path()).collect();files.sort();let chosen=files[random(&mut rng,files.len())].clone();
  let new=data.join(format!("item-{round}-{}.txt",random(&mut rng,10000)));
  match action{0=>fs::write(new,format!("new{round}")).unwrap(),1=>fs::write(chosen,format!("changed{round}" )).unwrap(),2=>fs::rename(chosen,new).unwrap(),3=>fs::remove_file(chosen).unwrap(),_=>()}
  // Only watch events, never reconcile or confirm_inputs: neither may rescue a missed hint.
  let began=Instant::now();let by=began+Duration::from_secs(60);let mut noticed=round==0;let mut expected=None;
  loop{
   pump(&mut e,now());let s=e.status();assert!(s.problem.is_none(),"{s:?}");
   if !noticed && s.files.iter().any(|f| f.file.path=="a.test.mjs" && !f.current){noticed=true;eprintln!("REVIEW notice round={round} {kind} in {:?}",began.elapsed());}
   assert!(noticed || began.elapsed()<Duration::from_secs(8),"watch did not withdraw round{round}: {s:?}");
   if s.ready&&!s.running&&e.pending().is_none(){
    if expected.is_none(){
     let mut c=Command::new(&node);if vitest{c.args(["node_modules/vitest/vitest.mjs","run","--reporter=verbose"]);}else{c.args(["--test","--test-reporter=tap","a.test.mjs"]);}
     let out=c.current_dir(&repo).env("TMPDIR",t.0.join("tmp")).output().unwrap();assert!(out.status.success(),"{out:?}");
     let text=String::from_utf8_lossy(&out.stdout);let at=text.find("snapshot:").expect("plain runner has snapshot");let hash:String=text[at+9..].chars().take_while(|c|c.is_ascii_hexdigit()).collect();assert_eq!(hash.len(),20,"{text}");expected=Some(hash);
    }
    let want=format!("snapshot:{}",expected.as_ref().unwrap());
    if let Some(f)=s.files.iter().find(|f|f.file.path=="a.test.mjs"){
     if f.current&&f.known.as_ref().is_some_and(|k|format!("{:?}",k.states).contains(&want)){judged+=1;break;}
    }
   }
   assert!(Instant::now()<by,"round{round} {kind} vitest={vitest} action{action} expected{expected:?} status{s:?}");std::thread::sleep(Duration::from_millis(5));
  }
  eprintln!("REVIEW round={round} topology={kind} vitest={vitest} fingerprint={}",expected.unwrap());
 }
 assert_eq!(judged,rounds+1);e.shutdown().unwrap();eprintln!("REVIEW PASSED {rounds} random rounds {kind} vitest={vitest}, plain runner judged {judged} results");
}
#[test]#[ignore="independent review, paired environment"]fn required_node_nested(){scenario(false,"nested")}
#[test]#[ignore="independent review, paired environment"]fn required_node_submodule(){scenario(false,"submodule")}
#[test]#[ignore="independent review, paired environment"]fn required_vitest_nested(){scenario(true,"nested")}
#[test]#[ignore="independent review, paired environment"]fn required_vitest_submodule(){scenario(true,"submodule")}
#[test]#[ignore="independent review, paired environment"]fn additional_node_worktree(){scenario(false,"worktree")}
#[test]#[ignore="independent review, paired environment"]fn additional_vitest_worktree(){scenario(true,"worktree")}
#[test]#[ignore="independent review, paired environment"]fn additional_node_link(){scenario(false,"link")}
#[test]#[ignore="independent review, paired environment"]fn additional_vitest_link(){scenario(true,"link")}
fn node_module_rounds(kind:&str){
 let rounds=std::env::var("REVIEW_ROUNDS").unwrap_or("60".into()).parse::<usize>().unwrap();
 let t=fixture(&format!("module-{kind}"));let repo=t.0.join("repo");let sub=repo.join("sub");
 t.write("package.json",r#"{"type":"module"}"#);
 t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
 if kind=="nested"{fs::create_dir(&sub).unwrap();git(&sub,&["init","-q"]);}else{
  let lib=t.0.join("lib");fs::create_dir(&lib).unwrap();git(&lib,&["init","-q"]);fs::write(lib.join("kept"),"1").unwrap();git(&lib,&["add","."]);git(&lib,&["commit","-qm","seed"]);git(&repo,&["submodule","add","-q",lib.to_str().unwrap(),"sub"]);
 }
 let value=sub.join("value.mjs");fs::write(&value,"export default '00000000000000000000'").unwrap();
 t.write("a.test.mjs","import test from 'node:test';import n from './sub/value.mjs';test('snapshot:'+n,()=>{});");
 if kind=="nested"{git(&sub,&["add","."]);git(&sub,&["commit","-qm","seed"]);}
 git(&repo,&["add","."]);git(&repo,&["commit","-qm","seed"]);
 let mut e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();let clock=Instant::now();let now=||clock.elapsed().as_millis()as u64;
 let node=PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());let mut rng=0x5ef7ae37;let mut moved=None;let mut judged=0;
 for round in 0..=rounds{
  let action=if round==0{4}else{(round-1)%4};let hash=format!("{:020x}",random(&mut rng,usize::MAX));
  match action{0|1=>fs::write(&value,format!("export default '{hash}'")).unwrap(),2=>{let to=sub.join(format!("moved-{}.mjs",random(&mut rng,100000)));fs::rename(&value,&to).unwrap();moved=Some(to)},3=>fs::remove_file(moved.take().unwrap()).unwrap(),_=>()}
  let out=Command::new(&node).args(["--test","--test-reporter=tap","a.test.mjs"]).current_dir(&repo).output().unwrap();let plain=String::from_utf8_lossy(&out.stdout);
  let expected=if out.status.success(){let at=plain.find("snapshot:").expect("oracle snapshot");Some(plain[at+9..].chars().take_while(|c|c.is_ascii_hexdigit()).collect::<String>())}else{assert!(plain.contains("ERR_MODULE_NOT_FOUND"),"{plain}");None};
  let end=Instant::now()+Duration::from_secs(8);
  loop{pump(&mut e,now());let s=e.status();assert!(s.problem.is_none(),"{s:?}");
   if !noticed && s.files.iter().any(|f| f.file.path=="a.test.mjs" && !f.current){noticed=true;eprintln!("REVIEW notice round={round} {kind} in {:?}",began.elapsed());}
   assert!(noticed || began.elapsed()<Duration::from_secs(8),"watch did not withdraw round{round}: {s:?}");
   if s.ready&&e.pending().is_none(){if let Some(f)=s.files.iter().find(|f|f.file.path=="a.test.mjs"){
    let good=match &expected{Some(hash)=>f.current&&f.known.as_ref().is_some_and(|k|format!("{:?}",k.states).contains(&format!("snapshot:{hash}"))),None=>!f.current||f.known.as_ref().is_some_and(|k|k.states.iter().any(|v|v.outcome==Outcome::Fail))};if good{judged+=1;break}
   }}assert!(Instant::now()<end,"module {kind} round{round} expected{expected:?} {s:?}");std::thread::sleep(Duration::from_millis(5));}
  eprintln!("REVIEW MODULE round={round} {kind} action={action} plain_pass={}",out.status.success());
 }
 e.shutdown().unwrap();assert_eq!(judged,rounds+1);eprintln!("REVIEW MODULE PASSED {rounds} random mutations {kind}; {judged} plain runner judgements");
}
#[test]#[ignore="independent module oracle"]fn module_node_nested(){node_module_rounds("nested")}
#[test]#[ignore="independent module oracle"]fn module_node_submodule(){node_module_rounds("submodule")}

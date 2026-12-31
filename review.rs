mod idle_review {
use super::*;
use super::linked_folders::{npm,package,write};
use std::path::Path;
fn cmd(c:&mut Command){let o=c.output().unwrap();assert!(o.status.success(),"{c:?} {o:?}");}
fn g(dir:&Path,a:&[&str]){cmd(Command::new("/usr/bin/git").current_dir(dir).env_clear().args(["-c","protocol.file.allow=always","-c","user.email=t@example.org","-c","user.name=t"]).args(a))}
fn commit(dir:&Path){g(dir,&["add","."]);g(dir,&["commit","-qm","snapshot"]);}
fn drive(e:&mut WorktreeEngine,now:u64)->usize{
 let mut looks=0;
 until(||{
  e.step(now,now as i64+1000).unwrap();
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
fn paired(){
 let which=std::env::var("CASE").unwrap();let case=which.as_str();
 let t=Scratch::new(case);let repo=t.0.join("repo");let src=t.0.join("source");
 let orig="export default 1;";let changed="export default 222;";
 let mut mounts=vec![];
 let mut input="./src/v.mjs";
 let mut predicate=None;
 let git_head="!fs.readFileSync('.git/HEAD','utf8').includes('changed')";
 write(&repo.join("src/v.mjs"),orig);
 t.write(".gitignore","cache/\nnode_modules/\n");
 match case{
  "package"|"nested"=>{input="dep";let dep=t.0.join("dep");package(&dep,"dep",if case=="package"{orig}else{"export {default} from 'used';"});if case=="nested"{package(&t.0.join("used"),"used",orig);npm(&dep,"used");}},
  "outside"=>{write(&t.0.join("outside.txt"),"yes");predicate=Some("fs.readFileSync('../outside.txt','utf8')==='yes'");},
  "ignored"=>predicate=Some("fs.readFileSync('cache/x','utf8')==='yes'"),
  "listed"=>predicate=Some("!fs.readdirSync('cache').includes('new')"),
  "newdir"|"cross"|"rename"|"limit"=>predicate=Some("!fs.existsSync('src/sub/bad')"),
  "checkout"=>predicate=Some(git_head),
  "worktree"=>predicate=Some("!fs.readFileSync(new URL(fs.readFileSync('.git','utf8').trim().slice(8)+'/HEAD','file:///'),'utf8').includes('changed')"),
  "gitignore"=>{t.write("src/.gitignore","# before\n");predicate=Some("!fs.readFileSync('src/.gitignore','utf8').includes('item')");},
  "exclude"=>predicate=Some("!fs.readFileSync('.git/info/exclude','utf8').includes('src/item')"),
  "submodule"=>{let lib=t.0.join("lib");write(&lib.join("x.mjs"),orig);g(&lib,&["init","-q"]);commit(&lib);g(&repo,&["submodule","add","-q",lib.to_str().unwrap(),"sub"]);input="./sub/x.mjs";},
  "bind"=>{},_=>panic!("unknown")
 }
 let test=if let Some(pred)=predicate{format!("import test from 'node:test';import fs from 'node:fs';test('read',()=>{{if(!({pred}))throw Error('wrong input')}})")}else{format!("import test from 'node:test';import n from '{input}';test('read',()=>{{if(n!==1)throw Error('wrong input '+n)}})")};
 t.write("a.test.mjs",&test);commit(&repo);fs::rename(&repo,&src).unwrap();g(&t.0,&["clone","--no-local","-q","source","repo"]);
 match case{
  "package"|"nested"=>npm(&repo,"dep"),
  "ignored"|"listed"=>write(&repo.join("cache/x"),"yes"),
  "gitignore"|"exclude"=>t.write("src/item","hello"),
  "rename"=>fs::create_dir(repo.join("src/sub")).unwrap(),
  "cross"=>{let disk=t.0.join("disk");fs::create_dir(&disk).unwrap();mounts.push(mount(&disk,&disk,"tmpfs"));write(&disk.join("sub/bad"),"no");},
  "worktree"=>{fs::rename(&repo,t.0.join("main")).unwrap();g(&t.0.join("main"),&["worktree","add","-q","-b","linked",repo.to_str().unwrap()]);},
  "submodule"=>g(&repo,&["submodule","update","--init","-q"]),_=>{}
 }
 let mut e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();
 let _=result(&mut e,0);drive(&mut e,0);println!("START {case} {}",state(&e));assert_eq!(state(&e),"Pass");
 std::thread::sleep(Duration::from_millis(150));
 let scans:Vec<_>=(1..=15).filter(|i|drive(&mut e,i*30000)>0).collect();
 println!("IDLE {case} scans={scans:?} limit={:?} state={} revision={}",e.watch_limit(),state(&e),e.status().revision);assert_eq!(state(&e),"Pass");
 let old=e.status().files[0].key.clone();
 match case{
  "bind"=>{let other=t.0.join("other");write(&other.join("v.mjs"),changed);mounts.push(mount(&other,&repo.join("src"),"bind"));println!("MOUNT readable={:?}",fs::read_to_string(repo.join("src/v.mjs")));},
  "package"=>write(&t.0.join("dep/index.js"),changed),"nested"=>write(&t.0.join("used/index.js"),changed),
  "outside"=>write(&t.0.join("outside.txt"),"no"),"ignored"=>t.write("cache/x","no"),"listed"=>t.write("cache/new","no"),
  "newdir"=>write(&repo.join("src/sub/bad"),"no"),
  "limit"=>{for i in 0..50{fs::create_dir(repo.join(format!("src/d{i}"))).unwrap();}write(&repo.join("src/sub/bad"),"no");},
  "cross"=>cmd(Command::new("mv").arg(t.0.join("disk/sub")).arg(repo.join("src/sub"))),
  "rename"=>{write(&t.0.join("sub/bad"),"no");fs::rename(t.0.join("sub"),repo.join("src/sub")).unwrap();},
  "checkout"|"worktree"=>g(&repo,&["checkout","-qb","changed"]),
  "submodule"=>{t.write("sub/x.mjs",changed);commit(&repo.join("sub"));},
  "gitignore"=>t.write("src/.gitignore","item\n"),"exclude"=>t.write(".git/info/exclude","src/item\n"),_=>unreachable!()
 }
 let raw=Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).arg("a.test.mjs").current_dir(&repo).output().unwrap();
 let text=String::from_utf8_lossy(&raw.stdout).to_string()+&String::from_utf8_lossy(&raw.stderr);
 println!("DIRECT {case} code={:?} reason={:?}",raw.status.code(),text.lines().find(|l|l.contains("wrong input")));
 assert!(!raw.status.success() && text.contains("wrong input"),"{text}");
 let mut first=None;
 for ms in [0,25,100,125,500,1000,30000,60000,90000,120000,150000,180000,210000,240000,270000,300000,330000]{
  let looks=drive(&mut e,450000+ms);let st=state(&e);let s=e.status();let same=s.files.first().is_some_and(|f| f.key==old);
  println!("SAMPLE {case} +{ms} looks={looks} current={st} key_same={same} revision={} limit={:?}",s.revision,e.watch_limit());
  if st!="Pass" || !same {first.get_or_insert(ms);}
  if ms>=30000 && st=="Fail" {break;}
 }
 println!("END {case} old_pass_first_gone_ms={first:?} current={}",state(&e));e.shutdown().unwrap();drop(mounts);
}
}

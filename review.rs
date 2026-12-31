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
fn paired(){
 let which=std::env::var("CASE").unwrap();let case=which.as_str();
 let t=Scratch::new(case);let repo=t.0.join("repo");let src=t.0.join("source");
 let orig="export default 1;";let changed="export default 222;";
 let mut mounts=vec![];
 let mut input="./src/v.mjs";
 let mut predicate=None;
 let git_head="!fs.readFileSync('.git/HEAD','utf8').includes('changed')";
 write(&repo.join("src/v.mjs"),orig);
 t.write(".gitignore","listed/\ncache/\nnode_modules/\n");
 match case{
  "package"|"nested"=>{input="dep";let dep=t.0.join("dep");package(&dep,"dep",if case=="package"{orig}else{"export {default} from 'used';"});if case=="nested"{package(&t.0.join("used"),"used",orig);npm(&dep,"used");}},
  "preload"=>{let boot=t.0.join("boot.cjs");write(&boot,"globalThis.setting=1;");let conf=fs::read_to_string(repo.join("squeal.config.json")).unwrap().replace("\"name\":",&format!("\"argv\":[\"--require\",\"{}\"],\"name\":",boot.display()));t.write("squeal.config.json",&conf);predicate=Some("fs.readFileSync('../boot.cjs','utf8').includes('setting=1;')");},
  "outside"=>{write(&t.0.join("outside.txt"),"yes");predicate=Some("fs.readFileSync('../outside.txt','utf8')==='yes'");},
  "ignored"=>predicate=Some("fs.readFileSync('cache/x','utf8')==='yes'"),
  "listed"=>predicate=Some("!fs.readdirSync('cache').includes('new')"),
  "newdir"|"cross"|"rename"|"limit"=>predicate=Some("!fs.existsSync('src/sub/bad')"),
  "checkout"=>predicate=Some(git_head),
  "worktree"=>predicate=Some("!fs.readFileSync(new URL(fs.readFileSync('.git','utf8').trim().slice(8)+'/HEAD','file:///'),'utf8').includes('changed')"),
  "gitignore"=>{t.write("src/.gitignore","# before\n");predicate=Some("!fs.readFileSync('src/.gitignore','utf8').includes('item')");},
  "scope"=>predicate=Some("!fs.readFileSync('.git/info/exclude','utf8').includes('a.test.mjs')"),
  "exclude"=>predicate=Some("!fs.readFileSync('.git/info/exclude','utf8').includes('src/item')"),
  "submodule"=>{let lib=t.0.join("lib");write(&lib.join("x.mjs"),orig);g(&lib,&["init","-q"]);commit(&lib);g(&repo,&["submodule","add","-q",lib.to_str().unwrap(),"sub"]);input="./sub/x.mjs";},
  "bind"|"overflow"|"jump"=>{},_=>panic!("unknown")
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
  "scope"=>{g(&repo,&["rm","--cached","a.test.mjs"]);g(&repo,&["commit","-qm","untracked test"]);},
  "submodule"=>g(&repo,&["submodule","update","--init","-q"]),_=>{}
 }
 let paths=match case{
 "ignored"=>array!["cache/x"],"newdir"|"cross"|"rename"|"limit"=>array!["src/sub/bad"],"worktree"|"checkout"=>array![".git/HEAD"],"gitignore"=>array!["src/.gitignore"],_=>array![]};
 let dirs=if case=="listed"{array!["cache"]}else{array![]};
 let mut e=WorktreeEngine::start(t.reg(),seed(paths,dirs),0).unwrap();
 let _=result(&mut e,0);drive(&mut e,0);println!("START {case} {}",state(&e));assert_eq!(state(&e),"Pass");
 std::thread::sleep(Duration::from_millis(150));
 let scans:Vec<_>=(1..=15).filter(|i|drive(&mut e,i*30000)>0).collect();
 println!("IDLE {case} scans={scans:?} limit={:?} state={} revision={}",e.watch_limit(),state(&e),e.status().revision);assert_eq!(state(&e),"Pass");
 let old=e.status().files[0].key.clone();
 match case{
  "bind"=>{let other=t.0.join("other");write(&other.join("v.mjs"),changed);mounts.push(mount(&other,&repo.join("src"),"bind"));println!("MOUNT readable={:?}",fs::read_to_string(repo.join("src/v.mjs")));},
  "package"=>write(&t.0.join("dep/index.js"),changed),"nested"=>write(&t.0.join("used/index.js"),changed),
  "preload"=>write(&t.0.join("boot.cjs"),"globalThis.setting=2;"),"outside"=>write(&t.0.join("outside.txt"),"no"),"ignored"=>t.write("cache/x","no"),"listed"=>t.write("cache/new","no"),
  "newdir"=>write(&repo.join("src/sub/bad"),"no"),
  "limit"=>{
  assert!(e.watch_limit().is_none());for i in 0..64{fs::create_dir(repo.join(format!("src/d{i}"))).unwrap();}
  fs::create_dir(repo.join("src/sub")).unwrap();for ms in [0,150,500,1000]{drive(&mut e,450000+ms);}
  println!("LIMIT since +1000 {:?}",e.watch_limit());assert!(e.watch_limit().is_some());
  t.write("src/sub/bad","no");
  for i in 1..=12 {let n=drive(&mut e,450000+i*30000);println!("LIMIT +{} looks={n} state={} limit={:?}",i*30000,state(&e),e.watch_limit());assert_eq!(state(&e),"Fail");assert!(n>0);}
  e.shutdown().unwrap();return;
 },
 "overflow"=>{
   let cap:usize=fs::read_to_string("/proc/sys/fs/inotify/max_queued_events").unwrap().trim().parse().unwrap();assert!(cap<=131072);
   for _ in 0..=cap {t.write("noise","x");}t.write("src/v.mjs",changed);
   for ms in [0,25,100,500,1000,30000]{let n=drive(&mut e,450000+ms);println!("OVERFLOW cap={cap} +{ms} looks={n} state={} loss={:?}",state(&e),e.control().last_loss);}
   assert_eq!(e.control().last_loss,Some("watch: Dropped"));assert_eq!(state(&e),"Fail");e.shutdown().unwrap();return;
 },
 "jump"=>{
  let forward=wall(&mut e,480000,3601000);let back:Vec<_>=(1..=20).filter(|i|wall(&mut e,480000+i*30000,-3599000)>0).collect();
  println!("JUMP forward={forward} back={back:?}");assert!(forward>0);assert!(back.contains(&10));
  e.reconcile();let asked=drive(&mut e,1080000);let after=drive(&mut e,1110000);println!("RESET asked={asked} next={after}");assert!(asked>0 && after>0);e.shutdown().unwrap();return;
 },
  "cross"=>cmd(Command::new("mv").arg(t.0.join("disk/sub")).arg(repo.join("src/sub"))),
  "rename"=>{write(&t.0.join("sub/bad"),"no");fs::rename(t.0.join("sub"),repo.join("src/sub")).unwrap();},
  "checkout"|"worktree"=>g(&repo,&["checkout","-qb","changed"]),
  "submodule"=>{t.write("sub/x.mjs",changed);commit(&repo.join("sub"));},
  "gitignore"=>t.write("src/.gitignore","item\n"),"scope"=>t.write(".git/info/exclude","a.test.mjs\n"),"exclude"=>t.write(".git/info/exclude","src/item\n"),_=>unreachable!()
 }
 std::thread::sleep(Duration::from_millis(125));let raw=Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).arg("a.test.mjs").current_dir(&repo).output().unwrap();
 let text=String::from_utf8_lossy(&raw.stdout).to_string()+&String::from_utf8_lossy(&raw.stderr);
 println!("DIRECT {case} code={:?} reason={:?}",raw.status.code(),text.lines().find(|l|l.contains("wrong input")));
 assert!(!raw.status.success() && text.contains("wrong input"),"{text}");
 let mut first=None;
 for ms in [0,25,100,125,500,1000,30000,60000,90000,120000,150000,180000,210000,240000,270000,300000,330000]{
  let looks=drive(&mut e,450000+ms);let st=state(&e);let s=e.status();let same=s.files.first().is_some_and(|f| f.key==old);
  println!("SAMPLE {case} +{ms} looks={looks} current={st} key_same={same} revision={} limit={:?}",s.revision,e.watch_limit());
  if st!="Pass" || !same {first.get_or_insert(ms);}
  if ms>=30000 && st=="Fail" {let next=drive(&mut e,480000+ms);println!("RESET {case} next={next}");break;}
 }
 println!("END {case} old_pass_first_gone_ms={first:?} current={}",state(&e));e.shutdown().unwrap();drop(mounts);
}
fn seed(paths:squeal_json::Value,dirs:squeal_json::Value)->Seed{
 let observed=object!{"observed"=>array![object!{"testFile"=>object!{"project"=>"app","path"=>"a.test.mjs"},"paths"=>paths,"directories"=>dirs}]};
 Seed{observed:Some(observed),..Seed::default()}
}
fn ready(t:&Scratch,seed:Seed)->WorktreeEngine{
 let mut e=WorktreeEngine::start(t.reg(),seed,0).unwrap();let _=result(&mut e,0);drive(&mut e,0);e
}
#[test]
fn counts(){
 for count in [1,5]{
  let owner=Scratch::new("owner");let root=owner.0.join("repo");commit(&root);
  let mut trees=vec![];
  for n in 0..count{let t=Scratch::new(&format!("tree{n}"));let r=t.0.join("repo");fs::rename(&r,t.0.join("init")).unwrap();g(&root,&["worktree","add","-q","--detach",r.to_str().unwrap(),"HEAD"]);trees.push(t);}
  let mut engines:Vec<_>=trees.iter().map(|t|ready(t,Seed::default())).collect();
  let mut looks=vec![vec![];count];
  for tick in 1..=24 {for (n,e) in engines.iter_mut().enumerate(){if drive(e,tick*30000)>0{looks[n].push(tick);} assert_eq!(state(e),"Pass");}}
  println!("COUNT trees={count} total={} ticks={looks:?}",looks.iter().map(Vec::len).sum::<usize>());
  for e in engines {e.shutdown().unwrap();}
 }
}
#[test]
fn random(){
 let mut mismatches=0;let mut fresh_misses=0;
 let fault=std::env::var("FAULT").unwrap_or_default();
 for key in [912241u64,912257,912263,912271,912287,912313,912331,912337]{
  let t=Scratch::new(&format!("random-{key}"));let repo=t.0.join("repo");
  let dep=t.0.join("dep");let yes="export default 1;";let no="export default 2;";
  t.write(".gitignore","listed/\ncache/\nnode_modules/\n");t.write("a.test.mjs",r#"import fs from 'node:fs';import test from 'node:test';import n from './n.mjs';import p from 'dep';test('read',()=>{if(n!==1||p!==1||fs.readFileSync('cache/x','utf8')!=='ok'||fs.readdirSync('listed').includes('bad')||fs.readFileSync('.git/HEAD','utf8').includes('wrong'))throw Error('wrong input')})"#);
  commit(&repo);fs::rename(&repo,t.0.join("source")).unwrap();g(&t.0,&["clone","--no-local","-q","source","repo"]);g(&repo,&["branch","wrong"]);g(&repo,&["branch","right"]);
  write(&repo.join("listed/old"),"x");write(&repo.join("cache/x"),"ok");package(&dep,"dep",yes);npm(&repo,"dep");
  let known=||seed(array!["cache/x",".git/HEAD"],array!["listed"]);
  let mut e=ready(&t,known());assert_eq!(state(&e),"Pass");let mut now=0u64;
  let mut order=["listed","package","git","ignored","rename"];
  let mut rng=key;
  for i in (1..5).rev(){rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1);order.swap(i,(rng>>32) as usize%(i+1));}
  if !fault.is_empty(){let j=order.iter().position(|v|*v==fault).unwrap();order.swap(4,j);}
  for (pos,kind) in order.into_iter().enumerate(){
   
   for bad in [true,false]{
    if pos==4 && !bad {break;}
    std::thread::sleep(Duration::from_millis(100));
    let mut scans=vec![];
    for i in 1..=25{now+=30000;if drive(&mut e,now)>0{scans.push(i);}}
    assert!(scans.windows(2).any(|p|p[1]-p[0]==10),"{scans:?}");
    let text=if bad{no}else{yes};
    match kind{
     "listed"=>if bad{t.write("listed/bad","x")}else{fs::remove_file(repo.join("listed/bad")).unwrap()},
     "package"=>write(&dep.join("index.js"),text),
     "ignored"=>t.write("cache/x",if bad{"no"}else{"ok"}),
     "git"=>g(&repo,&["symbolic-ref","HEAD",if bad{"refs/heads/wrong"}else{"refs/heads/right"}]),
     "rename"=>{let stage=t.0.join("new");write(&stage,text);fs::rename(stage,repo.join("n.mjs")).unwrap()},_=>unreachable!()
    }
    std::thread::sleep(Duration::from_millis(125));let raw=Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).arg("a.test.mjs").current_dir(&repo).output().unwrap();
    let expected=if raw.status.success(){"Pass"}else{"Fail"};assert_eq!(bad,expected=="Fail");
    for ms in [0,100,500,30000]{drive(&mut e,now+ms);}now+=30000;
    let got=state(&e);let diff=got!=expected; mismatches+=usize::from(diff);
    println!("SERIES {key} {kind} {bad} scans={scans:?} direct={expected} +30={got} mismatch={diff}");
   }
  }
  let last=state(&e);let held=e.status().files[0].key.clone();e.shutdown().unwrap();
  let fresh=ready(&t,known());let final_state=state(&fresh);let same=fresh.status().files[0].key==held;
  println!("FINAL {key} engine={last} fresh={final_state} key_same={same}");fresh_misses+=usize::from(last!=final_state||!same);fresh.shutdown().unwrap();
 }
 println!("TOTAL fault={fault} mismatches={mismatches} fresh_misses={fresh_misses}");
 if fault.is_empty(){assert_eq!((mismatches,fresh_misses),(0,0));}else{assert!(mismatches>0 && fresh_misses>0);}
}
}

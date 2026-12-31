mod review1295 {
use super::*;
use std::{collections::BTreeSet,os::unix::fs::MetadataExt,sync::atomic::{AtomicBool,Ordering},time::{Instant,Duration}};
use squeal_remote::provider::MachineResult;
const D:BootstrapDeadlines=BootstrapDeadlines{bundle_ms:20000,..BOOTSTRAP_DEADLINES};
fn side()->String{std::env::var("SIDE").unwrap()}
fn setup()->Repo{
 let r=Repo::new();let mut x=1u64;let b=(0..262144).flat_map(|_|{x^=x<<13;x^=x>>7;x^=x<<17;x.to_le_bytes()}).collect::<Vec<_>>();
 fs::write(r.path("main/content"),b).unwrap();r.commit("main","large");
 script(&r.path("git"),r#"echo $$ >> "$HOME/pids"
echo "$*" >> "$HOME/git.log"
exec /usr/bin/git "$@""#);r
}
fn scratch(name:&str,cross:bool)->tempfile::TempDir{
 tempfile::Builder::new().prefix(&format!("review1295-{name}-")).tempdir_in(if cross{"/dev/shm"}else{"/tmp"}).unwrap()
}
fn context(root:&Path,home:&Path,tmp:&Path)->WorktreeEnv{
 WorktreeEnv::new(root.into(),tmp.into(),home.into(),home.join("git"),None,[("PATH".into(),std::env::var_os("PATH").unwrap()),("HOME".into(),home.into()),("TMPDIR".into(),tmp.into())].into()).unwrap()
}
fn env(r:&Repo,tree:&str,t:&Path)->WorktreeEnv{context(&r.path(tree),r.dir.path(),t)}
fn target5(pool:&str)->SshTarget{SshTarget{destination:pool.into(),ssh:Some(std::env::var_os("PEER").unwrap().into()),..Default::default()}}
fn send(r:&Repo,tree:&str,t:&Path,pool:&str,d:BootstrapDeadlines,c:Option<&AtomicBool>)->MachineResult<GitTree>{
 ensure_git_tree(&env(r,tree,t),&target5(pool),pool,d,c)
}
fn wire(r:&Repo,p:&str,i:usize)->Vec<u8>{fs::read(r.path(&format!("{p}.{i}.wire"))).unwrap()}
fn payload(b:&[u8])->&[u8]{let o=b.windows(3).position(|v|v==b"\n.\n").unwrap(); &b[o+3..]}
fn compare(r:&Repo,tree:&str,pool:&str,result:GitTree){
 let dst=format!("{pool}/root");let s=local_git_state(&r.env(tree),None).unwrap().unwrap();
 assert_eq!(result.state(),Some(&s),"{result:?}");assert_eq!(local_git_state(&r.env(&dst),None).unwrap(),Some(s));
 for args in [&["ls-files","-s","-z"][..],&["show-ref","--head","--tags"],&["symbolic-ref","HEAD"]]{assert_eq!(r.git(tree,args),r.git(&dst,args));}
 let objs=|a:&str|r.git(a,&["cat-file","--batch-all-objects","--batch-check"]).lines().map(String::from).collect::<BTreeSet<_>>();
 let here=if pool=="red"||pool=="blue" {if r.path("other1").exists(){let ids=r.git(tree,&["rev-list","--objects","--no-object-names","HEAD","--tags"]).lines().map(String::from).collect::<BTreeSet<_>>();let set=objs(tree).into_iter().filter(|o|ids.contains(o.split_whitespace().next().unwrap())).collect::<BTreeSet<_>>();assert_eq!(set.len(),ids.len());assert_eq!(set,objs("warm/root"));set}else{objs(tree)}}else{objs(tree)};let there=objs(&dst);assert_eq!(here,there,"{tree} {pool}");
 for item in &here{let oid=item.split_whitespace().next().unwrap();let cat=|a:&str|{let v=Command::new("/usr/bin/git").args(["cat-file",item.split_whitespace().nth(1).unwrap(),oid]).current_dir(r.path(a)).output().unwrap();assert!(v.status.success());v.stdout};assert!(cat(tree)==cat(&dst));}
 let log=Command::new("/usr/bin/git").args(["rev-list","--count","HEAD"]).current_dir(r.path(&dst)).output().unwrap();
 eprintln!("OBJECTS {pool} {} local-shallow={} traversal={} remote-shallow={}",here.len(),r.git(tree,&["rev-parse","--is-shallow-repository"]).trim(),log.status.success(),r.git(&dst,&["rev-parse","--is-shallow-repository"]).trim());
}
fn clean(r:&Repo,t:&Path){
 assert_eq!(fs::read_dir(t).unwrap().count(),0);
 for f in fs::read_dir("/proc/self/fd").unwrap().flatten(){if let Ok(link)=fs::read_link(f.path()) {assert!(!link.starts_with(t)&&!link.starts_with(r.dir.path()),"leaked {link:?}");}}
 for pid in fs::read_to_string(r.path("pids")).unwrap().lines(){assert!(!Path::new(&format!("/proc/{pid}")).exists(),"live {pid}");}
}
fn matrix(shallow:bool,cross:bool){
 let r=setup();let tree=if shallow{let url=format!("file://{}",r.path("main").display());out(r.dir.path(),&["clone","--depth=1","-q",&url,"short"]);"short"}else{"main"};
 assert_eq!(r.git(tree,&["rev-parse","--is-shallow-repository"]).trim()=="true",shallow);
 for stage in ["cold","own","older"]{
 if stage=="older"{r.commit(tree,"next");}
 let id=format!("{}-{}-{}-{stage}",side(),if shallow{"short"}else{"whole"},if cross{"cross"}else{"same"});
 let tmp=scratch(&id,cross);let t=tmp.path();assert_eq!(fs::metadata(r.path(tree)).unwrap().dev()!=fs::metadata(t).unwrap().dev(),cross);
 let result=send(&r,tree,t,stage,D,None).unwrap();let files=fs::read_to_string(r.path(&format!("{stage}.files"))).unwrap();let parts=files.lines().count();
 let lens=(0..parts).map(|i|payload(&wire(&r,stage,i)).len()).collect::<Vec<_>>();
 eprintln!("ROW {id} packs={} sent={lens:?} scratch={files:?} got={result:?}",r.full_packs());
 assert_eq!(parts,1+usize::from(stage=="older"&&!shallow));assert_eq!(r.full_packs(),1+usize::from(stage=="older"&&shallow));
 if side()=="head"{assert!(!files.contains("full.bundle"));}else{assert!(files.contains("full.bundle"));}
 compare(&r,tree,stage,result);clean(&r,t);eprintln!("MATCH {id}");
 }
}
#[test]fn grid_short_cross(){matrix(true,true)}
#[test]fn grid_whole_cross(){matrix(false,true)}
#[test]fn grid_short_same(){matrix(true,false)}
#[test]fn grid_whole_same(){matrix(false,false)}
fn warm(r:&Repo,t:&Path){let s=send(r,"main",t,"warm",D,None).unwrap();compare(r,"main","warm",s);clean(r,t);}
fn lost(earlier:bool){
 let r=setup();let t=scratch("lost",true);let t=t.path();warm(&r,t);if earlier{r.commit("main","later");}
 fs::write(r.path("lost.mode"),"lose").unwrap();let err=send(&r,"main",t,"lost",D,None).unwrap_err();clean(&r,t);
 let part=wire(&r,"lost",0);assert_eq!(part.len(),131072);assert!(payload(&part).starts_with(b"# v2 git bundle"));
 compare(&r,"main","lost",send(&r,"main",t,"lost",D,None).unwrap());let again=wire(&r,"lost",1);assert!(again.starts_with(&part));assert!(payload(&again)==payload(&wire(&r,"warm",0)));clean(&r,t);
 eprintln!("RETRY earlier={earlier} cut={} retry={} identical-prefix error={err}",part.len(),again.len());
}
#[test]fn loss_exact(){lost(false)}
#[test]fn loss_base(){lost(true)}
#[test]fn fallback(){let r=setup();let t=scratch("refuse",true);let t=t.path();warm(&r,t);r.commit("main","later");fs::write(r.path("red.mode"),"refuse").unwrap();
 compare(&r,"main","red",send(&r,"main",t,"red",D,None).unwrap());clean(&r,t);
 let a=wire(&r,"red",0);let b=wire(&r,"red",1);assert!(payload(&a)==payload(&wire(&r,"warm",0)));assert!(payload(&b).starts_with(b"# v2 git bundle"));assert!(payload(&a)!=payload(&b));assert_eq!(r.full_packs(),2);
 eprintln!("REFUSED {} then full {}",a.len(),b.len());}
fn wait(r:&Repo,p:&str){let now=Instant::now();while !r.path(p).exists(){assert!(now.elapsed()<Duration::from_secs(8),"{p}");std::thread::sleep(Duration::from_millis(5));}}
#[test]fn stop(){let r=setup();let t=scratch("stop",true);let t=t.path();warm(&r,t);r.commit("main","later");fs::write(r.path("red.mode"),"stop").unwrap();let stop=AtomicBool::new(false);
 std::thread::scope(|s|{let job=s.spawn(||send(&r,"main",t,"red",D,Some(&stop)));wait(&r,"red.paused");let now=Instant::now();stop.store(true,Ordering::Release);assert!(job.join().unwrap().unwrap_err().is::<BootstrapAborted>());eprintln!("CANCEL after={}ms",now.elapsed().as_millis());});clean(&r,t);
 fs::write(r.path("red.mode"),"ok").unwrap();compare(&r,"main","red",send(&r,"main",t,"red",D,None).unwrap());clean(&r,t);}
#[test]fn publisher(){let Some(home)=std::env::var_os("PUBLISH")else{return};let h=Path::new(&home);for name in ["other1","other2","other3"]{let tmp=tempfile::tempdir().unwrap();let here=context(&h.join(name),h,tmp.path());let state=local_git_state(&here,None).unwrap().unwrap();drop(shared_full_bundle(&here,&state,tmp.path(),8000,None).unwrap());}}
#[test]fn two_readers(){let r=setup();let t=scratch("together",true);let t=t.path();warm(&r,t);let old=r.bundles().pop().unwrap();for name in ["other1","other2","other3"]{r.worktree(name);}
 for name in ["red.mode","blue.mode"]{fs::write(r.path(name),"hold").unwrap();}
 std::thread::scope(|s|{let a=s.spawn(||send(&r,"main",t,"red",D,None));let b=s.spawn(||send(&r,"main",t,"blue",D,None));wait(&r,"red.paused");wait(&r,"blue.paused");
 let pos=||fs::read_dir("/proc/self/fd").unwrap().flatten().filter_map(|f|{let link=fs::read_link(f.path()).ok()?; if !link.to_string_lossy().contains(".bundle"){return None};Some(fs::read_to_string(Path::new("/proc/self/fdinfo").join(f.file_name())).unwrap().lines().next().unwrap().to_string())}).collect::<Vec<_>>();
 let off=pos();assert_eq!(off.len(),2);assert_ne!(off[0],off[1]);
 let output=Command::new(std::env::current_exe().unwrap()).args(["review1295::publisher","--nocapture"]).env("PUBLISH",r.dir.path()).output().unwrap();assert!(output.status.success(),"{output:?}");assert!(!old.exists());assert_eq!(r.bundles().len(),2);
 eprintln!("PRUNE offsets={off:?} remaining={:?}",pos());for p in ["red.go","blue.go"]{fs::write(r.path(p),"").unwrap();}
 let (a,b)=(a.join().unwrap().unwrap(),b.join().unwrap().unwrap());compare(&r,"main","red",a);compare(&r,"main","blue",b);
 });clean(&r,t);let warm=wire(&r,"warm",0);for pool in ["red","blue"]{assert!(wire(&r,pool,0)==warm);}
 eprintln!("SHARED equal after prune, both readers gone");}
fn private(busy:bool){let r=setup();let t=scratch("private",true);let t=t.path();let mut d=D;let mut held=None;
 if busy{fs::create_dir_all(r.cache()).unwrap();let lock=rusqlite::Connection::open(r.cache().join("bundle.lock.sqlite")).unwrap();lock.execute_batch("BEGIN EXCLUSIVE").unwrap();held=Some(lock);d.bundle_ms=1500;}
 else {assert!(Command::new("chmod").args(["-R","a-w"]).arg(r.path("main")).status().unwrap().success());assert!(fs::write(r.path("main/.git/blocked"),"").is_err());}
 let now=Instant::now();let got=send(&r,"main",t,"red",d,None);let elapsed=now.elapsed().as_millis();drop(held);if !busy{assert!(Command::new("chmod").args(["-R","u+w"]).arg(r.path("main")).status().unwrap().success());}
 compare(&r,"main","red",got.unwrap());clean(&r,t);let files=fs::read_to_string(r.path("red.files")).unwrap();assert!(files.contains("full.bundle"));assert!(!r.cache().exists()||r.bundles().is_empty());if busy{assert!(elapsed>=1500);}
 eprintln!("PRIVATE busy={busy} elapsed={elapsed} files={files:?}");}
#[test]fn readonly(){private(false)}
#[test]fn busy(){private(true)}
#[test]fn wrong_name(){let r=setup();let t=scratch("wrong",true);let t=t.path();warm(&r,t);let old=r.bundles().pop().unwrap();r.commit("main","newer");let state=local_git_state(&r.env("main"),None).unwrap().unwrap();let name=r.cache().join(format!("{}.whole.bundle",full_bundle_key(&state)));fs::rename(old,&name).unwrap();
 compare(&r,"main","red",send(&r,"main",t,"red",D,None).unwrap());clean(&r,t);assert_eq!(r.full_packs(),2);let bytes=wire(&r,"red",0);assert!(payload(&bytes)!=payload(&wire(&r,"warm",0)));assert!(payload(&bytes)==fs::read(name).unwrap());eprintln!("MISNAMED rejected and replaced");}

#[test]fn boundary(){
 let r=setup();r.commit("main","third");let url=format!("file://{}",r.path("main").display());out(r.dir.path(),&["clone","--depth=1","-q",&url,"short"]);
 let tmp=scratch("shallow",true);let t=tmp.path();compare(&r,"short","sh1",send(&r,"short",t,"sh1",D,None).unwrap());clean(&r,t);
 let before=local_git_state(&r.env("short"),None).unwrap().unwrap();
 let log=|tree:&str|{let v=Command::new("/usr/bin/git").args(["rev-list","--count","HEAD"]).current_dir(r.path(tree)).output().unwrap();eprintln!("HISTORY {tree} code={:?} stdout={} stderr={:?}",v.status.code(),String::from_utf8_lossy(&v.stdout).trim(),String::from_utf8_lossy(&v.stderr));};log("short");log("sh1/root");
 r.git("short",&["fetch","--deepen=1","--no-tags","origin","main"]);assert_eq!(r.git("short",&["rev-parse","--is-shallow-repository"]).trim(),"true");let current=local_git_state(&r.env("short"),None).unwrap().unwrap();assert_eq!(before,current);log("short");
 let sent=send(&r,"short",t,"sh2",D,None).unwrap();assert_eq!(sent.state(),Some(&current));let parent=r.git("short",&["rev-parse","HEAD^"]);let has=Command::new("/usr/bin/git").args(["cat-file","-e",parent.trim()]).current_dir(r.path("sh2/root")).status().unwrap().success();eprintln!("DEEPEN same-refs parent={has} reused={} packs={}",wire(&r,"sh1",0)==wire(&r,"sh2",0),r.full_packs());clean(&r,t);
}
}

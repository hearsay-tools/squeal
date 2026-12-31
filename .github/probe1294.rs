mod review1294 {
use super::{git,repo,target};
use squeal_remote::providers::bootstrap::*;
use squeal_worktree::WorktreeEnv;
use std::{fs, path::{Path,PathBuf},os::unix::fs::MetadataExt,process::Command,sync::atomic::{AtomicBool,Ordering},time::{Duration,Instant}};
const D:BootstrapDeadlines=BOOTSTRAP_DEADLINES;
fn head()->bool{std::env::var("SIDE").unwrap()=="head"}
fn env(root:&Path,t:&Path,g:&Path)->WorktreeEnv{
 WorktreeEnv::new(root.into(), t.into(), root.into(),g.into(),None,[("PATH".into(),std::env::var_os("PATH").unwrap()),("LC_ALL".into(),"C".into())].into()).unwrap()
}
fn output(root:&Path,args:&[&str])->Vec<u8>{
 let out=Command::new("/usr/bin/git").args(args).current_dir(root).output().unwrap();
 assert!(out.status.success(),"git {args:?}: {}",String::from_utf8_lossy(&out.stderr)); out.stdout
}
fn entries(p:&Path)->Vec<String>{
 let mut v=fs::read_dir(p).unwrap().map(|e|e.unwrap().file_name().to_string_lossy().to_string()).collect::<Vec<_>>();v.sort();v
}
fn fds(t:&Path){for f in fs::read_dir("/proc/self/fd").unwrap().flatten(){if let Ok(link)=fs::read_link(f.path()) {assert!(!link.starts_with(t),"open: {link:?}");}}}
fn assert_empty(root:&Path,t:&Path){
 assert!(entries(t).is_empty());fds(t);assert_eq!(entries(&root.join("machine")),vec!["root"]);
 assert_eq!(entries(&root.join("machine/root")),vec![".git"]);
}
fn verify(root:&Path)->usize{
 let there=root.join("machine/root");
 for args in [&["ls-files","-s","-z"][..],&["diff","--cached","--raw","--no-abbrev","-z"],&["symbolic-ref","HEAD"],&["show-ref","--head","--tags"]] { assert_eq!(output(root,args),output(&there,args),"{args:?}"); }
 let mut bytes=0;
 let index=String::from_utf8(output(root,&["ls-files","-s"])).unwrap();
 for line in index.lines(){let mut f=line.split_whitespace();if f.next()==Some("160000"){continue} let oid=f.next().unwrap();let cat=["cat-file","blob",oid];let ours=output(root,&cat);let theirs=output(&there,&cat);assert!(ours==theirs,"content differs");bytes+=ours.len();}
 bytes
}
fn bytes(n:usize)->Vec<u8>{let mut x=0x789534efu32;(0..n).map(|_|{x^=x<<13;x^=x>>17;x^=x<<5;x as u8}).collect()}
fn case(kind:&str,cross:bool,warm:bool){
 let dir=tempfile::tempdir().unwrap();let root=dir.path();let plain=repo(root);
 git(&plain,&["tag","v1"]);
 let tmp=if cross{tempfile::tempdir_in("/dev/shm")}else{tempfile::tempdir()}.unwrap();let t=tmp.path();
 assert_eq!(fs::metadata(t).unwrap().dev()!=fs::metadata(root).unwrap().dev(),cross);
 let ssh=target(root);let wrapper=root.join("localgit");
 crate::script(&wrapper,r#"case " $* " in *' pack-objects '*) echo "$*" >> pack.calls;; esac
exec /usr/bin/git "$@""#);
 let here=env(root,t,&wrapper);
 let sync=||ensure_git_tree(&here,&ssh,"machine",D,None);
 if warm {assert!(matches!(sync().unwrap(),GitTree::Sent{..}));}
 let add=|p:&str,data:&[u8]|{fs::write(root.join(p),data).unwrap();git(&plain,&["add",p]);};
 match kind{
 "new"=>{add("added",b"new staged bytes\n");fs::write(root.join("added"),"not staged").unwrap();},
 "rename"=>git(&plain,&["mv","a","two words"]),
 "large"=>add("a",&bytes(12*1024*1024+57)),
 "binary"=>add("bin",&[0,255,1,128,10,0,254,13,0]),
 "delete"=>git(&plain,&["rm","-q","a"]),
 "intent"=>{fs::write(root.join("next"),"not added yet").unwrap();git(&plain,&["add","-N","next"]);},
 "empty"=>add("blank",b""),
 "gitlink"=>git(&plain,&["update-index","--add","--cacheinfo","160000,1234567890123456789012345678901234567890,sub"]),
 _=>panic!()}
 let packs=||entries(&root.join(".git/objects/pack"));let before=packs();
 let pack=matches!(kind,"new"|"rename"|"large"|"binary");
 let res=sync();let after=packs();let local=local_git_state(&here,None).unwrap().unwrap();let remote=remote_git_state(&here,&ssh,"machine",D,None).unwrap();
 let calls=fs::read_to_string(root.join("pack.calls")).unwrap_or_default();
 eprintln!("ROW {kind} cross={cross} warm={warm} calls={} equal={} leftovers={} err={:?}",calls.lines().count(),remote.as_ref()==Some(&local),after.len()-before.len(),res.as_ref().err().map(|e|e.to_string()));
 assert_eq!(calls.lines().count(),usize::from(pack));if pack{assert!(calls.contains("pack.threads=1"));assert_eq!(calls.contains("--stdout"),head());}
 assert_empty(root,t);
 if !head() && cross && pack {let why=res.unwrap_err().to_string();assert!(why.contains("128") && why.contains("unable to rename temporary file")); assert!(after.len()>before.len());eprintln!("RENAME leftovers={after:?}");assert_ne!(remote.as_ref(),Some(&local));return;}
 assert_eq!(before,after);let sent=res.unwrap();assert!(matches!(sent,GitTree::Sent{..}));assert_eq!(sent.state(),Some(&local));assert_eq!(remote.as_ref(),Some(&local));
 let verified=verify(root);
 if kind=="intent"{for r in [root.to_owned(),root.join("machine/root")] {let flags=String::from_utf8(output(&r,&["ls-files","--debug","next"])).unwrap();assert!(flags.contains("flags: 20004000"),"{flags}");}}
 assert!(matches!(sync().unwrap(),GitTree::Present{..}));assert_eq!(packs(),before);assert_empty(root,t);
 eprintln!("EQUAL {kind} cross={cross} warm={warm} bytes={verified} repeat=present");
}
macro_rules! row {($n:ident)=>{#[test] fn $n(){for warm in [false,true]{for cross in [true,false]{case(stringify!($n),cross,warm)}}}}}
row!(new);row!(rename);row!(large);row!(binary);row!(delete);row!(intent);row!(empty);row!(gitlink);
fn failure(mode:&str){
 let dir=tempfile::tempdir().unwrap();let r=dir.path();let plain=repo(r);let ssh=target(r);
 let tmp=if mode=="full"{tempfile::tempdir_in(std::env::var_os("TINY").unwrap())}else{tempfile::tempdir_in("/dev/shm")}.unwrap();let t=tmp.path();
 let clean=env(r,t,Path::new("/usr/bin/git"));
 ensure_git_tree(&clean,&ssh,"machine",D,None).unwrap();let before=remote_git_state(&clean,&ssh,"machine",D,None).unwrap().unwrap();
 fs::write(r.join("a"),bytes(2*1024*1024)).unwrap();git(&plain,&["add","a"]);let wanted=local_git_state(&clean,None).unwrap().unwrap();assert_ne!(before,wanted);
 let wrapper=r.join("packgit");let marker=r.join("started");
 crate::script(ssh.ssh.as_ref().unwrap(),r#"cd "$HOME" || exit 1
for last do :; done
case "$last" in *git.intent*) echo send >> sends;; esac
exec /bin/sh -c "$last""#);
 let how=match mode{
 "full"=>"exec /usr/bin/git \"$@\"",
 "limit"=>"ulimit -c 0; ulimit -f 128; exec /usr/bin/git \"$@\"",
 "exit"=>"printf PACKbroken; echo 'broken stage' >&2; exit 93",
 "deadline"|"cancel"=>"printf PACKbroken; touch started; exec sleep 60",
 _=>panic!()};
 crate::script(&wrapper,&format!(r#"case " $* " in *' pack-objects '*)
 echo $$ > pid
 readlink /proc/self/fd/8 8>&1 > sink
 {how};; esac
exec /usr/bin/git "$@""#));
 let here=env(r,t,&wrapper);let cancel=AtomicBool::new(false);
 let ms=if mode=="deadline"{400}else{5000};let start=Instant::now();let deadlines=BootstrapDeadlines{bundle_ms:ms,..D};
 let result=std::thread::scope(|s|{
 if mode=="cancel"{s.spawn(||{while !marker.exists(){assert!(start.elapsed()<Duration::from_secs(3));std::thread::sleep(Duration::from_millis(2));}cancel.store(true,Ordering::Release);});}
 ensure_git_tree(&here,&ssh,"machine",deadlines,Some(&cancel))});
 let elapsed=start.elapsed().as_millis();let err=result.unwrap_err();let why=err.to_string();eprintln!("ERRORCHECK {mode} elapsed={elapsed} error={why}");
 let pid=fs::read_to_string(r.join("pid")).unwrap().trim().parse::<i32>().unwrap();let proc=PathBuf::from(format!("/proc/{pid}"));
 for _ in 0..100 {if !proc.exists(){break;}std::thread::sleep(Duration::from_millis(5));}
 assert!(!proc.exists());let sink=fs::read_to_string(r.join("sink")).unwrap(); eprintln!("SINK {sink}");assert!(sink.trim().ends_with("/staged.pack"));
 assert_empty(r,t);assert!(entries(&r.join(".git/objects/pack")).is_empty());assert!(!r.join("sends").exists());
 let got=remote_git_state(&clean,&ssh,"machine",D,None).unwrap().unwrap();assert_eq!(got,before);assert_eq!(output(&r.join("machine/root"),&["cat-file","blob",":a"]),b"one");
 match mode {"deadline"=>assert!(why.contains("within 400 ms")&&elapsed>=400&&elapsed<3000),"exit"=>assert!(why.contains("93")&&why.ends_with("broken stage")),"full"=>assert!(why.contains("128")&&(why.contains("No space left")||why.contains("Out of diskspace"))),"cancel"=>assert!(err.is::<BootstrapAborted>()&&elapsed<3000),"limit"=>assert!(why.contains("signal")||why.contains("File too large")),_=>panic!()}
 let ok=tempfile::tempdir_in("/dev/shm").unwrap();let again=env(r,ok.path(),Path::new("/usr/bin/git"));let sent=ensure_git_tree(&again,&ssh,"machine",D,None).unwrap();assert_eq!(sent.state(),Some(&wanted));assert_eq!(verify(r),2097152);assert_eq!(fs::read_to_string(r.join("sends")).unwrap(),"send\n");assert_empty(r,ok.path());
 eprintln!("SAFE {mode} no-send previous-index no-pid no-fd clean-dirs retry=one-send");
}
#[test]fn fault_exit(){failure("exit")}
#[test]fn fault_deadline(){failure("deadline")}
#[test]fn fault_cancel(){failure("cancel")}
#[test]fn fault_full(){failure("full")}
#[test]fn fault_limit(){failure("limit")}
}

#[cfg(test)] pub(super) mod review1285 {
 use super::*;
 use std::{cell::RefCell,fs as os,os::unix::fs::symlink,process::Command};
 thread_local! { static HOOK:RefCell<Option<Box<dyn FnOnce(&Path)>>> = RefCell::new(None); }
 pub fn after(p:&Path) { if let Some(h)=HOOK.take(){h(p);} }
 fn change(how:&str,repo:&Path,other:&Path) {
   let a=repo.join("a");let old=other.join("old");let new=other.join("alt");
   match how {
    "rename"=>{os::rename(&a,&old).unwrap();os::rename(&new,&a).unwrap()},
    "remove"=>{os::remove_dir_all(&a).unwrap();os::create_dir_all(a.join("b")).unwrap();os::write(a.join("b/value"),"new").unwrap()},
    "link"=>{os::rename(&a,&old).unwrap();symlink(&new,&a).unwrap()},
    "nested"=>{os::create_dir(a.join(".git")).unwrap()},
    "add"=>{os::write(a.join("b/added"),"other").unwrap()},
    "mount"=>{assert!(Command::new("sudo").args(["-n","mount","--bind"]).arg(new).arg(a).status().unwrap().success());},
    _=>panic!()
   }
 }
 #[test] fn review1285_dirs(){
   let tmp=std::env::temp_dir().join(format!("folders-{}",std::process::id()));os::create_dir(&tmp).unwrap();
   let slow=std::env::temp_dir().join("slow").join(format!("folders-{}",std::process::id()));let ram=std::env::temp_dir().join("ram").join(format!("folders-{}",std::process::id()));os::create_dir(&ram).unwrap();
   for place in ["before","during","fast","ram","slow"] {for how in ["rename","remove","link","nested","add","mount"] {
    if matches!(place,"fast"|"ram"|"slow") && how=="mount" {continue;}
    let mut n=0;let mut accepted=0;let mut accepted_root=0;let mut same=0;
    for i in 0..400 {
     let dir=if place=="slow"{slow.clone()}else if place=="ram"{ram.clone()}else{tmp.clone()}.join(format!("{place}-{how}-{i}"));let repo=dir.join("root");let a=repo.join("a");let other=dir.join("alt");
     os::create_dir_all(other.join("b")).unwrap();os::write(other.join("b/value"),"new").unwrap();
     os::create_dir_all(a.join("b")).unwrap();os::write(a.join("b/value"),"old").unwrap();
     let mut watch=(how=="mount").then(||Watch::start(&repo,Default::default(),0).unwrap());
     if let Some(w)=&mut watch {w.drain(0);}
     let root=Root::open(&repo).unwrap();let mut walk=Walk::default();
     assert!(matches!(walk.inspect(&root,Path::new("a/b/value")),Ok(Entry::File(..))));
     let pinned=os::File::open(&a).unwrap();let before=fs::fstat(&pinned).unwrap();
     if !matches!(place,"fast"|"ram"|"slow") {std::thread::sleep(std::time::Duration::from_millis(12))}
     if place=="before" {change(how,&repo,&dir)} else {
      let (r,d)=(repo.clone(),dir.clone());HOOK.set(Some(Box::new(move|path|if path==Path::new("a"){change(how,&r,&d)})));
     }
     let ok=walk.verify(Threads::new(1),&root).is_ok(); let root_ok=root.verify(&repo).is_ok();HOOK.set(None);
     if os::read(a.join("b/value")).unwrap()!=b"new" && !a.join(".git").exists() && !a.join("b/added").exists() {continue;}
     n+=1;if ok{accepted+=1;}if ok&&root_ok{accepted_root+=1;}
     if verify(&before,fs::fstat(&pinned)).is_ok(){same+=1;}
     if let Some(w)=&mut watch {
       let due=w.due();let b=w.drain(due);let deferred=w.may_wait();
       let fresh=Root::open(&repo).unwrap();let mut next=Walk::default();assert!(matches!(next.inspect(&fresh,Path::new("a/b/value")),Ok(Entry::File(..))));
       let visible=next.dirs.get(Path::new("a")).unwrap().1.st_ino!=before.st_ino;next.verify(Threads::new(1),&fresh).unwrap();
       eprintln!("REVIEW mount place={place} due={due} batch={b:?} deferred={deferred} visible={visible} rearm={}",w.needs_rearm());
       assert!(Command::new("sudo").args(["-n","umount"]).arg(&a).status().unwrap().success());
     }
     if n>=if matches!(place,"fast"|"ram"|"slow"){80}else{1}{break;}
    }
    eprintln!("REVIEW folders {place} {how}: n={n} accepted={accepted} with_root={accepted_root} same_fd_stat={same}");
   }}
   os::remove_dir_all(tmp).unwrap();
 }
}

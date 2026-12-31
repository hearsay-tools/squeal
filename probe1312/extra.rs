#[cfg(target_os="linux")]
#[test]
fn linked(){
 for k in 0..3 {
 let tmp=tempfile::tempdir().unwrap();let top=tmp.path();let root=top.join("work");let far=top.join("far/deps");
 let p="node_modules/.pnpm/lock.yaml";let q="node_modules/.package-lock.json";
 fs::create_dir_all(root.join("src")).unwrap();fs::create_dir_all(far.join(".pnpm")).unwrap();symlink(&far,root.join("node_modules")).unwrap();
 if k==1{fs::remove_dir(far.join(".pnpm")).unwrap();}
 let mut w=start(&root,spec(&[p,q]));
 if k==0 {fs::rename(top.join("far"),top.join("aside")).unwrap();}
 if k==2 {fs::rename(&far,top.join("aside")).unwrap();}
 fs::create_dir_all(far.join(".pnpm")).unwrap();fs::write(root.join(p),"before").unwrap();
 w.update_for_run(spec(&[p,q,"out/x"])).unwrap();let first=w.drain(0).unwrap();assert!(first.reconcile);
 for n in 1..10{let _=w.drain(n*200);}
 fs::write(root.join(p),"after").unwrap();let batches:Vec<_>=(10..20).filter_map(|n|w.drain(n*200)).collect();
 let tick=w.drain(35000).unwrap();println!("LINKED kind={k} after={batches:?} tick={tick:?} may_wait={} limit={:?} rearm={}",w.may_wait(),w.limit(),w.needs_rearm());
 }
}
#[cfg(target_os="linux")]
#[test]
fn never(){
 let mut bad=0;let mut checked=0;let mut proven=0;
 for depth in 1..=3 {for reads in 0..4 {for level in 0..4 {for how in 0..4{
 let tmp=tempfile::tempdir().unwrap();let top=tmp.path();let root=top.join("repo");let dirs=["out","out/a","out/a/b","out/a/b/c","out/a/b/c/d"];
 fs::create_dir_all(root.join(dirs[4])).unwrap();let mut w=start(&root,spec(&[]));
 for d in dirs{w.note(Path::new(d),&fs::File::open(root.join(d)).unwrap().into());}
 let before=w.mark();let p=root.join(dirs[depth]);
 for j in 0..2 {fs::rename(&p,top.join(format!("away{j}"))).unwrap();fs::create_dir_all(root.join(dirs[4])).unwrap();if reads&(1<<j)!=0{w.entries();}}
 let extra=format!("{}/input",dirs[level]);
 if how!=0 {fs::rename(&p,top.join("last")).unwrap(); if how==1{symlink(top.join("last"),&p).unwrap();}if how==2{fs::write(&p,"foo").unwrap();}}
 w.update(spec(&[&extra])).unwrap();
 if how!=0{if how!=3{fs::remove_file(&p).unwrap();}fs::create_dir_all(root.join(dirs[4])).unwrap();}
 let after=w.mark();let file=PathBuf::from("out/a/b/c/d/ephemeral");fs::write(root.join(&file),"x").unwrap();fs::remove_file(root.join(&file)).unwrap();
 for mark in [before,after]{let never=w.never([(file.clone(),mark),(PathBuf::from("out/a/b/c/d/absent"),mark)].into_iter());checked+=1;proven+=never.len();if never.contains(&file){bad+=1;println!("BAD NEVER {depth} {reads} {level} {how} {mark}");}}
 }}}}
 println!("NEVER checked={checked} proven={proven} bad={bad}");
}
#[cfg(target_os="linux")]
#[test]
fn pressure(){
 let tmp=tempfile::tempdir().unwrap();let root=tmp.path();fs::create_dir_all(root.join("out/x")).unwrap();let mut w=start(root,spec(&[]));
 for _ in 0..22000{fs::write(root.join("burst"),"").unwrap();fs::remove_file(root.join("burst")).unwrap();}
 w.update(spec(&["out/x/in"])).unwrap();let mut losses=vec![];
 for n in 0..240{if let Some(b)=w.drain(n*30){if b.lost.is_some(){losses.push((n,b.lost,b.reconcile));}}}
 println!("PRESSURE losses={losses:?} rearm={}",w.needs_rearm());w.update(spec(&["out/x/in"])).unwrap();w.drain(8000);fs::write(root.join("out/x/in"),"new").unwrap();w.drain(8050);println!("RECOVERY {:?}",w.drain(8250));
}
#[cfg(target_os="linux")]
#[test]
fn denied(){
 use std::os::unix::fs::PermissionsExt;
 let t=tempfile::tempdir().unwrap();let root=t.path();let bad=root.join("out/b");fs::create_dir_all(&bad).unwrap();fs::create_dir(root.join("out/a")).unwrap();let mut w=start(root,spec(&[]));
 fs::set_permissions(&bad,fs::Permissions::from_mode(0)).unwrap();let err=w.update(spec(&["out/a/in","out/b/in"])).is_err();let b=w.drain(0);
 fs::write(root.join("alive"),"x").unwrap();w.drain(10);let old=w.drain(150);
 fs::set_permissions(&bad,fs::Permissions::from_mode(0o755)).unwrap();w.update(spec(&["out/a/in","out/b/in"])).unwrap();w.drain(200);
 fs::write(bad.join("in"),"ok").unwrap();w.drain(300);println!("DENIED err={err} asked={b:?} old={old:?} new={:?}",w.drain(500));
}
#[cfg(target_os="linux")]
#[test]
fn mounting(){
 use std::process::Command;
 if std::env::var_os("MOUNT1312").is_none(){let result=Command::new("unshare").args(["-Urnm"]).arg(std::env::current_exe().unwrap()).args(["mounting","--exact","--nocapture"]).env("MOUNT1312","yes").status().unwrap();println!("NAMESPACE {result:?}");return;}
 for where_ in 0..3{let tmp=tempfile::tempdir().unwrap();let t=tmp.path();let root=t.join("top/r");let other=t.join("other");let at=[root.join("src"),root.clone(),t.join("top")][where_].clone();
 fs::create_dir_all(root.join("src")).unwrap();fs::create_dir_all(other.join("r/src")).unwrap();fs::create_dir_all(other.join("src")).unwrap();let mut current=spec(&[]);
 if where_==0 {use std::os::unix::fs::MetadataExt;fs::write(root.join("src/h"),"before").unwrap();fs::hard_link(root.join("src/h"),t.join("alias")).unwrap();current.hard_links.insert("src/h".into(),fs::metadata(root.join("src/h")).unwrap().ino());}
 let mut w=start(&root,current.clone());
 assert!(Command::new("mount").arg("--bind").arg(&other).arg(&at).status().unwrap().success());
 current.extra_files.insert("out/x".into());
 let err=w.update(current.clone()).is_err();let batch=w.drain(0);let lost=w.needs_rearm();
 if err{current.hard_links.clear();current.extra_files.insert("y".into());w.update(current).unwrap();w.drain(100);}
 fs::write(root.join("src/value"),"new").unwrap();w.drain(200);println!("MOUNT where={where_} err={err} batch={batch:?} rearm={lost} new={:?}",w.drain(400));
 assert!(Command::new("umount").arg(&at).status().unwrap().success());}
}

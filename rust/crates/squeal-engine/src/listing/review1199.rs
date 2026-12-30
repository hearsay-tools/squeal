
use super::*;
use crate::revision::Content;
use std::{fs,process::Command,time::{Instant,Duration}};
fn git(root:&std::path::Path,args:&[&str]) {assert!(Command::new("/usr/bin/git").args(["-c","user.name=T","-c","user.email=t@example.invalid"]).args(args).current_dir(root).status().unwrap().success());}
fn batch(w:&mut Watch,now:&mut u64)->Hints {let end=Instant::now()+Duration::from_secs(3);loop {if let Some(b)=w.drain(*now){return b} assert!(Instant::now()<end,"watch produced no batch");*now+=100;std::thread::sleep(Duration::from_millis(10));}}
#[test]
fn exact_watch_order_appear_replace_and_write_at_each_boundary()->io::Result<()> {
 // deterministic edits at all four boundaries around extra discovery,
 // watch installation, keying observation and writer acknowledgement.
 for shape in ["file","appears","directory"] {for boundary in 0..4 {
  let tmp=std::env::temp_dir().join(format!("review1199-watch-{}-{shape}-{boundary}",std::process::id()));fs::create_dir(&tmp)?;
  let root=tmp.join("repo");fs::create_dir(&root)?;git(&root,&["init","-q"]);
  fs::write(root.join(".gitignore"),".hidden/\n")?;fs::write(root.join("tracked"),"stable")?;git(&root,&["add","."]);git(&root,&["commit","-qm","base"]);
  fs::create_dir(root.join(".hidden"))?;fs::create_dir(root.join(".hidden/sub"))?;
  let rel=std::path::PathBuf::from(".hidden/sub/input");if shape!="appears" {fs::write(root.join(&rel),"old")?;}
  let env=WorktreeEnv::new(root.clone(),tmp.clone(),tmp.clone(),"/usr/bin/git".into(),None,[("GIT_NO_REPLACE_OBJECTS".into(),"1".into())].into())?;
  let mut ledger=Ledger::default();let mut listing=Listing::new(&env,Duration::from_secs(5))?;let mut watch=Watch::start(&root,listing.watch_spec(&ledger)?,0)?;
  let mut now=0;let full=batch(&mut watch,&mut now);let pass=listing.stage_attached(&mut ledger,&mut watch,&full,now,0)?;listing.accept(&mut ledger,pass)?;
  let id=ledger.intern(rel.as_os_str().as_encoded_bytes())?;
  let edit=||->io::Result<()> {if shape=="directory" {fs::rename(root.join(".hidden/sub"),root.join(".hidden/old"))?;fs::create_dir(root.join(".hidden/sub"))?;}fs::write(root.join(&rel),"final")};
  if boundary==0 {edit()?;}
  listing.set_extras(&[id]);
  if boundary==1 {edit()?;}
  listing.watch_extras(&ledger,&mut watch)?;
  if boundary==2 {edit()?;}
  let hints=batch(&mut watch,&mut now);let pass=listing.stage_attached(&mut ledger,&mut watch,&hints,now,1)?;
  if boundary==3 {edit()?;}
  listing.accept(&mut ledger,pass)?;
  // If the write happened after the observation, a watch event or a full
  // reconciliation must reach the new path before any periodic scan.
  if boundary==3 {let h=batch(&mut watch,&mut now);assert!(h.reconcile||h.paths.contains(&rel),"{shape}/{boundary}: {h:?}");let pass=listing.stage_attached(&mut ledger,&mut watch,&h,now,2)?;listing.accept(&mut ledger,pass)?;}
  // Independently observe disk in a cold ledger; identical content proof.
  let mut fresh=Ledger::default();let fresh_id=fresh.intern(rel.as_os_str().as_encoded_bytes())?;let mut l=Listing::new(&env,Duration::from_secs(5))?;l.set_extras(&[fresh_id]);let mut w=Watch::start(&root,l.watch_spec(&fresh)?,0)?;let mut cold_now=0;let full=batch(&mut w,&mut cold_now);let p=l.stage_attached(&mut fresh,&mut w,&full,0,3)?;l.accept(&mut fresh,p)?;
  assert_eq!(ledger.hash(id),fresh.hash(fresh_id),"missed {shape}/{boundary}");assert!(matches!(ledger.hash(id),Content::Present(_)));
  eprintln!("WATCH {shape} boundary={boundary} cold-equal OK");drop(w);drop(watch);fs::remove_dir_all(&tmp)?;
 }} Ok(())
}

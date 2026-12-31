use std::{path::{Path,PathBuf},os::unix::fs::symlink,fs,thread,time::Duration,sync::Barrier};
use squeal_watch::{Watch,WatchSpec};
fn spec(names:&[&str])->WatchSpec {
 WatchSpec{excluded:["out".into(),"node_modules".into()].into(),extra_files:names.iter().map(PathBuf::from).collect(),..Default::default()}
}
fn start(root:&Path,sp:WatchSpec)->Watch{let mut w=Watch::start(root,sp,0).unwrap();assert!(w.drain(0).unwrap().reconcile);w}
#[derive(Default,Debug)]
struct Count{steps:usize,changes:usize,full:usize,lost:usize,miss:usize,skippable:usize}
fn check(ws:&mut [Watch;2],now:&mut u64,counts:&mut [Count;2],seed:usize,what:&str,changes:&[&str]) {
 let mut hits=[vec![],vec![]];let mut full=[false;2];
 for _ in 0..if cfg!(target_os="macos"){12}else{4}{
   if cfg!(target_os="macos"){thread::sleep(Duration::from_millis(18));}
   *now+=110;
   for (i,w) in ws.iter_mut().enumerate(){if let Some(batch)=w.drain(*now){
     hits[i].extend(batch.paths);full[i]|=batch.reconcile;
     counts[i].lost+=batch.lost.is_some() as usize;
     if batch.reconcile && (w.may_skip() || w.may_wait()){counts[i].skippable+=1;}
   }}
   if cfg!(target_os="macos") && hits.iter().enumerate().all(|(i,h)|full[i]||changes.iter().all(|c|h.iter().any(|p|Path::new(c).starts_with(p)))) {break;}
 }
 for i in 0..2{
   let n=&mut counts[i];n.steps+=1;n.full+=full[i] as usize;
   for p in changes{n.changes+=1;if !full[i]&&!hits[i].iter().any(|h|Path::new(p).starts_with(h)){
    n.miss+=1;if n.miss<=12{println!("MISS seed={seed} step={what} i={i} path={p} hints={:?}",hits[i]);}
   }}
 }
}
#[test]
fn random(){
 let mut counts=[Count::default(),Count::default()];let mut races=0;
 let seeds=std::env::var("SEEDS").unwrap().parse::<usize>().unwrap();
 for seed in 1..=seeds{
  let tmp=tempfile::tempdir().unwrap();let top=tmp.path().canonicalize().unwrap();let root=top.join("repo");let far=top.join("packages");
  let mut x=seed as u64;let mut draw=|n:u64|{x=x.wrapping_mul(6364136223846793005).wrapping_add(1);(x>>21)%n};
  for d in ["src","out/a/sub","out/b/sub","nest/.git","nest/n/sub","other","spare"]{fs::create_dir_all(root.join(d)).unwrap();}
  fs::create_dir_all(far.join("pkg")).unwrap();symlink(&far,root.join("node_modules")).unwrap();
  let mut names=vec!["out/a/sub/in","out/b/sub/in","out/later/sub/in","nest/n/sub/in","src/value"];
  if cfg!(target_os="linux"){names.push("node_modules/pkg/input");}
  for i in 1..names.len(){let j=draw(i as u64+1) as usize;names.swap(i,j);}
  let mut ws=[start(&root,spec(&[])),start(&root,spec(&names))];let mut now=0;
  for (i,p) in names.iter().enumerate(){
   let file=root.join(p);let dir=file.parent().unwrap();let parent=dir.parent().unwrap();
   let pending=root.join("src/guard");fs::write(&pending,"before").unwrap();
   let barrier=Barrier::new(3);let d=draw(115);let jitter=draw(60);let kind=draw(3);
   let t=std::time::Instant::now();let (b,e,l,r)=thread::scope(|s|{
    let one=s.spawn(||{barrier.wait();thread::sleep(Duration::from_micros(d));let l=t.elapsed();
     if p.starts_with("out/")||p.starts_with("nest/"){
      if parent.exists() && kind!=0 {fs::rename(parent,top.join(format!("old{i}"))).unwrap();}
      fs::create_dir_all(dir).unwrap();
     }
     fs::write(&file,"race").unwrap();(l,t.elapsed())});
    s.spawn(||{barrier.wait(); for _ in 0..4 {fs::write(&pending,"during").unwrap();thread::yield_now();}});
    barrier.wait();thread::sleep(Duration::from_micros(jitter));let b=t.elapsed();ws[0].update_for_run(spec(&names[..=i])).unwrap();let e=t.elapsed();
    let (l,r)=one.join().unwrap();(b,e,l,r)
   });races+=usize::from(b<r&&e>l);
   check(&mut ws,&mut now,&mut counts,seed,"race",&[p,"src/guard"]);
   fs::write(&file,"after").unwrap();check(&mut ws,&mut now,&mut counts,seed,"after",&[p]);
   let peer=dir.join("rename");fs::rename(&file,&peer).unwrap();check(&mut ws,&mut now,&mut counts,seed,"move-out",&[p]);
   fs::rename(&peer,&file).unwrap();check(&mut ws,&mut now,&mut counts,seed,"move-in",&[p]);
   fs::remove_file(&file).unwrap();check(&mut ws,&mut now,&mut counts,seed,"delete",&[p]);
   fs::write(&file,"made").unwrap();check(&mut ws,&mut now,&mut counts,seed,"create",&[p]);
   if p.starts_with("out/")||p.starts_with("nest/"){
    for j in 0..2{
     let new=top.join("pre");fs::create_dir_all(new.join("sub")).unwrap();fs::write(new.join("sub/in"),"pre").unwrap();
     fs::rename(parent,top.join(format!("away{i}-{j}"))).unwrap();
     if j==0 {symlink(&new,parent).unwrap(); fs::remove_file(parent).unwrap();}else{fs::write(parent,"file").unwrap();fs::remove_file(parent).unwrap();}
     fs::rename(new,parent).unwrap();check(&mut ws,&mut now,&mut counts,seed,"swap",&[p]);
     fs::write(&file,"swap").unwrap();check(&mut ws,&mut now,&mut counts,seed,"post-swap",&[p]);
    }
   }
   if p.starts_with("node_modules/"){
    let new=top.join("new");fs::create_dir_all(new.join("pkg")).unwrap();fs::write(new.join("pkg/input"),"pre").unwrap();
    symlink(new,top.join("newlink")).unwrap();fs::rename(top.join("newlink"),root.join("node_modules")).unwrap();
    check(&mut ws,&mut now,&mut counts,seed,"link",&[p]);fs::write(&file,"linked").unwrap();check(&mut ws,&mut now,&mut counts,seed,"retarget",&[p]);
   }
   let prior=names[draw((i+1) as u64) as usize];fs::write(root.join(prior),"prev").unwrap();check(&mut ws,&mut now,&mut counts,seed,"prior",&[prior]);
  }
 }
 println!("COUNTS seeds={seeds} overlaps={races} grown={:?} whole={:?}",counts[0],counts[1]);
}

// Independent, branch-only review probe. No daemon or real store.
use super::*;
use super::busy::now;

fn tick(e: &mut WorktreeEngine) { pump(e, now()); assert!(e.status().problem.is_none(), "{:?}",e.status()); }
fn wait(e: &mut WorktreeEngine, seconds:u64, mut done:impl FnMut(&WorktreeEngine)->bool)->bool {
 let start=Instant::now(); while !done(e) { tick(e); if start.elapsed().as_secs()>=seconds{return false} std::thread::sleep(Duration::from_millis(4)); } true
}
fn write_source(t:&Scratch, i:usize, n:u8) {t.write(&format!("f{i:02}.mjs"), &format!("export default {n};"));}
#[test]
#[ignore="review probe, GitHub only"]
fn review_a_sixty_files() {
 let shard:usize=std::env::var("SHARD").unwrap().parse().unwrap();
 let side=std::env::var("SIDE").unwrap();
 for mode in (shard%2)*6..(shard%2)*6+6 {
  let t=Scratch::new(&format!("review-{shard}-{mode}")); install(&t);
  fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
  t.write("squeal.config.json",r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"},"runner":{"tierSize":4,"backlogTierSize":64}}"#);
  t.write("vitest.config.mjs",r#"export default {test:{cache:false,include:['f*.test.mjs'],isolate:false,maxWorkers:2}};"#);
  for i in 0..60 {
   write_source(&t,i,1);
   let tail=if i==59 {format!(r#"import {{afterAll}} from 'vitest';import {{existsSync,writeFileSync}} from 'node:fs';afterAll(async()=>{{if(existsSync('../armed')){{writeFileSync('../entered','');await new Promise(r=>setTimeout(r,{}));}}}},15000);"#, 5500+(shard/2)*500)}else{String::new()};
   t.write(&format!("f{i:02}.test.mjs"),&format!("import {{it,expect}} from 'vitest';import n from './f{i:02}.mjs';it('f{i:02}',()=>expect(n).toBe(1));{tail}"));
  }
  crate::scratch::git(&t,&["add","-A"]);
  crate::scratch::git(&t,&["-c","user.name=test","-c","user.email=test@example.com","commit","-qm","initial"]);
  crate::scratch::git(&t,&["branch","other"]);
  let mut reg=t.reg(); reg.whole_listing=5;reg.long_listing=10;
  let mut e=WorktreeEngine::start(reg,Seed::default(),0).unwrap();
  assert!(wait(&mut e,25,|e|e.control().ready));
  let files:Vec<_>=e.status().files.into_iter().map(|f|f.file).collect(); assert_eq!(files.len(),60);
  fs::write(t.0.join("armed"),"").unwrap();
  e.request_backlog(&files).unwrap();
  assert!(wait(&mut e,25,|_|t.0.join("entered").exists()));
  // Start a listing beside the run, as an ordinary irrelevant edit does.
  let rev=e.control().revision;t.write("notes.txt","listing beside run");
  assert!(wait(&mut e,20,|e|e.control().ready&&e.control().revision>rev));
  assert!(e.control().executing, "background already ended before the edit");
  assert_eq!(e.active_tier().unwrap().kind, squeal_scheduler::Kind::Backlog);
  fs::remove_file(t.0.join("armed")).unwrap();
  let start=Instant::now(); write_source(&t,0,2);
  let delay=if (1..=8).contains(&mode){[500,1500,2500,4000][(mode-1)/2]}else{2500};
  let mut second=mode==0; let mut first_ms=None;let mut second_ms=None;
  let mut second_at=0; let mut late_cut=false; let mut partial=false;
  let ended=wait(&mut e,45,|e|{
   let ms=start.elapsed().as_millis() as u64;
   late_cut |= ms>=2500 && e.control().executing; partial |= e.partial_inventory();
   if !second && ms>=delay {
    match mode {
     1..=8=>write_source(&t,if mode%2==1{0}else{1},if mode%2==1{1}else{2}),
     9=>fs::remove_file(t.0.join("repo/f00.test.mjs")).unwrap(),
     10=>fs::rename(t.0.join("repo/f00.test.mjs"),t.0.join("repo/f60.test.mjs")).unwrap(),
     11=>crate::scratch::git(&t,&["switch","other"]), _=>()
    }
    second=true;second_at=ms;
   }
   let status=e.status();
   let current=|name:&str|status.files.iter().any(|f|f.file.path==name&&f.current);
   if first_ms.is_none()&&current("f00.test.mjs")&&e.control().revision>rev+1 {first_ms=Some(ms);}
   if second&&second_ms.is_none()&&current(if mode==10{"f60.test.mjs"}else if (1..=8).contains(&mode)&&mode%2==0{"f01.test.mjs"}else{"f00.test.mjs"}) {second_ms=Some(ms.saturating_sub(second_at));}
   second&&ms>delay+600&&e.control().ready&&!e.control().running&&!e.partial_inventory()&&status.files.iter().all(|f|f.current)
  });
  let duration=start.elapsed().as_millis();
  // Compare every final file with a separate, plain Vitest run.
  let status=e.status();
  e.shutdown().unwrap();
  let node=std::env::var("SQUEAL_NODE").unwrap();
  let vitest=concat!(env!("CARGO_MANIFEST_DIR"),"/../../../node_modules/vitest/vitest.mjs");
  let plain=Command::new(node).args([vitest,"run","--reporter=json","--outputFile=../plain.json"]).current_dir(t.0.join("repo")).output().unwrap();
  let value:squeal_json::Value=squeal_json::parse(&fs::read_to_string(t.0.join("plain.json")).unwrap()).unwrap();
  let mut mismatches=Vec::new();
  for r in value["testResults"].as_array().unwrap() {
   let name=std::path::Path::new(r["name"].as_str().unwrap()).file_name().unwrap().to_str().unwrap();
   let got=status.files.iter().find(|f|f.file.path==name);
   let expected=r["status"].as_str().unwrap()=="passed";
   let actual=got.and_then(|f|f.known.as_ref()).map(|k|k.states.iter().all(|s|s.outcome==Outcome::Pass));
   if actual!=Some(expected) {mismatches.push(format!("{name}:{expected}:{actual:?}"));}
  }
  println!("REVIEW_A side={side} shard={shard} mode={mode} ended={ended} duration_ms={duration} first_ms={first_ms:?} second_ms={second_ms:?} plain_exit={:?} late_cut={late_cut} partial={partial} files={} mismatches={mismatches:?}",plain.status.code(),status.files.len());
 }
}

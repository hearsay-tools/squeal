use super::*;
#[test]
#[ignore="review GitHub probe"]
fn review_outside_writer_stops() {
 let t=Scratch::new("review-writer");
 let mut e=scratch::start(&t,".tmp/\n",&[],&[".tmp/old"],"read('.tmp/old','old');await pause();");
 let mut last=0;
 for now in [0,120_000,240_000,270_000,3_870_000] {
  fs::write(t.0.join("gate"),"").unwrap();
  let _=fs::remove_file(t.0.join("entered"));
  until(||{ assert!(pump(&mut e,now).is_none());t.0.join("entered").exists() });
  // Another program, not the test, replaces the ignored file with equal bytes.
  let out=Command::new("/bin/sh").args(["-c","printf old > .tmp/new; mv .tmp/new .tmp/old"]).current_dir(t.0.join("repo")).output().unwrap();
  assert!(out.status.success());
  fs::remove_file(t.0.join("gate")).unwrap();
  let b=result(&mut e,now);let file=&b.files[0];
  println!("ENGINE writer at={now} decision={:?} transitions={:?}",file.decision,file.transitions);
  until(||{assert!(pump(&mut e,now).is_none());e.control().ready});
  let st=e.status();println!("ENGINE state current={} phase={:?} known={:?}",st.files[0].current,st.files[0].phase,st.files[0].known);
  last=now;
 }
 // The writer is now gone. An automatic retry would succeed; no source edit.
 let mut next=None;
 let end=Instant::now()+Duration::from_secs(3);
 while Instant::now()<end && next.is_none(){ next=pump(&mut e,last+3_600_000);std::thread::sleep(Duration::from_millis(5)); }
 println!("ENGINE writer_stopped result={:?}",next.as_ref().map(|b|b.files.iter().map(|f|f.decision).collect::<Vec<_>>()));
 if let Some(b)=next {assert_eq!(b.files[0].decision,Decision::Accepted);}
 e.shutdown().unwrap();
}

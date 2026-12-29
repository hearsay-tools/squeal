#[test]
fn review_r2_late_writer_and_cross_device_snapshot() {
 use std::{fs,io::Write};
 for cross in [false,true] {
  let src=RunLogs::create(Path::new("/tmp")).unwrap();
  let dst=RunLogs::create(Path::new(if cross {"/dev/shm"} else {"/tmp"})).unwrap();
  let mut writer=File::create(src.path.join("vitest.log")).unwrap();writer.write_all(b"before\n").unwrap();
  transfer(&src.dir,&dst.dir,"vitest.log").unwrap();
  let before=fs::read(dst.path.join("vitest.log")).unwrap();writer.write_all(b"late\n").unwrap();writer.flush().unwrap();
  let after=fs::read(dst.path.join("vitest.log")).unwrap();
  println!("RAW late_writer cross={cross} before={} after={} source_exists={}",before.len(),after.len(),src.path.join("vitest.log").exists());
  assert_eq!(before,b"before\n");
  assert_eq!(after,if cross {b"before\n".as_slice()}else{b"before\nlate\n".as_slice()});
  drop(writer);src.cleanup().unwrap();dst.cleanup().unwrap();
 }
}
#[test]
fn review_r2_transfer_cost() {
 use std::{fs,io::Write,time::Instant};
 for cross in [false,true] {for size in [1024usize,50*1024*1024] {for pair in 0..3 {
  let src=RunLogs::create(Path::new("/tmp")).unwrap();let dst=RunLogs::create(Path::new(if cross {"/dev/shm"}else{"/tmp"})).unwrap();
  let mut f=File::create(src.path.join("vitest.log")).unwrap();let block=vec![b'x';1024];for _ in 0..size/1024 {f.write_all(&block).unwrap();}drop(f);
  let c=rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);let t=Instant::now();transfer(&src.dir,&dst.dir,"vitest.log").unwrap();let wall=t.elapsed();let end=rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
  let cpu=(end.tv_sec-c.tv_sec)as f64+(end.tv_nsec-c.tv_nsec)as f64/1e9;
  let kept=fs::metadata(dst.path.join("vitest.log")).unwrap().len();assert_eq!(kept,size as u64);
  println!("RAW transfer cross={cross} size={size} pair={pair} wall_ms={:.6} cpu_s={cpu:.9} kept={kept}",wall.as_secs_f64()*1000.);
  src.cleanup().unwrap();dst.cleanup().unwrap();
 }}}
}

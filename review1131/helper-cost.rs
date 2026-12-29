#[test]
fn review1131_copy_cost_and_limits() {
 use std::{fs,io::Write,time::Instant};
 for pair in 0..3 {
  for bytes in [1024,50*1024*1024,500*1024*1024] {
   let root=RunLogs::create(&std::env::temp_dir()).unwrap();
   let mut file=fs::File::create(root.path.join("vitest.log")).unwrap();
   let chunk=vec![b'x';1024];
   for _ in 0..bytes/1024 {file.write_all(&chunk).unwrap();}
   drop(file);
   let dst=private(&root.dir,"archive",true).unwrap();
   let t=Instant::now();save(&root.dir,&dst,Level::Root,&mut 8192).unwrap();
   println!("RAW archive pair={pair} bytes={bytes} ms={:.3} retained={}",t.elapsed().as_secs_f64()*1000.,fs::metadata(root.path.join("archive/vitest.log")).unwrap().len());
   root.cleanup().unwrap();
  }
 }
}
#[test]
fn review1131_archive_static_guards() {
 use std::{fs,os::unix::fs::symlink};
 let root=RunLogs::create(&std::env::temp_dir()).unwrap();
 for id in ["", ".", "..", "../sibling", "two/parts"] { assert!(private(&root.dir,id,true).is_err(),"{id}"); }
 let outside=RunLogs::create(&std::env::temp_dir()).unwrap();
 fs::write(outside.path.join("sentinel"),"keep").unwrap();
 symlink(&outside.path,root.path.join("linked")).unwrap();
 assert!(private(&root.dir,"linked",false).is_err());
 let project=root.path.join("node-test/p");fs::create_dir_all(&project).unwrap();
 fs::write(project.join("stdout-0.log"),"real").unwrap();
 symlink(outside.path.join("sentinel"),project.join("stderr-0.log")).unwrap();
 fs::hard_link(outside.path.join("sentinel"),project.join("stdout-1.log")).unwrap();
 fs::write(project.join("graph-0.json"),"not output").unwrap();
 let dst=private(&root.dir,"archive",true).unwrap();save(&root.dir,&dst,Level::Root,&mut 8192).unwrap();
 let archived=root.path.join("archive/node-test/p");
 assert_eq!(fs::read_to_string(archived.join("stdout-0.log")).unwrap(),"real");
 assert_eq!(fs::read_dir(archived).unwrap().count(),1);
 assert_eq!(fs::read_to_string(outside.path.join("sentinel")).unwrap(),"keep");
 println!("RAW static_archive cases=10 pass=10");root.cleanup().unwrap();outside.cleanup().unwrap();
}

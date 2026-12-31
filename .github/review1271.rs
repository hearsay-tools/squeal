use squeal_code_pass::{count::{Language,count_file,COUNTER_VERSION},pass::{Pass,Read,Source,Policy},store::Store};
use squeal_keys::files::{ObjectFormat::Sha1,worktree_id};
use std::{fs,env,path::Path,time::Instant,collections::BTreeMap};
fn io()->u64 { fs::read_to_string("/proc/thread-self/io").unwrap().lines().find_map(|s|s.strip_prefix("rchar: ")).unwrap().parse().unwrap() }
fn clear(db:&Store) {db.connection().execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA shrink_memory;").unwrap();}
fn main(){
 let k=env::args().nth(1).unwrap();let k=k.as_str();
 let path=env::current_dir().unwrap();let w=worktree_id(path.to_str().unwrap());
 let db=Store::create_scratch(Path::new(".git/squeal")).unwrap();let conn=db.connection();
 let mut p=Pass::new(&w,Sha1);let mut files=BTreeMap::new();let mut cfg=Policy{threshold:1,..Default::default()};
 let many=k.starts_with("tiny")||k=="other";let perf=k.starts_with("tiny")||k=="large";
 if perf {
  for i in 0..if many {20} else {5000} {files.insert(format!("p{i:05}.ts"),format!("export const value = {i};\n"));}
 } else if k!="empty" {
  for name in ["one.ts","two.ts","three.js"] {files.insert(name.into(),"export function pick(x){return x?1:0}\n".to_string());}
  files.insert("real.py".into(),"def choose(x):\n    if x: return 1\n    return 0\n".into());
  files.insert("other.ts".into(),"const foo=()=>77;\n".into());
  files.insert("broken.ts".into(),"function broken( {\n".into());
  if k=="big" {files.insert("large.js".into()," ".repeat(524289));}
 }
 conn.execute_batch("BEGIN").unwrap();
 for (name,body) in &files {
  let src=Source::bytes(body.as_bytes(),Sha1);p.update(name,Some(src.clone()),7);
  if !perf {fs::write(name,body).unwrap();}
  if k=="none" || (k=="some" && name!="one.ts" && name!="real.py") {continue;}
  let mut count=count_file(body,Language::of(name).unwrap(),Some(&src.blob));
  if k=="old" {count.counter_version=COUNTER_VERSION-1;}
  if name=="three.js" && (k=="languages"||k=="plant") {count.functions[0].complexity=if k=="plant" {17} else {8};}
  db.put_count(&count,100).unwrap();
 }
 if k=="bad" {conn.execute_batch("UPDATE counts SET functions='[broken' WHERE language='javascript'").unwrap();}
 if k=="unrelated" {conn.execute_batch("INSERT INTO counts SELECT blob,'javascript',counter_version,'broken',errors,1 FROM counts WHERE language='python'").unwrap();}
 if k=="big" {conn.execute_batch("UPDATE counts SET errors='broken' WHERE language='javascript' AND functions='[]'").unwrap();}
 if perf {conn.execute_batch("UPDATE counts SET functions='[' || printf('%*s',4606,'') || ']'").unwrap();}
 if many {
  let width=match k {"tiny-short"=>320,"tiny-mid"=>900,_=>4608};
  let mut add=conn.prepare("INSERT INTO counts VALUES(?,'typescript',6,?,'[]',80)").unwrap();
  let mut row=conn.prepare("INSERT INTO files VALUES(?,?,?,'typescript',6,32,1,0)").unwrap();
  let fill=format!("[{}]"," ".repeat(width-2));
  for n in 0..50000 {
   let s=Source::bytes(format!("export const extra = {n};").as_bytes(),Sha1);
   add.execute([&s.blob,&fill]).unwrap();row.execute([format!("peer{}",n%10),format!("other{n}.ts"),s.blob]).unwrap();
  }
 }
 conn.execute_batch("COMMIT").unwrap();clear(&db);
 let size=fs::metadata(db.path()).unwrap().len();
 let mut reads=Vec::new();let bytes=io();let clock=Instant::now();
 let ans=p.run(&db,&cfg,7,200,|f|{reads.push(f.to_string());Read::Bytes(files[f].as_bytes().to_vec())});
 let time=clock.elapsed().as_secs_f64();let used=io()-bytes;reads.sort();
 println!("PASS {ans:?} reads={reads:?}");
 if perf {
  assert_eq!(ans.unwrap().unwrap().counted,0);assert!(reads.is_empty());
  let mut q=Pass::new("new-peer",Sha1);for (f,b) in &files {q.update(f,Some(Source::bytes(b.as_bytes(),Sha1)),7);}
  clear(&db);let a=conn.unchecked_transaction().unwrap();let cursor=q.read(&a).unwrap();a.commit().unwrap();let plan=q.plan(cursor,&cfg,7,200).unwrap();let bytes=io();let start=Instant::now();let tx=conn.unchecked_transaction().unwrap();let snap=plan.read(&tx).unwrap();tx.commit().unwrap();let span=start.elapsed().as_secs_f64();let got=io()-bytes;drop(snap);
  println!("TIMING {size} {used} {time:.7} {got} {span:.7}");
 }
 if k=="rounds" {
  cfg.threshold=4;println!("RECOUNT {:?}",p.run(&db,&cfg,8,210,|_|panic!("unexpected read")));
  cfg.exclude.push("**/*.py".into());println!("INCLUDE {:?}",p.run(&db,&cfg,9,220,|_|panic!("unexpected read")));
  let new=b"function next(x){return x||3}";fs::write("one.ts",new).unwrap();p.update("one.ts",Some(Source::bytes(new,Sha1)),10);println!("EDIT {:?}",p.run(&db,&cfg,10,230,|_|Read::Bytes(new.to_vec())));
 }
 clear(&db);
}

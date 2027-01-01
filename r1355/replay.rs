use squeal_code_pass::{crap::{Step,Loader,Condition,Names},store::{Store,CoverageRecord}};
use std::{path::Path,sync::Arc,collections::HashMap};
fn main()->Result<(),Box<dyn std::error::Error>> {
 let p=std::env::args().nth(1).unwrap();let target=std::env::args().nth(2).unwrap();let dir=Path::new(&target);
 let src=Store::create_scratch(&dir.join("src"))?; let dst=Store::create_scratch(dir)?;
 for (db,tables) in [(&src,&["coverage","coverage_parts"][..]),(&dst,&["files","counts"][..])] {
  db.connection().execute("attach database ? as inp",[&p])?;
  for table in tables {db.connection().execute_batch(&format!("insert into main.{table} select * from inp.{table}"))?;}
 }
 let w:String=dst.connection().query_row("select worktree_id from files group by 1 order by count(*) desc limit 1",[],|r|r.get(0))?;
 let mut names=Names::default();let mut slots=HashMap::<String,usize>::new();
 let mut inputs=Vec::new();let mut stream=std::io::BufWriter::new(std::fs::File::create(dir.join("raw"))?);
 let mut q=src.connection().prepare("select result_key,provider_version,recorded_at from coverage order by 1,2")?;
 let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?)))?.collect::<Result<Vec<_>,_>>()?;
 for (i,(k,v,at)) in rows.iter().enumerate(){
  use std::io::Write;
  let raw=src.coverage(k,*v)?.unwrap();stream.write_all(k.as_bytes())?;stream.write_all(&raw)?;
  let rec=CoverageRecord::decode(&raw).unwrap();dst.put_parts(k,*v,&rec,*at)?;
  assert!(dst.coverage(k,*v)?.unwrap()==raw);
  let mut walk:Vec<usize>=Vec::new();for f in &rec.sources{let n=slots.len();let x=*slots.entry(f.path.clone()).or_insert_with(||{names.set(n,&f.path);n});walk.push(x);}
  inputs.push((format!("test/{i}.test.mjs"),k,Arc::new(walk)));
 }
 let mut step=Step::new(&w,3,2000000000000,30.);step.names=Arc::new(names);
 for (path,k,walk) in &inputs{step.tests.push(Loader{project:"app",test_path:path,runner:Some("vitest"),condition:Condition::Ready(k),until:None,walk:walk.clone()});}
 let first=step.run(&dst)?;let mut next=Step::new(&w,4,2000000000010,31.);next.names=step.names.clone();next.tests=step.tests.clone();let second=next.run(&dst)?;
 println!("REPLAY {} keys {} paths {first:?} {second:?}",inputs.len(),slots.len());
 assert!(inputs.len()>=1000 && slots.len()>100 && !first.counting && !second.counting && second.judged>0);
 Ok(())
}

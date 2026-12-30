#[test]
fn combined_review_260() -> io::Result<()> {
 fixture("regroup", |root, listing, ledger, watch, read| {
  let closure = |name:&str,paths:&[&str]| Closure {test_file: TestFileRef::new("app",name),paths:paths.iter().map(|&s|s.into()).collect(),imports:None,globs:None,own_walk:true,packages:None};
  for p in ["u","v","w","x","y","z","one","two","both"] {fs::write(root.join(p),"0")?;}
  let mut keys=Keying::default(); let mut rng=260u64; let mut draw=|| {rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1); (rng>>32) as usize};
  let (mut n,mut partial,mut hits,mut smaller)=(0,0,0,0);
  for step in 0..800 {
   let p=[".git/HEAD",".git/config","one","two","both","t","u","both",""][draw()%9];let x=draw()%2;
   if !p.is_empty() {let bytes=match p {".git/HEAD"=>format!("ref: refs/heads/r{x}\n"),".git/config"=>format!("[test]\n\tvalue = {x}\n"),_=>x.to_string()};fs::write(root.join(p),bytes)?;}
   let mut rows=vec![closure("t",&["one","both"]),closure("u",&["two","both"]),closure("v",&[".git/HEAD","one"]),closure("w",&[".git/HEAD",".git/config","both"]),closure("x",&[".git/config","two"]),closure("y",&["both"]),closure("z",&[if draw()%3==0 {"one"}else{"two"}])];
   let whole=draw()%4!=0;
   if !whole {partial+=1;}
   rows.rotate_left(draw()%7);
   if !whole || draw()%3==0 {rows.truncate(1+draw()%6);if whole {smaller+=1;}}
   let read=Observation{closures:&rows,..read};
   let mut refresh=|keys:&mut Keying|->io::Result<Index>{
    for _ in 0..4 {
     let batch=Batch{paths:vec![],lost:None,reconcile:true};let pass=listing.stage(ledger,watch,&batch,100,1000)?;listing.accept(ledger,pass)?;
     if let Some(idx)=keys.refresh_for(ledger,listing,&read,&mut [],whole)?{return Ok(idx);}
    }panic!("did not settle")
   };
   let warm=refresh(&mut keys)?;let cold=refresh(&mut Keying::default())?;
   if whole {hits+=keys.memo.hits;}
   for row in rows.iter(){let a=warm.get(ledger,&row.test_file);let b=cold.get(ledger,&row.test_file);assert!(a.is_some() && a==b,"step {step} {:?}",row.test_file);n+=1;}
  }
  println!("TABLE 800 passes, {partial} partial, {smaller} reduced whole, {hits} memo hits, {n} comparisons");assert!(hits>0);Ok(())
 })
}

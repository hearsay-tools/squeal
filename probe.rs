use super::*;
use crate::{scratch::Scratch,writer::{Job,Priority,Writer,Writers,Completion}};
use squeal_store::StoreKind;
use std::{fs,os::unix::fs::PermissionsExt,time::Duration};
use sha2::{Sha256,Digest};
const IDS:[&str;3]=["a","b","c"];
struct Rig {conn:Connection, writer:Writer, pool:Writers, _tmp:tempfile::TempDir}
fn rig()->Rig {
 let tmp=tempfile::tempdir().unwrap();let root=tmp.path().canonicalize().unwrap();
 fs::set_permissions(&root,fs::Permissions::from_mode(0o700)).unwrap();
 crate::common::git(&root,&["init","-q"]);
 let s=Scratch::initialize(&root).unwrap();let pool=Writers::open(&s).unwrap();
 let writer=pool.writer(StoreKind::Main);let conn=Connection::open(s.database(StoreKind::Main).unwrap()).unwrap();
 Rig{conn,writer,pool,_tmp:tmp}
}
fn apply(w:&Writer,id:&'static str,fail:usize,f:impl Fn(&Transaction<'_>)->Result<()>+Send+'static){
 let job=Job::new(id,Priority::Reconcile,move |tx|{
    own::LIMITS.set((0,0));f(tx)?;
    if fail==1{return Err(rusqlite::Error::InvalidQuery)}
    if fail==2{tx.execute_batch("CREATE TEMP TABLE parent(id INTEGER PRIMARY KEY);CREATE TEMP TABLE child(id INTEGER REFERENCES parent(id) DEFERRABLE INITIALLY DEFERRED); INSERT INTO child VALUES(1);")?;}
    Ok(())
 });
 match (fail,w.submit(job).unwrap().wait_until(Instant::now()+Duration::from_secs(60))){
 (0,Completion::Committed(()))=>(),
 (1,Completion::RolledBack{error,..})=>assert!(error.to_string().contains("Query is not read-only")||error.to_string().contains("Invalid query")||error.to_string().contains("invalid query")||error.to_string().contains("InvalidQuery")||error.to_string().contains("not valid"),"{error:?}"),
 (2,Completion::RolledBack{error,..})=>assert!(error.to_string().contains("FOREIGN KEY"),"{error:?}"),
 bad=>panic!("unexpected outcome {bad:?}")}
}
fn make(id:&str,state:[usize;5],at:i64,mixed:bool)->Inventory{
 let mut inv=listing(id,5);inv.revision=at;inv.at=if mixed{at}else{777};
 for (i,k) in state.into_iter().enumerate(){
 let dep=format!("h{k}");let row=inv.files.get_mut(&file(i)).unwrap();
 row.key=Some(format!("slot{i}-{}",if mixed&&i==4{k%2}else{k}));
 row.paths=format!(r#"["{dep}","t{i}"]"#).into();
 row.walk=walks::view(id,"k",&dep).files.remove(&walks::file()).unwrap().walk;
 if mixed&&i==3&&k%3==1{row.has_view=false;}
 }
 inv
}
fn lose(tx:&Transaction<'_>,kind:usize,id:&str,i:usize)->Result<()>{match kind{
 1=>{results::invalidate_files(tx,id,&[file(i)])?;},
 2=>{results::invalidate(tx,id,None)?;results::settle(tx,id)?;},
 3=>{results::invalidate(tx,id,None)?;},
 4=>{tx.execute("DELETE FROM main.test_file_keys WHERE worktree_id=?",[id])?;own::gone(id);},_=>()};Ok(())}
const TABLES:[&str;10]=["test_file_imports","test_file_list_walks","test_files","test_file_keys","test_file_list_package_views","test_file_own_walks","environments","environment_walks","worktree_environment_hashes","test_file_closure_paths"];
fn run(mixed:bool){
 let mut digest=Sha256::new();let mut diffs=[0;10];let mut events=[0;20];let mut count=0;
 let plant=std::env::var_os("PLANT").is_some();
 for seed in 1u64..=200{
 let mut dice=sequence::Dice(seed.wrapping_mul(0x9861a79ccd451213));let mut state=[[0;5],[1;5],[2;5]];
 let pair=[rig(),rig()];
 for step in 0..40{
 let who=if step<3{step}else{dice.roll(3)};let peer=(who+1+dice.roll(2))%3;
 let i=dice.roll(5);let event=if step<3{0}else{dice.roll(20)};events[event]+=1;
 let id=IDS[who];let other=IDS[peer];let mut fail=0;
 match event {1=>state[who][i]=dice.roll(8),2=>state[who]=state[peer],3=>state[who]=[dice.roll(7);5],4=>fail=1,5=>fail=2,6=>fail=1,7=>fail=2,_=>()}
 let inv=Arc::new(make(id,state[who],1000+step as i64,mixed));
 for (idx,r) in pair.iter().enumerate(){
 let inv=inv.clone();let cold=idx==1;
 match event{
 8=>{r.conn.execute("DELETE FROM test_file_imports WHERE path=?",[format!("t{i}")]).unwrap();},
 9=>{r.conn.execute("UPDATE test_file_imports SET imports=x'01' WHERE path=?",[format!("t{i}")]).unwrap();},
 10=>{r.conn.execute("DELETE FROM test_file_list_walks WHERE path=?",[format!("t{i}")]).unwrap();},
 11..=14=>apply(&r.writer,other,0,move|tx|lose(tx,event-10,other,i)),_=>()}
 apply(&r.writer,id,fail,move|tx|{
 // A control for the two additions, retaining prior policy and sweep candidates, plus a separate fully cold mirror pass.
 if cold { if mixed { COLD_RESET } else { mirror::swap(Default::default()); } }
 if !mixed||event==19||event==14||event==6||event==7{mirror::age();}
 if (15..=18).contains(&event){lose(tx,event-14,other,i)?;}
 if event==6||event==7{lose(tx,2,id,i)?;inv.sweep_all(tx)?;}
 else if event==4||event==5{inv.prepare(tx,0,super::super::super::parts::far())?;}
 else {inv.replace(tx)?;}
 Ok(())});
 }
 count+=1;
 for (n,t) in TABLES.iter().enumerate(){let sql=format!("SELECT * FROM main.{t} ORDER BY 1,2,3");
 let x=sequence::rows(&pair[0].conn,&sql);let y=sequence::rows(&pair[1].conn,&sql);
 digest.update(format!("{x:?}"));if x!=y{diffs[n]+=1;if diffs[n]==1{println!("DIFFERENCE mixed={mixed} seed={seed} step={step} event={event} table={t} warm={} cold={} first warm-only {:?} cold-only {:?}",x.len(),y.len(),x.iter().find(|r|!y.contains(r)),y.iter().find(|r|!x.contains(r)));}
 if plant{panic!("PLANTED DETECTED");}}
 }
 }
 for r in pair{r.pool.close().unwrap();}
 }
 println!("WRITER mixed={mixed} steps={count} events={events:?} diffs={diffs:?} warm={:x}",digest.finalize());
 assert_eq!(diffs,[0;10]);
}
#[test] fn review1268_random(){run(true)}
#[test] fn review1268_empty(){run(false)}
#[test] fn review1268_edges(){
 for kind in 1..=3{for together in [true,false]{let r=rig();
 for (n,id) in ["a","b"].into_iter().enumerate(){apply(&r.writer,id,0,move|tx|{make(id,[n;5],700+n as i64,false).replace(tx)?;Ok(())});}
 if !together{apply(&r.writer,"b",0,move|tx|lose(tx,kind,"b",2));}
 apply(&r.writer,"a",0,move|tx|{if together{lose(tx,kind,"b",2)?;} make("a",[0;5],710,false).replace(tx)?;Ok(())});
 let got:String=r.conn.query_row("SELECT group_concat(updated_by,'' ORDER BY path) FROM test_files",[],|r|r.get(0)).unwrap();
 assert_eq!(got,["","bbabb","aaaaa","bbbbb"][kind],"kind={kind} together={together}");r.pool.close().unwrap();}}
 for fail in [1,2]{let r=rig();
 apply(&r.writer,"a",0,|tx|{make("a",[0;5],100,false).replace(tx)?;Ok(())});
 apply(&r.writer,"a",fail,|tx|{lose(tx,2,"a",0)?;mirror::age();make("a",[0;5],101,false).sweep_all(tx)?;assert_eq!(walks::count(tx,"SELECT count(*) FROM test_file_imports"),0);Ok(())});
 assert_eq!(sequence::rows(&r.conn,"SELECT * FROM test_file_imports").len(),5);
 apply(&r.writer,"a",0,|tx|{make("a",[0;5],102,false).replace(tx)?;Ok(())});
 assert_eq!(sequence::rows(&r.conn,"SELECT * FROM test_file_imports").len(),5);r.pool.close().unwrap();}
 println!("EDGE 6 peer cases and 2 aborted sweeps");
}
#[test] fn review1268_cost(){
 for n in [1,5]{let r=rig();let mut invs=Vec::new();
 for j in 0..n{let id=["a","b","c","d","e"][j];let mut inv=listing(id,2100);
 let names=(0..560).map(|i|format!("{:x}",Sha256::digest(format!("tree{j}dep{i}")))).collect::<Vec<_>>();
 let raw=format!(r#"[["t",["{}"],[]]]"#,names.join("\",\""));
 let pack=Arc::new(Packed{hash:squeal_keys::walk::walk_hash(raw.as_bytes()),bytes:miniz_oxide::deflate::compress_to_vec(raw.as_bytes(),3)});
 println!("SIZE graph={} list={}",pack.bytes.len(),names[..360].join("\",\"").len());
 let mut ledger=squeal_engine::revision::Ledger::default();let mut made=made::Made::default();
 let ids=names[..360].iter().map(|name|ledger.intern(name.as_bytes()).unwrap()).collect::<Vec<_>>();
 for f in inv.files.keys(){let mut list=ids.clone();list.push(ledger.intern(f.path.as_bytes()).unwrap());made.learn(&ledger,f,squeal_engine::keying::ClosureList::probe(list)).unwrap();}
 for (f,row) in &mut inv.files{row.paths=made.paths(f);row.key=Some(format!("commit{j}-{}",f.path));row.walk=Some(pack.clone());}
 invs.push(Arc::new(inv));}
 for inv in &invs{let inv=inv.clone();apply(&r.writer,"a",0,move |tx|{inv.replace(tx)?;Ok(())});}
 let mut times=vec![];
 for k in 0..9{let inv=invs[0].clone();let now=Instant::now();apply(&r.writer,"a",0,move |tx|{let before=tx.total_changes();inv.replace(tx)?;assert_eq!(before,tx.total_changes());Ok(())});let us=now.elapsed().as_micros();if k>1{times.push(us)}}
 times.sort();println!("COST trees={n} files=2100 us={times:?} median={}",times[3]);r.pool.close().unwrap();}
}
#[test] fn review1268_variants(){
 let r=rig();apply(&r.writer,"a",0,|tx|{
 for k in 0..=200{let inv=walks::view("a","unchanged",&format!("dep{k}"));inv.replace(tx)?;}
 let m=Mirror::take(tx)?;
 println!("VARIANTS rows={} counts={:?}",walks::count(tx,"SELECT count(*) FROM test_file_imports"),COUNTS);
 m.keep(tx)?;Ok(())});r.pool.close().unwrap();
}

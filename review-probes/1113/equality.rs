//! Independent review probes. Kept outside the product after execution.
use super::*;
use std::fs;
use crate::inventory::replay::History;
use crate::writer::Effect;
use squeal_engine::keying::GlobListings;
use squeal_json::{array, object};
use rusqlite::Connection;

fn db() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    let sql = include_str!("../../../../../test/contracts/store/schema.sql");
    db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap()).unwrap();
    db
}
fn report(r: u64, n: usize) -> inventory::Delta {
    let project = ["", "pkg.one", "app"][r as usize % 3];
    let file = ["a.test.js", "b.test.js", "😀.test.js"][(r as usize / 3) % 3];
    let path = format!("p{n}_{}", r % 13);
    let dir = format!("d{n}_{}", r % 7);
    let row = object!{"testFile"=>object!{"project"=>project,"path"=>file},
        "paths"=>array![&path, &path, "../unusable"], "direct"=>array![format!("direct-{path}")],
        "modules"=>array![format!("module-{path}")],"directories"=>array![&dir],"recursive"=>array![&dir]};
    let report = object!{"observed"=>array![row], "environmentObserved"=>array![object!{"project"=>project,"paths"=>array![format!("setup-{path}")]}]};
    inventory::Delta::new(Some(&report),vec![GlobListings{project:project.into(),module:"glob.js".into(),listings:vec![format!("{dir}/")]}]).unwrap()
}
fn publish(writer: &Writer, d: inventory::Delta, fail: bool) -> bool {
    Request::new(Job::journal("publisher",Priority::Reconcile,move |tx,_| {
        let (g,t,s) = shared::publish(tx,"publisher",&d,None)?;
        if fail { return Err(rusqlite::Error::InvalidQuery); }
        Ok((g,Effect::Verified.and_taken(t,s)))
    })).wait(writer).is_ok()
}
struct Mirror {
    db: Connection,
    stamp: u64,
    origin: Arc<()>,
    imports: i64,
}
impl Mirror {
    fn new() -> Self { Self{db:db(),stamp:0,origin:Arc::default(),imports:-1} }
    fn apply(&mut self, reports: &[Arc<inventory::Shared>], reset: bool) {
        let tx=self.db.transaction().unwrap();
        if reset { tx.execute_batch("DELETE FROM meta; DELETE FROM imports").unwrap(); }
        for s in reports {
            inventory::Delta::new(s.observed.as_ref(),s.globs.clone()).unwrap().merge(&tx).unwrap();
        }
        tx.commit().unwrap();
    }
    fn catch(&mut self, history:&Arc<History>, full:&Arc<inventory::Shared>, imports:i64, stats:&mut [usize;3]) {
        if self.stamp==full.stamp && Arc::ptr_eq(&self.origin,&history.origin) && self.imports==imports { return; }
        let steps = if Arc::ptr_eq(&self.origin,&history.origin) && self.imports==imports {
            history.since(self.stamp,full.stamp).ok()
        } else {None};
        match steps {
            Some(steps)=>{ stats[0]+=steps.len(); self.apply(&steps,false); }
            None=>{ stats[1]+=1; self.apply(&[full.clone()],true); }
        }
        self.stamp=full.stamp;self.origin=history.origin.clone();self.imports=imports;
    }
    fn verify(&mut self,full:&inventory::Shared) {
        let tx=self.db.transaction().unwrap();let got=inventory::load(&tx).unwrap();
        assert_eq!(got.observed,full.observed);assert_eq!(got.globs,full.globs);
    }
    fn fork(&self)->Self {
        let copy=db();
        let mut stmt=self.db.prepare("SELECT key,value FROM meta").unwrap();
        for row in stmt.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).unwrap() {
            let (k,v)=row.unwrap();copy.execute("INSERT INTO meta VALUES(?,?)",[k,v]).unwrap();
        }
        Self{db:copy,stamp:self.stamp,origin:self.origin.clone(),imports:self.imports}
    }
}
#[test]
fn review_1113_equality_2000_sequences() {
    let tmp=tempfile::tempdir().unwrap();let root=tmp.path().canonicalize().unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&root,fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root,&["init","-q"]);
    let scratch=Scratch::initialize(&root).unwrap();let writers=writer::Writers::open(&scratch).unwrap();
    let writer=writers.writer(StoreKind::Main);
    let foreign=Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
    let mut random=0x9e3779b97f4a7c15u64;
    let mut totals=[0usize;3];
    let start:usize=std::env::var("REVIEW_FROM").unwrap_or("0".into()).parse().unwrap();
    let count:usize=std::env::var("REVIEW_COUNT").unwrap_or("2000".into()).parse().unwrap();
    random ^= (start as u64).wrapping_mul(0x517cc1b727220a95);
    let mut next=|| {random^=random<<13;random^=random>>7;random^=random<<17;random};
    for sequence in start..start+count {
        Request::new(Job::new("reset",Priority::Ledger,|tx|tx.execute_batch("DELETE FROM meta; DELETE FROM imports"))).wait(&writer).unwrap();
        let mut peers:[Option<Mirror>;4]=std::array::from_fn(|_|Some(Mirror::new()));
        let mut imports=0i64;let mut stats=[0usize;3];
        for step in 0..32 {
            let r=next();
            match step {
                2=>{assert!(!publish(&writer,report(r,step),true));},
                5=>{Request::new(Job::new("unknown",Priority::Ledger,|tx|tx.execute("INSERT OR REPLACE INTO meta VALUES('unknown','value')",[]))).wait(&writer).unwrap();},
                8=>{let tx=foreign.unchecked_transaction().unwrap();report(r,step).merge(&tx).unwrap();tx.commit().unwrap();},
                11=>{imports+=1;Request::new(Job::new("transfer",Priority::Ledger,|tx|tx.execute_batch("INSERT OR REPLACE INTO imports VALUES('review-transfer','{}','hash',1); INSERT OR REPLACE INTO meta VALUES('observedStartup.imported','[\"from-transfer\"]')"))).wait(&writer).unwrap();},
                14=>{let row=object!{"testFile"=>object!{"project"=>"app","path"=>"a.test.js"},"directories"=>array!["a.test.js/forget"],"forgotten"=>object!{"mark"=>"a.test.js/forget","paths"=>array!["../unusable"]}};
                    assert!(publish(&writer,inventory::Delta::new(Some(&object!{"observed"=>array![row]}),vec![]).unwrap(),false));},
                17=>{peers[3]=None;assert!(publish(&writer,report(r,step),false));},
                18=>{peers[3]=Some(Mirror::new());assert!(publish(&writer,report(r,step),false));},
                20=>{Request::new(crate::registration::notes::remote("publisher","remote-summary:publisher".into(),"safe".into())).wait(&writer).unwrap();},
                _=>{assert!(publish(&writer,report(r,step),false));},
            }
            let (history,full)=writer::snapshot(&scratch,StoreKind::Main,|tx|Ok((History::at(tx),Arc::new(inventory::load(tx)?)))).unwrap();
            for (p,peer) in peers.iter_mut().enumerate() {
                let Some(peer)=peer else{continue};
                // Resting readers keep their cursor; audit its projected wake at every step.
                let wake=step==31 || (p!=2 && r.rotate_right(p as u32*7)%4==0);
                if wake {peer.catch(&history,&full,imports,&mut stats);peer.verify(&full);}
                else {let mut projected=peer.fork();projected.catch(&history,&full,imports,&mut stats);projected.verify(&full);}
                stats[2]+=1;
            }
        }
        assert!(stats[0]>0,"sequence must actually replay");
        eprintln!("EQUALITY,{sequence},{},{},{}",stats[0],stats[1],stats[2]);
        for i in 0..3{totals[i]+=stats[i];}
    }
    eprintln!("EQUALITY_TOTAL,{count},{},{},{}",totals[0],totals[1],totals[2]);
    writers.close().unwrap();
}

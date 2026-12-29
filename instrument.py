from pathlib import Path as P
import sys
out=P(sys.argv[1]) if len(sys.argv)>1 else P('rust/crates/squeal-engine')
a=P('rust/crates/squeal-engine');s='src/'
def replace(f,*pairs):
 orig=(a/f).read_text()
 for k,v in pairs:
  assert orig.count(k)==1,(f,k,orig.count(k));orig=orig.replace(k,v)
 (out/f).parent.mkdir(exist_ok=True,parents=True);(out/f).write_text(orig)
replace('Cargo.toml',('features = ["fs"]','features = ["fs", "time"]'))
replace(s+'lib.rs',('pub mod assembly;',r'''pub mod assembly;
mod p1153 {
    use std::{cell::{Cell,RefCell},io::Write,collections::BTreeMap};
    use crate::{keying::FileKey,paths::PathId};
    thread_local! {
        pub static HITS: Cell<usize> = Cell::new(0);
        pub static PREV: RefCell<BTreeMap<(String,PathId),FileKey>> = RefCell::new(BTreeMap::new());
        pub static OBS: RefCell<BTreeMap<(String,PathId),String>> = RefCell::new(BTreeMap::new());
        pub static DISK: RefCell<Vec<u8>> = RefCell::new(vec![]);
        pub static PLAN: RefCell<String> = RefCell::new(String::new());
        pub static GLOBAL: RefCell<String> = RefCell::new(String::new());
        pub static WALK: RefCell<BTreeMap<(String,String),String>> = RefCell::new(BTreeMap::new());
    }
    pub fn cpu()->i64 {let c=rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime); c.tv_sec as i64*1_000_000_000+c.tv_nsec as i64}
    pub fn log(root:&std::path::Path,event:&str){
       let t=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros();
       let row=format!("{} {} {}\n", t, root.file_name().unwrap().to_string_lossy(),event);
       std::fs::OpenOptions::new().append(true).create(true).open("/tmp/trace1153").unwrap().write_all(row.as_bytes()).unwrap();
    }
}'''))
replace(s+'assembly/mod.rs',('#[derive(PartialEq, Eq)]\nenum State', '#[derive(Debug,PartialEq, Eq)]\nenum State'),('    pub fn reconcile(&mut self) {','''    #[track_caller]
    pub fn reconcile(&mut self) {
        crate::p1153::log(self.listing.root(), &format!("request {:?} {}", self.state, std::panic::Location::caller()));'''))
replace(s+'assembly/learn.rs',('if growth.shared || !self.can_grow_files() {','''crate::p1153::log(self.listing.root(), &format!("peer {:?} {} {}", self.state,growth.shared,growth.files.len()));
        if growth.shared || !self.can_grow_files() {'''),('if merged {','''crate::p1153::log(self.listing.root(), &format!("restore {:?} {} {}", self.state,merged,files.len()));
        if merged {'''),('let growth = growth.any() && !known;', '''crate::p1153::log(self.listing.root(), &format!("own {:?} {} {} {}", self.state,known,shared,growth.files.len()));
        let growth = growth.any() && !known;'''))
replace(s+'assembly/later.rs',('self.later.began = Some(now);','self.later.began = Some(now); crate::p1153::log(self.listing.root(), "later");'))
replace(s+'assembly/writer.rs',('        self.cut_on_hint(batch)?;', '''        crate::p1153::log(self.listing.root(), &format!("observe {:?} {} {} {} {}", self.state, self.regrown, self.grown.len(), self.flights.len(),std::panic::Location::caller()));
        self.cut_on_hint(batch)?;'''),('    pub(super) fn observe(&mut self,','    #[track_caller]\n    pub(super) fn observe(&mut self,'),('    fn observe_change(&mut self,','    #[track_caller]\n    fn observe_change(&mut self,'))
replace(s+'assembly/complete.rs',('    pub(super) fn refresh(&mut self)', '    #[track_caller]\n    pub(super) fn refresh(&mut self)'),('let keyed = self.keying.refresh_for(','''crate::p1153::log(self.listing.root(), &format!("refresh {:?} {} {} {} {}", self.state,self.grown.len(), self.flights.len(),self.changed.len(),std::panic::Location::caller()));
        let keyed = self.keying.refresh_for('''))
replace(s+'listing/mod.rs',('let (mut status, membership) = self.membership(ledger)?;', '''let t=crate::p1153::cpu();
        let (mut status, membership) = self.membership(ledger)?;'''),('let mut rules = self.rules.clone();','let selected=selection.len(); let mut rules = self.rules.clone();'),('        Ok(Pass {','''        let time=crate::p1153::cpu()-t;
        let next=format!("{:?}/{:?}/{:?}/{:?}",membership.ids,self.extras,self.named,top.stamp.names).into_bytes();
        let scope=crate::p1153::DISK.with(|p| {let mut p=p.borrow_mut();let same=*p==next; *p=next;same});
        let same=scope && ledger.head()==Some(revision.head()) && revision.changes().is_empty() && revision.touched().is_empty() && observed.moved.is_empty() && !top_moved && redeclared.is_empty();
        crate::p1153::log(self.root(),&format!("disk {time} {same} {selected} {full} {} {} {} {} {} {scope} {top_moved}",hints.paths.len(),hints.reconcile,revision.changes().len(),revision.touched().len(),observed.moved.len()));
        Ok(Pass {'''))
replace(s+'keying/observed.rs',*[(f'#[derive(Default)]\npub(super) struct {t} ',f'#[derive(Default,Debug)]\npub(super) struct {t} ') for t in ['Reads','Directories','Module']])
replace(s+'keying/mod.rs',('let plan = Plan::new(','''use crate::p1153 as pr;
        let snapshot=format!("{:?}/{:?}/{:?}/{:?}", read.policy,read.environments, read.producers.iter().map(|(p,pr)|(p,&pr.identity,pr.env.vars())).collect::<Vec<_>>(),(&self.observed.startup, &self.observed.globs,self.observed.marked));
        let common=pr::GLOBAL.with(|p| {let mut old=p.borrow_mut();let same=*old==snapshot;*old=snapshot;same});
        let files=pr::OBS.with(|p|{let next=self.observed.files.iter().map(|(k,r)|(k.clone(),format!("{r:?}"))).collect::<std::collections::BTreeMap<_,_>>();let mut old=p.borrow_mut();let ds=next.iter().filter(|(k,r)|old.get(k)!=Some(*r)).count()+old.keys().filter(|k|!next.contains_key(k)).count();*old=next;ds});
        let walks=pr::WALK.with(|p| {let mut old=p.borrow_mut(); let next=read.closures.iter().map(|c|((c.test_file.project.clone(),c.test_file.path.clone()),format!("{c:?}"))).collect::<std::collections::BTreeMap<_,_>>();let ds=next.iter().filter(|(k,r)|old.get(k)!=Some(*r)).count()+old.keys().filter(|k|!next.contains_key(k)).count();*old=next;ds});
        let mut ids=ledger.present().collect::<Vec<_>>();ids.sort();
        let paths=format!("{:?}/{:?}",ids.iter().map(|id| (*id,ledger.hash(*id))).collect::<Vec<_>>(), listing.top().names);
        let disk=pr::PLAN.with(|p|{let mut old=p.borrow_mut();let same=*old==paths;*old=paths;same});
        let start=pr::cpu(); let plan = Plan::new('''),('let mut extras = BTreeSet::new();','''let time=pr::cpu()-start;
        let same=common && disk && walks==0 && files==0;
        pr::log(listing.root(),&format!("plan {time} {same} {} {whole} {common} {disk} {walks} {files}",read.closures.len()));
        let mut extras = BTreeSet::new();'''),('listing.set_extras(&extras.iter().copied().collect::<Vec<_>>());','''pr::log(listing.root(),&format!("again {} {} {}",extras.symmetric_difference(&self.extras).count(),declared!=self.declared,unobserved));
            listing.set_extras(&extras.iter().copied().collect::<Vec<_>>());'''))
replace(s+'keying/reads/memo.rs',('let key = saved.key.clone();','crate::p1153::HITS.with(|h|h.set(h.get()+1)); let key = saved.key.clone();'))
replace(s+'keying/reads/build.rs',('let local = others.iter()', '''use crate::p1153 as pr;
    pr::HITS.with(|h|h.set(0));let start=pr::cpu();
    let local = others.iter()'''),('    Ok(index)','''    let time=pr::cpu()-start;
    let hits=pr::HITS.with(|h|h.get());
    let n=index.rows().len();
    let (keys,records)=pr::PREV.with(|p| {
        let mut old=p.borrow_mut();let next=index.rows().iter().cloned().collect::<std::collections::BTreeMap<_,_>>();
        let removed=old.keys().filter(|k|!next.contains_key(k)).count();
        let keys=next.iter().filter(|(k,r)|old.get(k).is_none_or(|o|o.key!=r.key)).count()+removed;
        let records=next.iter().filter(|(k,r)|old.get(k)!=Some(*r)).count()+removed;
        *old=next;(keys,records)
    });
    let same=records==0 && hits==n;
    pr::log(listing.root(),&format!("build {time} {same} {n} {whole} {hits} {keys} {records}"));
    Ok(index)'''))

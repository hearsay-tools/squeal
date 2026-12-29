from pathlib import Path as P
import sys
out=P(sys.argv[1]) if len(sys.argv)>1 else P('rust/crates/squeal-engine')
a=P('rust/crates/squeal-engine');s='src/'
def replace(f,*pairs):
 orig=(a/f).read_text()
 for k,v in pairs:
  assert orig.count(k)==1,(f,k,orig.count(k));orig=orig.replace(k,v)
 (out/f).parent.mkdir(exist_ok=True,parents=True);(out/f).write_text(orig)
replace(s+'lib.rs',('pub mod assembly;',r'''pub mod assembly;
mod p1153 {
    pub fn log(root:&std::path::Path,event:&str){
       use std::io::Write;
       let t=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros();
       let row=format!("{} {} {}\n", t, root.file_name().unwrap().to_string_lossy(),event);
       std::fs::OpenOptions::new().append(true).create(true).open("/tmp/trace1153").unwrap().write_all(row.as_bytes()).unwrap();
    }
}'''))
replace(s+'assembly/run/poll.rs',('            let kept = f.clean() || f.stopped();', '''            crate::p1153::log(self.listing.root(), "report");
            let kept = f.clean() || f.stopped();'''))
replace(s+'assembly/run.rs',('pub(super) fn finish_after(&mut self, at: i64, unmoved: bool) -> io::Result<()> {','''pub(super) fn finish_after(&mut self, at: i64, unmoved: bool) -> io::Result<()> {
        crate::p1153::log(self.listing.root(),"stamp");'''))
replace(s+'assembly/plan.rs',('pub(super) fn publish(&mut self, mut next: Inventory) -> io::Result<()> {','''pub(super) fn publish(&mut self, mut next: Inventory) -> io::Result<()> {
        crate::p1153::log(self.listing.root(),&format!("publish {}",next.partial));'''))
replace(s+'keying/mod.rs',('let plan = Plan::new(','''crate::p1153::log(listing.root(),"plan");
        let plan = Plan::new('''),('        reads::build(','''        crate::p1153::log(listing.root(),"build");
        reads::build('''))
replace(s+'listing/mod.rs',('let (mut status, membership) = self.membership(ledger)?;', '''crate::p1153::log(self.root(),"disk");
        let (mut status, membership) = self.membership(ledger)?;'''),('            (git::ignored(&self.repo.tree()?, ledger, &input)?, outside)','''            crate::p1153::log(self.root(),"ignore");
            (git::ignored(&self.repo.tree()?, ledger, &input)?, outside)'''),('            watch.update(spec)?;', '''            crate::p1153::log(self.root(),"watch");
            watch.update(spec)?;'''))

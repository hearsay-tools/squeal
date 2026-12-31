import os,pathlib
root=pathlib.Path('crates'); e=root/'squeal-engine'; w=root/'squeal-watch'; d=pathlib.Path(os.environ['TMPDIR'])
def add(path,s):
    with path.open('a') as f:f.write('\n'+s+'\n')
add(w/'src/native.rs','''impl Watch {
    pub fn review_drop(&mut self, loss:bool)->usize {
        self.pump();let n=self.feed.pending.len();
        self.feed.pending.clear();self.feed.quiet=u64::MAX;self.feed.limit=u64::MAX;
        if loss {self.feed.report_loss(Loss::Dropped);}
        n
    }
}''')
add(e/'src/assembly/mod.rs','''thread_local! {static FULL:std::cell::Cell<u64>=const {std::cell::Cell::new(0)};}
pub fn review_total()->u64 {FULL.with(|f|f.get())}
pub(crate) fn review_count(){FULL.with(|f|f.set(f.get()+1));}
impl WorktreeEngine {pub fn review_drop(&mut self, loss:bool)->usize {self.watch.review_drop(loss)}}''')
l=e/'src/listing/mod.rs'; s=l.read_text(); mark='let trigger = if ledger.head().is_none()';assert s.count(mark)==1;l.write_text(s.replace(mark,'if full {crate::assembly::review_count();}\n        '+mark))
# Mirror the candidate's clock fixture on both sides, not its tests.
helper=(d/'helper').read_text().split('\n#[test]')[0]
add(e/"tests/assembly.rs",'#[path="assembly/clock4.rs"] mod clock4;')
(e/'tests/assembly/clock4.rs').write_text(helper+'\n'+(d/'clock4.rs').read_text())
if os.environ['SIDE']=='head': add(w/'tests/native.rs',(d/'feed4.rs').read_text())

import pathlib,os
base=pathlib.Path('crates'); e=base/'squeal-engine'; a=e/'src/assembly'; w=base/'squeal-watch'; d=pathlib.Path(os.environ['TMPDIR'])
def add(path,s):
    with path.open('a') as f:f.write('\n'+s+'\n')
def insert(path,mark,s):
    src=path.read_text();assert src.count(mark)==1,mark;path.write_text(src.replace(mark,s+'\n'+mark))
add(a/'mod.rs','''thread_local! {static FULL:std::cell::Cell<u64>=const {std::cell::Cell::new(0)};}
pub fn review_total()->u64 {FULL.with(|f|f.get())}
pub(crate) fn review_count(){FULL.with(|f|f.set(f.get()+1));}''')
insert(e/'src/listing/mod.rs','let trigger = if ledger.head().is_none()', 'if full {crate::assembly::review_count();}')
helper=(d/'helper').read_text().split('\n#[test]')[0].replace('#[path = "seldom/latest.rs"]\nmod latest;', '')
add(e/'tests/assembly.rs','#[path="assembly/extra4.rs"] mod extra4;')
probe=helper+'\n'+(d/'measure4.rs').read_text().replace('grants:0}', 'grants:0,looks:0}')
if os.environ['SIDE']!='original':
    add(w/'src/native.rs','''impl Watch {
        pub fn review_drop(&mut self)->usize {
            self.pump();let n=self.feed.pending.len();
            self.feed.pending.clear();self.feed.quiet=u64::MAX;self.feed.limit=u64::MAX;
            n
        }
    }''')
    add(a/'mod.rs','''thread_local! {
       static BEFORE:std::cell::RefCell<Option<Box<dyn FnOnce(&mut WorktreeEngine)>>> = std::cell::RefCell::new(None);
       static DURING:std::cell::RefCell<Option<Box<dyn FnOnce(&mut WorktreeEngine)>>> = std::cell::RefCell::new(None);
       static STARTED:std::cell::Cell<usize> = std::cell::Cell::new(0);
       static SKIPS:std::cell::Cell<usize> = std::cell::Cell::new(0);
       static HOLD:std::cell::Cell<bool> = std::cell::Cell::new(false);
    }
    impl WorktreeEngine {
      pub fn review_stamped(&self)->bool { !self.listing.index_moved() && self.listing.head_is(self.ledger.head().unwrap().head.as_deref().unwrap()).unwrap() }
      pub fn review_reset(&mut self) {STARTED.set(0);SKIPS.set(0);HOLD.set(false);BEFORE.replace(None);DURING.replace(None);}
      pub fn review_arm(&mut self, before:bool, f:Box<dyn FnOnce(&mut Self)>){if before {BEFORE.replace(Some(f));}else{DURING.replace(Some(f));}}
      pub fn review_drop(&mut self)->usize {self.watch.review_drop()}
      pub fn review_stats(&self)->(usize,usize){(STARTED.get(),SKIPS.get())}
      pub fn review_hold(&self,b:bool){HOLD.set(b);}
    }''')
    insert(a/'drive.rs','let why = self.look_for(&mut batch, at);','''let pre=batch.is_some() && self.seldom.why == Why::Run && self.state == State::Dirty;
       if pre {STARTED.set(STARTED.get()+1);if let Some(f)=BEFORE.take(){f(self);}}''')
    insert(a/'drive.rs','let wake = self.watch.next_wake().max(self.looks.calm);','if pre && batch.is_none(){SKIPS.set(SKIPS.get()+1);}')
    insert(a/'drive.rs','self.remarks.append(&mut self.scan.remarks);','''if STARTED.get()>0 {if let Some(f)=DURING.take(){f(self);}}''')
    insert(a/'drive.rs','if self.hosts.len() < self.config.hosts.len() {','if STARTED.get()>0 && HOLD.get() {return Ok(wake.min(soon));}')
    probe+='\n'+(d/'window4.rs').read_text()
(e/'tests/assembly/extra4.rs').write_text(probe)

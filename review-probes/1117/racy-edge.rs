#[cfg(test)]
mod review_racy {
 use super::*;
 struct Disk {stat: FileStat, hash: &'static str, reads: usize}
 impl Source for Disk {
  fn stat(&mut self,_:&[u8])->io::Result<Option<FileStat>> {Ok(Some(self.stat))}
  fn hash(&mut self,_:&[u8])->io::Result<Option<String>> {self.reads+=1;Ok(Some(self.hash.into()))}
  fn now(&mut self)->i64 {1000}
 }
 fn batch(id:PathId)->Batch {Batch {trigger:Trigger::Watch,created_at:1000,head:HeadState {head:None,dirty:true,unmerged:None},candidates:vec![Candidate::file(id)]}}
 #[test]
 fn review_exact_same_stat_racy_and_restart() {
  let stat=FileStat {mtime_ms:1000.,ctime_ms:1000.,size:3,inode:1};
  let mut disk=Disk {stat,hash:"before",reads:0};
  let mut ledger=Ledger::default();let id=ledger.intern(b"a").unwrap();
  let pass=ledger.stage(&mut disk,batch(id)).unwrap();ledger.accept(pass).unwrap();
  assert!(!ledger.reuses(id,stat));
  disk.hash="after";
  let pass=ledger.stage(&mut disk,batch(id)).unwrap();ledger.accept(pass).unwrap();
  assert_eq!(ledger.hash(id),Content::Present("after"));assert_eq!(disk.reads,2);
  let record=ledger.record(id).unwrap().clone();
  let mut restarted=Ledger::restore(ledger.number(),[(b"a",record)]).unwrap();
  let id=restarted.paths().lookup(b"a").unwrap();assert!(!restarted.reuses(id,stat));
  disk.hash="again";
  let pass=restarted.stage(&mut disk,batch(id)).unwrap();restarted.accept(pass).unwrap();
  assert_eq!(restarted.hash(id),Content::Present("again"));assert_eq!(disk.reads,3);
  eprintln!("ROW listing_racy identical_full_stat=true hash_reads=3 restart_rechecked=true");
 }
}

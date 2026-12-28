"""Disposable CI checkout only. Millisecond clock, fixed phase names and counts only."""
from pathlib import Path
base=Path('rust/crates/squeal-engine/src')
helper='''
pub(crate) fn bench_tick(label:&str,n:usize) {
 use std::io::Write;
 let at=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
 if let Ok(mut f)=std::fs::OpenOptions::new().append(true).open("/tmp/own-clocks") {
 let _=f.write_all(format!("{at} {label} {n}\\n").as_bytes());
 }
}
'''
for p in (base/'lib.rs',Path('rust/crates/squeal-watch/src/lib.rs')):
 p.write_text(p.read_text()+helper)
paths=['src/core/lint/provider/lookup.ts','test/lint/provider/pnpm.test.ts','src/harness/opencode/parts.ts','src/harness/codex/output.ts']
def insert(fn,anchor,label,n='0',after=False):
 p=base/'assembly'/fn; t=p.read_text();assert t.count(anchor)==1,(fn,label,t.count(anchor))
 tick=f'\ncrate::bench_tick("{label}",{n});\n';p.write_text(t.replace(anchor,anchor+tick if after else tick+anchor))
p=Path('rust/crates/squeal-watch/src/lib.rs'); text=p.read_text(); what='pub fn hint(&mut self, now: u64, path: &Path) {'; assert what in text
p.write_text(text.replace(what,what+'\nif matches!(path.to_str().unwrap_or(""), '+'|'.join('"'+path+'"' for path in paths)+'){crate::bench_tick("event",0);}\n'))
insert('writer.rs','let hinted = !batch.paths.is_empty();','stage','batch.paths.len()')
insert('writer.rs','let mut check = self.observe(batch, at)?;','observed',after=True)
insert('writer.rs','self.pass = Some(pass);\n        self.submit()','stage_submit')
insert('writer.rs','self.note_edit(rev);','revision')
insert('early.rs','self.yield_tier(run, Cancel::Backlog)?;','cut')
insert('run/flight.rs','if let Some(reply) = self.call.as_mut().and_then(Run::try_take) {','reply','self.files.len()',True)
insert('run/poll.rs','let kept = f.clean() || f.stopped();','free','f.files.len()')
insert('drive.rs','self.prepare()?;','prepare')
insert('drive.rs','self.begin_first();','scan',after=True)
insert('first.rs','self.first.open = true;','pick','pick.read.len()')
insert('drive.rs','self.state = State::Fence;','fence','self.scan.closures.len()')
insert('complete.rs','let keyed = self.keying.refresh_for(','key','self.scan.closures.len()')
insert('complete.rs','match keyed {','keyed')
insert('complete.rs','self.publishing = Some(next);','inventory','self.scan.closures.len()')
insert('writer.rs','next.index.as_mut().unwrap().release_closures();','inventory_ack')
insert('writer.rs','self.publish(next)?;','published',after=True)
insert('run/launch.rs','let seq = self.sequence;','launch','tier.files.len()')
insert('run/claims.rs','let call = f\n            .owned','request','f.files.len()')
insert('run.rs','let again = self.judge_folders();','judge')
insert('run.rs','self.looks.last = 0;\n        self.submit()?;','result')
insert('run.rs','let mut f = self.flights.remove(0);','saved','f.files.len()',True)
for anchor,label in [('let (mut status, membership) = self.membership(ledger)?;','tree'),('let selection = self.select(ledger, hints, full, &membership.ids, &status)?;','members'),('let seen = walk.inspect_all(threads, &root, ledger, &selection)?;','inspect'),('let names = Arc::new(scratch::Names {','inspected'),('let revision = ledger.stage_inspected(&mut source, batch, &inspected)?;','hash'),('let mut observed = self.observe_views(threads, &root, ledger, &revision, pinned)?;','views'),('let declared = self.observe_declared(&root, ledger, &names.opaque, hints, full)?;','declared'),('let redeclared = self.redeclared(&declared);','declared_end')]: insert('../listing/mod.rs',anchor,label)
insert('drive.rs','fn relist_ended(&mut self) {','relist',after=True)
insert('writer.rs','self.cut_on_hint(batch)?;','full','usize::from(batch.reconcile)')
for anchor,label,n in [('let mut rules = self.rules.clone();','selection','selection.len()'),('(git::ignored(&self.repo.tree()?, ledger, &input)?, outside)','ignored','input.len()'),('for ((id, scope), seen) in selection.into_iter().zip(seen) {','entries','selection.len()'),('let batch = Batch {','top','candidates.len()')]: insert('../listing/mod.rs',anchor,label,n)
for anchor,label,n,after in [('looks.look_ahead(threads, ledger, &read);','ahead','read.len()',False),('looks.look_ahead(threads, ledger, &read);','follow','self.trees.roots.len()',True),('let trees = Trees::new(roots);','walked','looks.views.len()',False),('let mut views = looks.views;','compared','looks.views.len()',False)]: insert('../listing/trees.rs',anchor,label,n,after)

insert('../listing/trees.rs','let at = self.views_at.min(revision.created_at());','registered','self.views.len()')
insert('../keying/mod.rs','if extras != self.extras || declared != self.declared || unobserved {','discover_more','usize::from(unobserved) + 2 * usize::from(extras != self.extras) + 4 * usize::from(declared != self.declared)',True)
insert('drive.rs','batch.reconcile |= self.state == State::Fence;','deferred','usize::from(self.state == State::Fence)')
insert('drive.rs','// Always close the discovery window','explicit_fence')
insert('complete.rs','self.watch.request_reconcile();\n        }\n        Ok(())','key_retry')

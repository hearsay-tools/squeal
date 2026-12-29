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
# Detailed gap attribution. Emit only spans over 10 ms in hot owner loops.
daemon=Path('rust/crates/squeal-daemon/src'); p=daemon/'lib.rs';p.write_text(p.read_text()+helper)
def spans(p, seq):
 t=p.read_text()
 for a,key in seq:
  assert t.count(a)==1,(p,a,t.count(a))
  mark='let bench_since=std::time::Instant::now();' if not key else 'if bench_since.elapsed().as_millis()>=10 {crate::bench_tick("'+key+'",bench_since.elapsed().as_millis() as usize);} let bench_since=std::time::Instant::now();'
  t=t.replace(a,mark+'\n'+a)
 p.write_text(t)
spans(daemon/'registration/drive.rs', [ ('let input = driver.next_asker(input);',''),('if let Some(call) = input','owner_sync'),('driver.remote.tick(self, j.engine_mut())?;','owner_control'),('let mut wake = driver.step(j.engine_mut(), &self.pool, admission)?;','owner_pre'),('if driver.turns.answer(self, j.engine_mut()) {','owner_step'),('analysis.before_poll(j.engine())?;','owner_turn'),('let inventory = matches!(','before_poll'),('driver.counters.coverage = j.coverage_stats();','owner_poll'),('driver.counters.coverage.passes = analysis.passes();','owner_analysis'),('self.mail.trace.observe(j.engine(), changed);','owner_report'),('let waking = self.mail.after_rest()','owner_refresh'),('delay = driver.delay(self.pool.now(), wake);','owner_tail')])
spans(daemon/'registration/analysis/mod.rs',[('let tests = if coverage {',''),('let listed = view.omitted().is_some();','analysis_tests'),('let files = if changed {',''),('let input = Arc::new(Input {','analysis_files'),('self.coverage.take();','analysis_input'),('if changed {\n                    self.releases','analysis_code'),('self.last = Some(input);','analysis_lint')])
spans(daemon/'journal/mod.rs',[('self.engine.ack_with_retained(token, commit.retained)?;',''),('self.engine.owe_second_looks(commit.looks);','engine_ack'),('Ok(Progress::Committed(commit.notifications))','refresh_shared')])
spans(base/'assembly/drive.rs',[('self.reap_finished()?;',''),('let more = self.drain(event)?;','engine_reap'),('let listed = self.ended().next().is_some();','engine_drain'),('self.check_project_nodes();','engine_poll'),('if self.pending().is_some() {','engine_check'),('let batch = self.deferred.take();','engine_watch'),('self.resume_remote()?;','engine_busy'),('match self.state {','engine_pre')])
insert('drive.rs','if self.start_before_saving(at, grant, sample)? {','ended_ready','self.unconfirmed()')
insert('drive.rs','if self.awaits_walks() {','no_refill')
insert('drive.rs','self.complete(at)?;','before_complete')
insert('quiet.rs','if self.stopping || !in_slot || self.is_full() || self.saves_first() {','slot','usize::from(in_slot)')
insert('first.rs','let due = std::mem::take(&mut self.first.due);','first_due','usize::from(self.first.due) + 2 * usize::from(self.first.open)')
insert('first/aside.rs','self.first.due = due;','still_active','usize::from(due)')
insert('writer.rs','self.keying.ack_globs();','ack_globs')
insert('run/poll.rs','let kept = f.clean() || f.stopped();','gave_way','usize::from(f.gave_way())')
insert('complete.rs','if self.completion_moved(at)? {','checking_run')
# Split write and ack of a first inventory. Fixed event names, counts only.
def daemon_tick(fn,anchor,label,n='0',after=False):
 p=daemon/fn;t=p.read_text();assert t.count(anchor)==1,(fn,label,t.count(anchor))
 tick=f'\ncrate::bench_tick("inv_{label}",{n});\n';p.write_text(t.replace(anchor,anchor+tick if after else tick+anchor))
for a,key in [('let exact = ledger::Inventory::capture(', 'capture'),('let inherited = engine.pending_inherited().clone();','captured_exact'),('let (shared, root) = (inventory.clone(), id.clone());','captured'),('let first = next(Some(0));','submit'),('let Some(from) = from else {','job'),('let next = shared.prepare(tx, from, start + PART)?;','prepare'),('let (removed, mut dirty) = inventory.replace_tracked(tx)?;','replace'),('let (growth, taken) = shared::publish(tx, &id, &delta, Some(applied))?;','shared'),('let known = applied == growth.before;','adopted'),('let cursor = ledger::replace_exact(tx, &exact)?;', 'exact'),('ledger::unlooked::made_with(tx, &id, installs.as_ref())?;', 'installs'),('let sweep = inventory.sweep(tx)?;', 'sweep')]: daemon_tick('journal/batch.rs',a,key)
daemon_tick('journal/batch.rs','results::reclassify_files(tx, &id, &removed, &dirty)?;','files','dirty.len()')
daemon_tick('journal/batch.rs','results::reclassify(tx, &id, &removed)?;', 'all','usize::from(verified)+2*usize::from(known)+4*usize::from(retained.is_empty())')
for a,key in [('let removed = self.membership(tx, &files, &mut dirty, &mut mirror)?;','membership'),('self.closures(tx, &files, &mut mirror)?;','closures'),('mirror.keep(tx)?;','keep')]:daemon_tick('inventory/mod.rs',a,key)
daemon_tick('writer/transaction.rs','let before_commit = Instant::now();','commit','start.elapsed().as_millis() as usize')
daemon_tick('writer/transaction.rs','let committed = Instant::now();','committed','before_commit.elapsed().as_millis() as usize',True)
daemon_tick('results/inventory.rs','let mut visit = |row:', 'classify')
p=daemon/'results/inventory.rs'; s=p.read_text().replace('let mut visit = |row:', 'let mut counted=0usize; let mut proof_us=0u128; let mut visit = |row:').replace('let prior = evidence.verified(', 'counted+=1;let clock=std::time::Instant::now();let prior = evidence.verified(').replace('let (validity, phase) = classify(', 'proof_us+=clock.elapsed().as_micros();let (validity, phase) = classify(',1);p.write_text(s)
daemon_tick('results/inventory.rs','cache.finish();','visited','counted')
daemon_tick('results/inventory.rs','cache.finish();','proof','(proof_us/1000) as usize')
# Trace proof lineage. Names are from a fixed code-site allowlist, not the workload.
def sub(p, old, new):
 s=p.read_text();assert s.count(old)==1,(p,old,s.count(old));p.write_text(s.replace(old,new))
p=daemon/'writer/mod.rs'
for name in ['pub fn new(', 'pub(crate) fn journal(', 'pub(crate) fn conditional(', 'pub(crate) fn guarded(', 'fn mutation(']:
 sub(p,name,'#[track_caller]\n    '+name)
sub(p,'pub struct Job<T> {',"pub struct Job<T> {\n    site: &'static std::panic::Location<'static>,")
sub(p,'root: root.into(),\n            priority,','site: std::panic::Location::caller(),\n            root: root.into(),\n            priority,')
p=daemon/'writer/transaction.rs'
sites=''.join('if file.ends_with("/squeal-daemon/src/'+str(f.relative_to(daemon))+'") {"'+str(f.relative_to(daemon).with_suffix('')).replace('/','_')+'"} else ' for f in sorted(daemon.rglob('*.rs')) if 'Job::' in f.read_text())
sub(p, 'let before_commit = Instant::now();','''
        fn tag(e:&Effect) -> String {
            match e {
                Effect::Unknown=>"opaque".into(), Effect::Unchanged=>"noop".into(), Effect::Settlement=>"settle".into(),
                Effect::Worktree=>"withdraw".into(), Effect::Verified=>"prove".into(),
                Effect::Files{dirty,inventory}=>format!("files{}i{}",dirty.len(),usize::from(inventory.is_some())),
                Effect::Shared{own,taken}=>format!("{}take{}",tag(own),taken.len()),
            }
        }
        let file=job.site.file(); let site='''+sites+'''{"other"};
        let bits=|ep:&Epoch| usize::from(ep.verified.contains(&job.root)) + 2*ep.verified.len();
        let prev=epoch.as_deref().map(bits).unwrap_or(99);
        let code=tag(&effect);
        let before_commit = Instant::now();''')
sub(p,'self.queue.record(&job, whole, rows, false);','''if let Some(f)=fence {
                        let post=bits(&f.observer.lock().unwrap().2);
                        crate::bench_tick(&format!("write_{}:{}_{}_{}_{}_{}",site,job.site.line(),job.kind,code,prev,post), rows as usize);
                    }
                    self.queue.record(&job, whole, rows, false);''')
for a,b in [('if *last != version {','external'),('fn invalidate(&self) {','invalidate'),('|| !prior.as_ref().is_some_and(|p| Arc::ptr_eq(p, epoch))\n        {','commit_reset')]:sub(p,a,a+'\n            crate::bench_tick("'+b+'",0);')
p=base/'assembly/writer.rs'
s=p.read_text();a=s.index('        if !batch.environment_confirmed',s.index('pub fn pending_withdrawal')); b=s.index('        let limit',a)
clauses=s[a:b].split('if ',1)[1].split('\n        {')[0].split('\n            || ')
reasons=['environment','confirm','health','fresh','tentative','partial','restart','held','lost','forced','withdraw_next','head','merge','moved','touched','no_changes','added_removed','patches','listing','non_incremental']
assert len(clauses)==len(reasons)
s=s[:a]+''.join('        if '+cond+' {crate::bench_tick("why_'+label+'",0);return None;}\n' for cond,label in zip(clauses,reasons))+s[b:];p.write_text(s)
insert('writer.rs','if files.len() > limit {','why_limit','impact.affected.len()',True)
insert('writer.rs','if !matches!(index.installs_match(self.reg.env.root()), Ok(true)) {','why_installs','0',True)
insert('writer.rs','let batch = self.pass.as_ref()?;\n        let stage = batch.pass.revision();\n        let index = self.inventory.index.as_ref()?;\n        let impact = batch.impact.as_ref()?;', 'has_impact','impact.affected.len()',True)
daemon_tick('journal/batch.rs','let narrow = engine.pending_withdrawal();','rev','usize::from(revoke) + 2*usize::from(!pass.is_noop())')
daemon_tick('journal/batch.rs','let narrow = engine.pending_withdrawal();','subset','narrow.as_ref().map(Vec::len).unwrap_or(99999)',True)

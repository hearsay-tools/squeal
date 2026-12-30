from pathlib import Path
assembly = Path('crates/squeal-engine/src/assembly')
journal = Path('crates/squeal-daemon/src/journal')

def add(file, token, line):
    s = file.read_text()
    assert s.count(token)==1, token
    log = '''{ use std::io::Write as _; let _ = std::fs::OpenOptions::new().append(true).create(true).open(env!("PROBE")).unwrap().write_all(format!("{}\\n",format!('''+line+''')).as_bytes()); }\n'''
    file.write_text(s.replace(token,log+token))

add(assembly/'learn.rs','if growth.shared || !self.can_grow_files()', '"merge {} {:?} shared={} grow={} n={}",self.worktree,self.state,growth.shared,self.can_grow_files(),growth.files.len()')
add(assembly/'writer.rs','Ok(PendingPass {','"observe {} {:?} force={} unseen={} absent={} changes={} touched={} moved={} lost={} revealed={} regrown={}",self.worktree,self.state,force_withdrawal,pass.unseen().iter().any(unproven),self.absent_input_appeared(&pass)?,pass.revision().changes().len(),pass.revision().touched().len(),pass.moved().len(),batch.lost.is_some(),revealed,self.regrown')
add(journal/'batch.rs','results::invalidate(tx, &id, None)?;', '"FULL revision {} verified={} narrow={}",id,verified,narrow.is_some()')
add(journal.parent/'writer/transaction.rs','let (whole, rows) = (committed - start, db.total_changes() - before);','"rows {}",db.total_changes()-before')
add(journal.parent/'service/hooks/drive/trace.rs','let Some(line) = self.line(reply) else {','"hook {}",self.head.as_millis()')
file=assembly/'mod.rs'; file.write_text(file.read_text().replace('enum State {','#[derive(Debug)]\nenum State {'))

add(assembly/'quiet.rs','self.state = State::Quiet;', '"sleep {}",self.worktree')
add(assembly/'later.rs','self.reconcile();\n        }\n        look', '"wake {}",self.worktree')
import re, shutil
store=Path('crates/squeal-store/src')
shutil.copy(Path(__file__).with_name('cpu.rs'),store/'cpu.rs')
with (store/'lib.rs').open('a') as f:f.write('\npub mod cpu;\n')
file=journal.parent/'writer/transaction.rs'
s=file.read_text().replace('let beats = self.queue.beats();','''if let Some(db)=&mut self.db { db.update_hook(Some(|_action:rusqlite::hooks::Action,_db:&str,table:&str,_id:i64| squeal_store::cpu::touch(table))).unwrap(); }
        let beats = self.queue.beats();''').replace('self.queue.record(&job, whole, rows, false);','''squeal_store::cpu::sql(job.kind,rows);
                    self.queue.record(&job, whole, rows, false);''')
file.write_text(s)

def mark(file,names):
    f=file.with_suffix('.rs'); s=f.read_text()
    for name in names.split():
        marker='let _span=squeal_store::cpu::Span::new("'+str(file).split('/src/')[1]+'.'+name+'");'
        s,count=re.subn(r'\bfn '+name+r'(?:<[^{}]*?>)?\([^{}]*?\)[^{}]*?\{',lambda m:m.group(0)+'\n'+marker,s)
        assert count,(file,name)
    f.write_text(s)
for path,names in {
    'assembly/drive':'drive prepare', 'assembly/run':'finish_after','assembly/run/poll':'poll_run',
    'assembly/scan':'poll', 'assembly/confirm':'compare', 'assembly/learn':'merge_shared learn',
    'assembly/complete':'key peer_results', 'assembly/plan':'publish replace',
    'assembly/writer':'stage observe accept_pass inventory_inputs subset ack_with_retained',
    'listing/mod':'observe select accept', 'listing/subscription':'stage_attached spec',
    'listing/git':'membership ignored', 'listing/declared':'observe_declared',
    'listing/inspect':'inspect_all ignore_input', 'listing/trees':'observe_views',
    'keying/mod':'refresh_for', 'keying/plan':'new','keying/reads/build':'build',
    'keying/index':'impact','revision/mod':'stage_inspected',
}.items():mark(assembly.parent/path,names)
for path,names in {
    'registration/drive':'step_at control','registration/drive/refresh':'finish_refresh',
    'registration/analysis/mod':'before_poll publish','registration/analysis/walks':'stage',
    'registration/analysis/code':'run','registration/analysis/lint':'run',
    'registration/analysis/commit/mod':'report','registration/analysis/commit/tree':'read finish',
    'registration/analysis/commit/tests':'tally','registration/analysis/sources':'update',
    'journal/batch':'capture','journal/mod':'poll_attributed sync','journal/shared':'publish',
    'writer/transaction':'execute','inventory/mod':'replace_tracked environments membership closures',
    'inventory/parts':'prepare','inventory/capture':'capture_after','inventory/shared':'capture read',
    'results/inventory':'invalidate invalidate_files','results/mod':'apply_with_looks',
    'service/hooks/drive/boundary/ordinary':'run',
}.items():mark(journal.parent/path,names)
file=journal.parent/'registration/drive.rs'
file.write_text(file.read_text().replace('let input = driver.next_asker(input);','let _span=squeal_store::cpu::Span::new("driver.other"); let input = driver.next_asker(input);'))
file=assembly/'drive.rs'
file.write_text(file.read_text().replace('State::Discover => {','State::Discover => {let _span=squeal_store::cpu::Span::new("assembly/discover");'))
file=assembly.parent/'keying/reads/build.rs'
file.write_text(file.read_text().replace('for mut file in files {','let _span=squeal_store::cpu::Span::new("keying/file-loop"); for mut file in files {'))
w=assembly/'writer.rs'
add(w,'if !batch.environment_confirmed','"diag guards env={} js={} healthy={} fresh={} tentative={} partial={} restart={} held={} lost={} force={} withdraw={} head={} merged={} moved={} touched={} changes={} bytes={} patches={} listing={} incremental={} affected={}",batch.environment_confirmed,self.can_confirm_refresh(),self.hosts.iter().all(Host::healthy),index.fresh(&self.ledger),self.tentative_inventory(),self.inventory.partial,self.restart,self.held(),batch.lost,batch.force_withdrawal,self.withdraw_next,self.ledger.head()?.head == stage.head().head,stage.head().unmerged.as_ref().is_some_and(Vec::is_empty),batch.pass.moved().len(),stage.touched().len(),stage.changes().len(),stage.changes().iter().all(|c| c.old_hash.is_some() && c.new_hash.is_some()),impact.patches,impact.listing_readers.len(),impact.invalidations.iter().all(scan::incremental),impact.affected.len()')
add(w,'if files.len() > limit {','"diag subset globs={} unmade={} gap={} lazy={}",key.unproven_globs,!key.unmade.is_empty(),self.inventory.gap(id).is_some(),!lazy.all_inputs(key)')
add(w,'// This is the last comparison before journal capture','"diag subset end n={} installs={} shared={}",files.len(),matches!(index.installs_match(self.reg.env.root()),Ok(true)),matches!(self.shared_stands(index,&batch.pass,|_,_|false),Ok(true))')
add(assembly.parent/'listing/subscription.rs','if !self.full','"diag preattach full={} rearm={} links={} folders={} same={}",self.full,watch.needs_rearm(),old.links.len(),old.folders==self.rules.folders,Arc::ptr_eq(&old.registration,&self.registration)')
add(assembly.parent/'listing/mod.rs','watch.update(spec)?;', '"diag attach old={} links={} dirs={} extras={}",self.rules.links.len(),rules.links.len(),rules.folders.len(),self.extras.iter().flatten().count()')
add(journal.parent/'registration/drive/refresh.rs','let result = if named {','"diag confirm {}",match call.command { Command::Named(_)=>"named",Command::Fresh{..}=>"fresh",Command::Confirm{..}=>"confirm",Command::Refresh(_)=>"refresh",_=>"other"}')

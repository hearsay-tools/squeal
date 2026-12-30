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

# Number of rows the whole-worktree withdrawal actually nulled, as distinct
# from membership revisions which touch every row but do not delete the keys.
add(journal.parent/'results/inventory.rs', '    handover.finish(tx)?;\n    withdraw(&mut tx.prepare(WITHDRAW)?, worktree, None)?;', '"nulled {} {}",worktree,changed')
add(assembly/'learn.rs','let shared = growth.shared;', '"report files={} routed={} learned={} shared={} known={}",self.flights[n].files.len(),self.flights[n].routed,growth.files.len(),growth.shared,known')
add(assembly/'writer.rs','let files = self.subset(&mut missing)?;', '"why first={} force={} withdraw_next={} impact={} no_edit={} can_grow={} revealed={} numbered={} updates={} unknown={} changes={} touched={} moved={} lost={}",self.pass.as_ref().unwrap().first,self.pass.as_ref().unwrap().force_withdrawal,self.withdraw_next,self.pass.as_ref().unwrap().impact.is_some(),self.no_edit(),self.can_grow_files(),self.pass.as_ref().unwrap().revealed,self.pass.as_ref().unwrap().pass.revision().number().is_some(),self.pass.as_ref().unwrap().pass.revision().updates().len(),self.pass.as_ref().unwrap().pass.unseen().len(),self.pass.as_ref().unwrap().pass.revision().changes().len(),self.pass.as_ref().unwrap().pass.revision().touched().len(),self.pass.as_ref().unwrap().pass.moved().len(),self.pass.as_ref().unwrap().lost')
add(journal/'batch.rs','let stamp = self.stamp;', '"revoke {} noop={} number={:?} narrow={:?}",revoke,pass.is_noop(),stage.number(),narrow.as_ref().map(|(files,_)|files.len())')
add(journal/'batch.rs','results::invalidate_files(tx, &id, files)?;', '"narrow {}", files.len()')
# Cross-check per-reply attribution, including any initial inventory work still in flight.
for file in [assembly/'learn.rs',journal.parent/'writer/transaction.rs']:
    s=file.read_text()
    snap='''{let mut cpu=Vec::new();for entry in std::fs::read_dir("/proc/self/task").unwrap().flatten(){let p=entry.path(); let Ok(name)=std::fs::read_to_string(p.join("comm")) else{continue};if name.starts_with("engine-")||name.starts_with("writer-store"){let Ok(stats)=std::fs::read_to_string(p.join("schedstat")) else{continue};cpu.push(format!("{}={}",name.trim(),stats.split_whitespace().next().unwrap()));}} cpu.join(" ")}'''
    if file.name=='learn.rs':s=s.replace('shared={} known={}",self.flights[n]', 'shared={} known={} {}",self.flights[n]').replace('growth.shared,known)).as_bytes()', 'growth.shared,known,'+snap+')).as_bytes()')
    else:
        token='squeal_store::cpu::sql(job.kind,rows);'
        s=s.replace(token,token+''' if job.kind=="results" {use std::io::Write as _;let _=writeln!(std::fs::OpenOptions::new().append(true).create(true).open(env!("PROBE")).unwrap(),"report-end {}",'''+snap+''');}''')
    file.write_text(s)
add(assembly/'learn.rs','self.look.extend(files.iter().cloned());','"lookup {} state={:?} n={} merged={}",self.worktree,self.state,files.len(),merged')
add(journal/'mod.rs','let look = imported && self.engine.look_again(changed)?;', '"sync {} imported={} new={} stamp={} changed={} restore={} lost={}",self.engine.worktree(),imported,new,stamp,changed,restore.is_some(),lost')
add(journal.parent/'registration/shared/take.rs','let upload = Arc::new(Upload::new(bundle, hash, id.clone(), epoch()?).map_err(bad)?);','"take {} id={} files={} due={:?}",self.input.id,id,bundle["testFiles"].as_array().unwrap().len(),due.map(|s|s.len())')
add(journal.parent/'writer/transaction.rs','let before = super::Before { verified, history };','"before {} {} verified={} proved={:?}",job.root,job.kind,verified,epoch.as_ref().map(|e|e.verified.len())')
for path,token in [('listing/mod.rs','(git::ignored(&self.repo.tree()?, ledger, &input)?, outside)'),('listing/top.rs','let raw = self.repo.tree()?.raw_ignored(&input)?;'),('listing/scratch.rs','let raw = self.repo.tree()?.raw_ignored(&input)?;'),('listing/scratch/launch.rs','for id in git::ignored(&self.repo.tree()?, ledger, &input)? {'),('assembly/remote/proof.rs','let raw = squeal_wire::tree::Tree {')]:
    info=',full,hints.reconcile,hints.lost.is_some(),hints.paths.len()' if path=='listing/mod.rs' else ''
    add(assembly.parent/path,token,'"ignore '+path+' {} {}'+(' full={} reconcile={} loss={} paths={}' if info else '')+'",input.len(),std::thread::current().name().unwrap_or("-")'+info)
file=journal.parent/'writer/transaction.rs'
file.write_text(file.read_text().replace('proved={:?}",job.root,job.kind,verified','db={} proved={:?}",job.root,job.kind,verified,self.store.kind.file_name()'))

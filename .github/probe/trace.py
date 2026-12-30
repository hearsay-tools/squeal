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
shared=journal/'shared.rs'
if 'let all = Grown::All;' in shared.read_text():
    add(shared,'let all = Grown::All;', '"FULL delayed {}",id')
else:
    add(shared,'match (&mut publication.missed, files)', '"{} delayed {}",if files.is_some(){"narrow"}else{"FULL"},id')
    add(assembly/'writer/first.rs','return false;\n            }\n            // Bound','"refused_absent {} new={} unclaimed={}",self.worktree,new,index.unclaimed(&self.ledger,id)')
add(journal.parent/'writer/transaction.rs','let (whole, rows) = (committed - start, db.total_changes() - before);','"rows {}",db.total_changes()-before')
add(journal.parent/'service/hooks/drive/trace.rs','let Some(line) = self.line(reply) else {','"hook {}",self.head.as_millis()')
file=assembly/'mod.rs'; file.write_text(file.read_text().replace('enum State {','#[derive(Debug)]\nenum State {'))

add(assembly/'quiet.rs','self.state = State::Quiet;', '"sleep {}",self.worktree')
add(assembly/'later.rs','self.reconcile();\n        }\n        look', '"wake {}",self.worktree')

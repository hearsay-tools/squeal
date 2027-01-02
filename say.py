"""Puts prints in: what bars a run, and what is decided. For a probe only."""
import re
B='rust/crates/squeal-engine/src/assembly/'
def sub(f,a,b):
    s=open(B+f).read(); assert s.count(a)==1,(f,s.count(a),a); open(B+f,'w').write(s.replace(a,b))
sub('writer.rs','''                    } else {
                        f.barred.insert(id);''','''                    } else {
                        eprintln!("SAY barred {} named {named} anew {anew} files_only {files_only} redeclared {redeclared} env {:?} created {:?} excluded {:?} presence {:?}", file.path,
                            env.iter().map(|p| String::from_utf8_lossy(self.ledger.paths().resolve(*p).unwrap()).into_owned()).collect::<Vec<_>>(),
                            self.inventory.index.as_ref().and_then(|i| i.get(&self.ledger, file)).map(|k| k.created.iter().map(|p| env.contains(p)).collect::<Vec<_>>()),
                            self.inventory.index.as_ref().and_then(|i| i.get(&self.ledger, file)).map(|k| k.excluded.iter().map(|p| env.contains(p)).collect::<Vec<_>>()),
                            presence.len());
                        f.barred.insert(id);''')
sub('run.rs','''        let invalid = batch.end == End::Invalid''','''        for file in &batch.files {
            if file.file.path.starts_with('w') || file.decision != Decision::Accepted {
                let id = self.inventory.id(&self.ledger, &file.file);
                let f = self.flights.first().unwrap();
                eprintln!("SAY end {:?} {} {:?} bar_all {} barred {:?} by_run {:?} env {:?} why {:?} detached {} needs {} unproven {} tentative {} key_now {:?} sent {:?}", batch.end, file.file.path, file.decision, f.bar_all,
                    id.map(|i| f.barred.contains(&i)), id.map(|i| f.by_run.contains(&i)), id.map(|i| f.env.contains_key(&i)),
                    file.states.iter().map(|s| (s.outcome, s.summary.clone())).collect::<Vec<_>>(),
                    f.detached, f.needs_proof(), unproven.contains(&file.file), tentative,
                    self.inventory.index.as_ref().and_then(|i| i.get(&self.ledger, &file.file)).map(|k| k.key.clone()),
                    id.and_then(|i| self.scheduler.selected(f.tier.id, i)).map(|w| w.key.clone()));
            }
        }
        let invalid = batch.end == End::Invalid''')
s=open(B+'folders.rs').read()
s=s.replace('                f.barred.extend(&theirs);','                eprintln!("SAY folders bar {theirs:?}");\n                f.barred.extend(&theirs);').replace('            f.barred.insert(*id);','            eprintln!("SAY folders bar one {id:?}");\n            f.barred.insert(*id);')
open(B+'folders.rs','w').write(s)

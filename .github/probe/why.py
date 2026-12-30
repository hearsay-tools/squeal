"""Say why a withdrawal takes every key: each condition of subset, without the short cuts."""
import pathlib
A=pathlib.Path('rust/crates/squeal-engine/src')
def sub(path,old,new,n=1):
    p=A/path; s=p.read_text(); assert s.count(old)==n,(path,old,s.count(old)); p.write_text(s.replace(old,new))
def say(fmt,*args):
    return '{ use std::io::Write as _; let _ = std::fs::OpenOptions::new().append(true).create(true).open(env!("PROBE")).unwrap().write_all(format!("'+fmt+'\\n",'+','.join(args)+').as_bytes()); }\n'
sub('assembly/writer.rs','''        let batch = self.pass.as_ref()?;
        let stage = batch.pass.revision();
        let index = self.inventory.index.as_ref()?;
        let impact = batch.impact.as_ref()?;
''','''        let batch = self.pass.as_ref()?;
        let stage = batch.pass.revision();
'''+say('WHY revision={:?} index={} impact={} first={}','stage.number()','self.inventory.index.is_some()','batch.impact.is_some()','batch.first')+'''
        let index = self.inventory.index.as_ref()?;
        let impact = batch.impact.as_ref()?;
        {
            let (mut globs, mut loose, mut unmade, mut gap, mut none, mut lazy_n, mut union) = (0, 0, 0, 0, 0, 0, 0);
            let mut some = vec![];
            let mut lazy = Lazy::default();
            for (id, _, key) in self.inventory.rows() {
                let is = [
                    key.unproven_globs,
                    stage.number().is_none() && (!key.loose.is_empty() || key.outside.is_some()),
                    !key.unmade.is_empty(),
                    self.inventory.gap(id).is_some(),
                    key.imports.is_none(),
                    key.imports.is_some() && !lazy.all_inputs(key),
                ];
                globs += usize::from(is[0]); loose += usize::from(is[1]); unmade += usize::from(is[2]);
                gap += usize::from(is[3]); none += usize::from(is[4]); lazy_n += usize::from(is[5]);
                if is.contains(&true) { union += 1; if some.len() < 4 { some.push(self.inventory.file(&self.ledger, id).path); } }
            }
'''+say('  state confirmed={} readers_ok={} healthy={} fresh={} tentative={} partial={} restart={} held={} lost={} force={} withdraw_next={} head_same={} unmerged={:?} moved={} changes={} touched={} new_or_gone={} patches={} listing_readers={} not_bytes_alone={:?}',
 'batch.environment_confirmed','self.can_name_readers()','self.hosts.iter().all(Host::healthy)','index.fresh(&self.ledger)','self.tentative_inventory()','self.inventory.partial','self.restart','self.held()','batch.lost','batch.force_withdrawal','self.withdraw_next','self.ledger.head().is_some_and(|h| h.head == stage.head().head)','stage.head().unmerged.as_ref().map(|u| u.len())','batch.pass.moved().len()','stage.changes().len()','stage.touched().len()','stage.changes().iter().filter(|c| c.old_hash.is_none() || c.new_hash.is_none()).count()','impact.patches','impact.listing_readers.len()','impact.invalidations.iter().filter(|i| !scan::incremental(i)).map(|i| i.path.to_string()).collect::<Vec<_>>()')
+say('  files affected={} limit={} rows={} globs={} loose={} unmade={} gap={} no_imports={} lazy={} union={} {:?}','impact.affected.len()','self.inventory.len() / 4','self.inventory.len()','globs','loose','unmade','gap','none','lazy_n','union','some')
+say('  installs={:?} shared={:?}','index.installs_match(self.reg.env.root()).map_err(|e| e.to_string())','self.shared_stands(index, &batch.pass, |_, _| false).map_err(|e| e.to_string())')+'''
        }
''')
sub('assembly/writer.rs','        let mut files: Vec<_> = files.into_iter().collect();\n        files.sort_unstable_by(|a, b| (&a.project',say('  NARROW {}','files.len()')+'        let mut files: Vec<_> = files.into_iter().collect();\n        files.sort_unstable_by(|a, b| (&a.project')
sub('assembly/confirm/manifests.rs','            if !same {\n',"            if !same {\n"+say('    shared differs {}','String::from_utf8_lossy(name)'))
sub('assembly/confirm/manifests.rs','            if !disk.no_new_files(dir, NAMES, known)? {\n','            if !disk.no_new_files(dir, NAMES, known)? {\n'+say('    new manifest in {:?}','dir'))
sub('keying/reads.rs','            let Some(replay) = &project.replay else {\n','            let Some(replay) = &project.replay else {\n'+say('    install {} has no replay','name'))
sub('keying/reads.rs','                same &= keys.installed == project.installed;\n','                same &= keys.installed == project.installed;\n'+say('    install {} proven={} deps_note={} key_note={} marker={:?} whole_same={} environment_same={}','name','proven','deps.note.is_some()','project.note.is_some()','replay.marker.as_ref().map(|l| l.matches(&source.disk))','keys.installed == project.installed','keys.environment == project.environment.descriptor.installed_dependencies'))
sub('keying/reads.rs','                if source.scans_complete.get() {\n                    kept',say('    install {} scans_complete={} kept={}','name','source.scans_complete.get()','kept.len()')+'                if source.scans_complete.get() {\n                    kept')
sub('keying/reads.rs','        let mut replay = Self {\n            root: host.root',say('  capture files={} environment_packages={} without_packages={} with_manifest={} {:?}','files.len()','host.packages.is_some()','files.iter().filter(|f| f.closure.packages.is_none()).count()','files.iter().filter(|f| f.closure.packages.as_ref().is_some_and(|p| p.imports.iter().chain(&p.runner).any(|i| i.manifest))).count()','files.iter().filter(|f| f.closure.packages.as_ref().is_none_or(|p| p.imports.iter().chain(&p.runner).any(|i| i.manifest))).take(5).map(|f| f.closure.test_file.path.to_string()).collect::<Vec<_>>()')+'        let mut replay = Self {\n            root: host.root')

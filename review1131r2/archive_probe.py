import pathlib,subprocess,shutil,json,os
R=pathlib.Path.cwd();T=pathlib.Path('/tmp/r2-archive');(T/'src/assembly/logs').mkdir(parents=True,exist_ok=True)
(T/'Cargo.toml').write_text('[package]\nname="review1131r2"\nversion="0.0.0"\nedition="2024"\n[dependencies]\nrustix={version="1",features=["fs","time"]}\n')
(T/'src/lib.rs').write_text('''#![allow(dead_code,unused_imports)]
mod folder;
pub mod assembly {
 pub struct WorktreeEngine {flights:Vec<Flight>}
 struct Flight {logs:logs::RunLogs}
 struct Pending {batch:Batch}
 struct Batch {run:Run}
 struct Run {run_id:String}
 impl WorktreeEngine { fn pending_run(&self)->Option<Pending>{None} }
 mod logs;
}
''')
src=R/'rust/crates/squeal-engine/src';shutil.copy(src/'folder.rs',T/'src/folder.rs');shutil.copy(src/'assembly/logs.rs',T/'src/assembly/logs.rs');original=(src/'assembly/logs/archive.rs').read_text();target=T/'src/assembly/logs/archive.rs'
mutations={
 'rename-stage-no-replace':('name, dst, PART, RenameFlags::NOREPLACE','name, dst, PART, RenameFlags::empty()'),
 'rename-final-no-replace':('PART, dst, name, RenameFlags::NOREPLACE','PART, dst, name, RenameFlags::empty()'),
 'moved-identity':('(moved.st_dev, moved.st_ino) != (st.st_dev, st.st_ino)','false'),
 'moved-single-link':('|| moved.st_nlink != 1',''),
 'transferred-private-mode':('fchmod(&file, Mode::from_raw_mode(0o600))?;','fchmod(&file, Mode::from_raw_mode(0o666))?;'),
 'fallback-snapshot-length':('io::copy(&mut file.take(meta.len()),','io::copy(&mut &file,'),
 'fallback-unlink-partial':('unlinkat(dst, name, AtFlags::empty())?;',''),
 'saved-on-success':('self.saved = true;',''),
 'drop-on-failure':('if !self.saved','if false'),
 'discard-clear-owned':('clear(&self.dir, 16, &mut 8192)?;',''),
 'discard-current-identity':('(own.st_dev, own.st_ino) != (current.st_dev, current.st_ino)','false'),
}
results=[]
for name,body in [('control',original)]+[(k,original.replace(a,b)) for k,(a,b) in mutations.items()]:
 if name!='control' and body==original:raise RuntimeError('invalid replacement '+name)
 target.write_text(body);p=subprocess.run(['cargo','test','--manifest-path',str(T/'Cargo.toml'),'-j','6','--','--nocapture','--test-threads=1'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=240)
 compile_error='could not compile' in p.stdout.decode(errors='replace');status=('compile-error' if compile_error else ('killed' if p.returncode else 'survived')) if name!='control' else ('control-failed' if p.returncode else 'control-pass')
 print(p.stdout.decode(errors='replace'),flush=True);row={'mutation':name,'outcome':status,'exit':p.returncode};results.append(row);print(json.dumps(row),flush=True)
 if name=='control' and p.returncode:raise SystemExit(p.returncode)
print(json.dumps({'mutation-summary':results}),flush=True)
target.write_text(original+(R/'review1131r2/archive_extra.rs').read_text());p=subprocess.run(['cargo','test','--manifest-path',str(T/'Cargo.toml'),'-j','6','review_r2_','--','--nocapture','--test-threads=1'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=300);print(p.stdout.decode(errors='replace'),flush=True);raise SystemExit(p.returncode)

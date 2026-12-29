import pathlib,subprocess,shutil,json,tempfile,os
root=pathlib.Path.cwd(); top=pathlib.Path('/tmp/review1131-mutations');top.mkdir(exist_ok=True)
(top/'src/assembly/logs').mkdir(parents=True,exist_ok=True)
(top/'Cargo.toml').write_text('[package]\nname="review1131"\nversion="0.0.0"\nedition="2024"\n[dependencies]\nrustix={version="1",features=["fs"]}\n')
(top/'src/lib.rs').write_text('''#![allow(dead_code,unused_imports)]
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
src=root/'rust/crates/squeal-engine/src'
shutil.copy(src/'folder.rs',top/'src/folder.rs');shutil.copy(src/'assembly/logs.rs',top/'src/assembly/logs.rs')
original=(src/'assembly/logs/archive.rs').read_text();target=top/'src/assembly/logs/archive.rs'
# Each mutant removes one guard in the actual candidate source; unchanged original tests discriminate.
mutations={
 'component':('if name.is_empty() || matches!(name, "." | "..") || name.contains(\'/\') {','if false {'),
 'exclusive-directory':('(new || e != rustix::io::Errno::EXIST)','(e != rustix::io::Errno::EXIST)'),
 'regular-before':('FileType::from_raw_mode(st.st_mode) != FileType::RegularFile || ',''),
 'regular-after':('!meta.is_file()','false'),
 'source-no-follow':('OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK','OFlags::RDONLY | OFlags::NONBLOCK'),
 'source-nonblock':('OFlags::NOFOLLOW | OFlags::NONBLOCK','OFlags::NOFOLLOW'),
 'output-no-follow':('OFlags::CLOEXEC | OFlags::NOFOLLOW','OFlags::CLOEXEC'),
 'private-file-mode':('Mode::from_raw_mode(0o600)','Mode::from_raw_mode(0o666)'),
 'private-dir-mode':('Mode::from_raw_mode(0o700)','Mode::from_raw_mode(0o777)'),
 'stream-digits':('!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())','true'),
 'exclusive-file':('OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY','OFlags::CREATE | OFlags::WRONLY'),
 'hardlink-before':('|| st.st_nlink != 1',''),
 'hardlink-after':('|| meta.nlink() != 1',''),
 'identity-after':('|| (meta.dev(), meta.ino()) != (st.st_dev as u64, st.st_ino as u64)',''),
 'snapshot-length':('io::copy(&mut file.take(meta.len()),','io::copy(&mut &file,'),
 'entry-budget':('        *left = left\n            .checked_sub(1)\n            .ok_or_else(|| io::Error::other("run log entry limit"))?;',''),
 'file-allowlist':('(Project, _) if name == "run.json" || stream(name) =>','(Project, _) =>'),
 'directory-type':('if FileType::from_raw_mode(statat(src, name, AtFlags::SYMLINK_NOFOLLOW)?.st_mode)\n            == FileType::Directory','if true'),
}
results=[]
for name,body in [('control',original)]+[(name,original.replace(a,b)) for name,(a,b) in mutations.items()]:
 if name!='control' and body==original: print(json.dumps({'mutation':name,'invalid':'replacement not found'}),flush=True);continue
 target.write_text(body)
 p=subprocess.run(['cargo','test','--manifest-path',str(top/'Cargo.toml'),'-j','6','--','--nocapture','--test-threads=1'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=180)
 status='killed' if p.returncode else 'survived'
 if name=='control': status='control-pass' if not p.returncode else 'control-failed'
 print(p.stdout.decode(),flush=True)
 v={'mutation':name,'outcome':status,'exit':p.returncode};results.append(v);print(json.dumps(v),flush=True)
 if name=='control' and p.returncode: break
# The no-follow guard belongs to the parent's DIR constant.
if results and results[0]['exit']==0:
 target.write_text(original);p=top/'src/assembly/logs.rs';p.write_text(p.read_text().replace('.union(OFlags::NOFOLLOW)',''))
 run=subprocess.run(['cargo','test','--manifest-path',str(top/'Cargo.toml'),'-j','6','--','--nocapture'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=180)
 print(run.stdout.decode(),flush=True);results.append({'mutation':'directory-no-follow','outcome':'killed' if run.returncode else 'survived','exit':run.returncode})
print(json.dumps({'mutation-summary':results}),flush=True)

# Exercise review-only cost and static checks against unmodified helper code.
shutil.copy(src/'assembly/logs.rs',top/'src/assembly/logs.rs')
target.write_text(original+(root/'review1131/helper-cost.rs').read_text())
p=subprocess.run(['cargo','test','--manifest-path',str(top/'Cargo.toml'),'-j','6','review1131_','--','--nocapture','--test-threads=1'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=180)
print(p.stdout.decode(),flush=True)
print(json.dumps({'review-helper-tests-exit':p.returncode}),flush=True)

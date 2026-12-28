from pathlib import Path
import subprocess,os
base=Path('rust/crates/squeal-engine/src/listing')
paths={str(p):p.read_text() for p in (base/'views.rs',base/'trees.rs',base/'mod.rs',base/'scratch/unmoved.rs')}
p=base/'views.rs'
p.write_text(p.read_text()+'\n#[cfg(test)]\nthread_local!(pub(in crate::listing) static VERIFY_MUTATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });\n')
p=base/'mod.rs'
s=p.read_text().replace('let top_moved = self.top_moved(&top);', '''#[cfg(test)]
        if crate::listing::views::VERIFY_MUTATE.get() { std::fs::write(self.repo.root.join("src/sub/late.ignored"), "late")?; }
        let top_moved = self.top_moved(&top);''')
p.write_text(s)
p=base/'scratch/tests.rs'; p.write_text(p.read_text()+'\n'+Path('review-probes/guards.rs').read_text())
patched={str(p):p.read_text() for p in (base/'views.rs',base/'trees.rs',base/'mod.rs',base/'scratch/unmoved.rs')}
def run(label,test):
    r=subprocess.run(['cargo','test','--locked','-j','4','-p','squeal-engine','--lib',test,'--','--nocapture','--test-threads=1'],cwd='rust',stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
    Path(os.environ['RUNNER_TEMP'],label+'.log').write_text(r.stdout)
    lines=[x for x in r.stdout.splitlines() if x.startswith(('test ','error','thread ')) or 'panicked' in x or 'stamp was reused' in x or 'ignored' in x or 'escaped' in x]
    print(label,'exit',r.returncode, '\n'+'\n'.join(lines[-20:]),flush=True)
    return r
r=run('guard-original','review_guard_')
assert r.returncode==0,r.stdout
mutations=[
 ('no-settled','views.rs','id.proof(Duration::from_millis(ms)).is_some()','{ let _ = ms; true }','review_guard_recent_stamp'),
 ('zero-margin','views.rs','at.saturating_sub(2_000)','at.saturating_sub(0)','review_guard_two_second_margin'),
 ('mtime-only','scratch/unmoved.rs','s.st_ctime,\n            s.st_ctime_nsec as i64,','s.st_mtime,\n            s.st_mtime_nsec as i64,','review_guard_ctime'),
 ('no-verify','mod.rs','walk.verify(threads, &root)?;','// omitted walk verification','review_guard_verify_after_view'),
 ('trust-all','inspect.rs','if !self.moving {','if !self.moving { return true; }\n        if !self.moving {','review_guard_untrusted_fs'),
 ('ignore-loss','mod.rs','hints.lost.is_none() && !watch.needs_rearm() && root.trusts_times()','!watch.needs_rearm() && root.trusts_times()','a_settled_view_saves_both_descents'),
]
# inspect was not patched above, but each mutation needs an exact reset.
patched[str(base/'inspect.rs')]=(base/'inspect.rs').read_text()
for label,file,old,new,test in mutations:
    for name,text in patched.items(): Path(name).write_text(text)
    p=base/file;s=p.read_text();assert old in s,(label,old);p.write_text(s.replace(old,new,1))
    r=run('mutation-'+label,test)
    assert r.returncode!=0 and 'test result: FAILED' in r.stdout,(label,r.stdout)
for name,text in patched.items(): Path(name).write_text(text)
print('MUTATION FINAL six named reds; original five guards green',flush=True)

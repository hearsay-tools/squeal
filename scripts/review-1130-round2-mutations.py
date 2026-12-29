"""One repair mutation at a time; isolated probe branch, unchanged candidate inputs."""
import os,pathlib,subprocess,time
root=pathlib.Path('rust');complete=root/'crates/squeal-engine/src/assembly/complete.rs';claim=root/'crates/squeal-engine/src/assembly/run/claims.rs'
cases=[
 ('admission-lookup',claim,'&& self.may_lookup(file, key)','&& true'),
 ('nonempty-key',claim,'&& !key.is_empty()','&& true'),
 ('lookup-forced',complete,'!self.forced(file)','true'),
 ('lookup-own-key',complete,'k.key.as_deref() != Some(key)','true'),
 ('lookup-tentative',complete,'!self.tentative_inventory() && k.key.as_deref() != Some(key)','k.key.as_deref() != Some(key)'),
 ('listing-lookup',complete,'if !self.may_lookup(f, &key.key)','if false'),
]
env=dict(os.environ,REVIEW_RUNNER='pytest',REVIEW_REPEATS='1')
cmd=['cargo','test','--locked','-j','6','-p','squeal-daemon','--test','registration_hosted']
def test(label):
    start=time.monotonic();state='survived';rc=0
    for name in ['hosted::share::','review_round2_owed']:
        proc=subprocess.run([*cmd,name,'--','--ignored','--nocapture','--test-threads=1'],cwd=root,env=env,capture_output=True,text=True,timeout=240)
        pathlib.Path('/tmp/r2-mutation-'+label+'-'+name.replace(':','')+'.log').write_text(proc.stdout+proc.stderr)
        if 'could not compile' in proc.stderr:state='compile-error';rc=proc.returncode;break
        if proc.returncode:state='killed';rc=proc.returncode;print('\n'.join((proc.stdout+proc.stderr).splitlines()[-12:]),flush=True);break
    print(f'RAW_R2_MUTATION guard={label} state={state} exit={rc} elapsed_ms={int((time.monotonic()-start)*1000)}',flush=True)
    return state
assert test('baseline')=='survived'
for name,path,old,new in cases:
    original=path.read_text();assert old in original,(name,old)
    try:path.write_text(original.replace(old,new,1));test(name)
    finally:path.write_text(original)

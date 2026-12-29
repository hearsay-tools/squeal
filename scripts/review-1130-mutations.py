"""Disposable probes only. Mutations never enter the candidate or its review commit."""
import os, pathlib, signal, subprocess, time

root = pathlib.Path('rust')
section = os.environ.get('MUTATION_SECTION', 'scheduler')
scheduler = 'crates/squeal-scheduler/src/claims.rs'
engine = 'crates/squeal-engine/src/assembly/run/claims.rs'
daemon = 'crates/squeal-daemon/src/registration/drive/claims.rs'
cases = [
 ('phase',scheduler,'self.phase.goes_on(&[])','true'),
 ('forced',scheduler,'!self.work.forced','true'),
 ('second',scheduler,'!self.work.second','true'),
 ('key',scheduler,'self.work.key == key','true'),
 ('edited',scheduler,'!self.work.edited','true'),
 ('origin',scheduler,'self.origin != Origin::Edit','true'),
 ('explicit',scheduler,'!e.explicit && e.claim.until.is_none_or(|end| now < end)','e.claim.until.is_none_or(|end| now < end)'),
 ('share-deadline',scheduler,'e.claim.until.is_none_or(|end| now < end)','true'),
 ('wait-deadline',scheduler,'_ if e.explicit || now >= end','_ if e.explicit'),
] if section == 'scheduler' else [
 ('lookup-source',engine,'self.remote.lookup.results.is_some()','true'),
 ('row-key',engine,'row.key == key','true'),
 ('tentative',engine,'!self.tentative_inventory()','true'),
 ('saves-key',engine,'self.inventory.saving(id, row, false).keeps_key()','true'),
 ('gap',engine,'self.inventory.gap(id).is_none()','true'),
 ('host',engine,'self.hosts.get(part).is_some()','true'),
 ('stands-at',engine,'self.stands_at(index, part, &file.project, row)','true'),
 ('imports',engine,'row.imports.is_some()','true'),
 ('checked-result',daemon,'Some(&run) != checked.as_ref()','true'),
 ('stable-heartbeat',daemon,'row.get::<_, bool>(1)?','false'),
]
if os.environ.get('MUTATION_GUARD'):
    cases=[case for case in cases if case[0]==os.environ['MUTATION_GUARD']]
command = ['cargo','test','--locked','-j','6','-p',
 'squeal-scheduler' if section=='scheduler' else 'squeal-daemon','--test',
 'deferred' if section=='scheduler' else 'registration_hosted']
command += ['--','--nocapture','--test-threads=1'] if section=='scheduler' else ['hosted::share::','--','--ignored','--nocapture','--test-threads=1']

def run(label):
    began=time.monotonic()
    with open('/tmp/mutation-'+label+'.log','w') as log:
        child=subprocess.Popen(command,cwd=root,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
        try: rc=child.wait(timeout=180)
        except subprocess.TimeoutExpired:
            os.killpg(child.pid,signal.SIGKILL);child.wait();rc=124
    output=pathlib.Path('/tmp/mutation-'+label+'.log').read_text()
    compile_error='could not compile' in output
    state='compile-error' if compile_error else ('survived' if rc==0 else 'killed')
    print(f'RAW_MUTATION section={section} guard={label} state={state} exit={rc} elapsed_ms={int((time.monotonic()-began)*1000)}',flush=True)
    print('\n'.join(output.splitlines()[-18:]),flush=True)
    return rc

assert run('baseline')==0, 'unmutated focused checks must pass before judging mutations'
for name,file,old,new in cases:
    path=root/file
    original=path.read_text()
    assert old in original,(name,old)
    try:
        path.write_text(original.replace(old,new,1));run(name)
    finally:path.write_text(original)

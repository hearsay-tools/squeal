#!/usr/bin/env python3
import json, os, pathlib, shlex, subprocess, sys, time
root=pathlib.Path.cwd(); out=root/'review-rows';out.mkdir(exist_ok=True)
m=json.loads((root/'review-probes/253/mutations.json').read_text())[int(sys.argv[1])]
env={**os.environ,'SQUEAL_NODE':os.environ['REVIEW_NODE'],'SQUEAL_PEER_NODE':os.environ['REVIEW_NODE']}
args=['cargo','test','--locked','-j','6','--features','squeal-daemon/dev-harness',*shlex.split(m['tests']),'--','--nocapture','--test-threads=1']
# Avoid inherited environmental variables affecting the focused CLI fixtures.
def run(phase):
    start=time.monotonic()
    p=subprocess.run(args,cwd=root/'rust',env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
    (out/(m['id']+'-'+phase+'.log')).write_text(p.stdout)
    print(p.stdout,flush=True)
    tested=('running 0 tests' not in p.stdout and 'test result:' in p.stdout)
    return {'code':p.returncode,'seconds':round(time.monotonic()-start,3),'tested':tested,'assertionFailed':'test result: FAILED' in p.stdout}
before=run('baseline')
assert before['code']==0 and before['tested'],before
p=root/m['path']; original=p.read_text();assert original.count(m['old'])==1,m
try:
    p.write_text(original.replace(m['old'],m['new']))
    after=run('mutant')
finally:p.write_text(original)
result={**m,'baseline':before,'mutant':after,'outcome':'RED' if after['assertionFailed'] else 'SURVIVED' if after['code']==0 else 'BUILD-OR-HARNESS-FAILURE'}
(out/(m['id']+'.json')).write_text(json.dumps(result,indent=2)+'\n');print('ROW',json.dumps(result),flush=True)
assert result['outcome']!='BUILD-OR-HARNESS-FAILURE',result

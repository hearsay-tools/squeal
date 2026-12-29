"""CI-only driver; records failures without replacing source under review."""
import json
import os
from pathlib import Path
import subprocess
import sys

assert os.environ.get('GITHUB_ACTIONS') == 'true'
probe=Path('scripts/review-1152.py').resolve()
temp=Path(os.environ['RUNNER_TEMP'])
target=Path(os.environ['CARGO_TARGET_DIR'])

def run(label,args,cwd,timeout=1200,env=None):
    log=temp/('review-'+label+'.log')
    with log.open('w') as f:
        try:
            code=subprocess.run(args,cwd=cwd,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=timeout).returncode
        except subprocess.TimeoutExpired: code=124
    print(json.dumps(dict(command=args,label=label,code=code)),flush=True)
    print(log.read_text() if 'probes' in label else log.read_text()[-25000:],flush=True)
    return code

for label in ['base','head']:
    root=temp/label
    if run(label+'-install',['pnpm','install','--frozen-lockfile'],root): continue
    run(label+'-build',['pnpm','run','build'],root)
    env=dict(os.environ,SQUEAL_NODE=subprocess.check_output(['which','node'],text=True).strip(),SQUEAL_PEER_NODE=os.environ['FLOOR_NODE'])
    (target/'tmp').mkdir(parents=True,exist_ok=True)
    build=run(label+'-compile',['cargo','build','--locked','-j','6','-p','squeal-cli'],root/'rust',2400,env)
    if build: continue
    env['SQUEAL_BIN']=str(target/'debug/squeal')
    run(label+'-probes',[sys.executable,str(probe),str(root),str(target/'debug/squeal'),label],root,3600,env)
    run(label+'-clean',['git','status','--short'],root)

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
    print(log.read_text()[-25000:],flush=True)
    return code

for label in ['base','head']:
    root=temp/label
    if run(label+'-install',['pnpm','install','--frozen-lockfile'],root): continue
    for check in ['lint','typecheck','build']:
        run(label+'-'+check,['pnpm','run',check],root)
    env=dict(os.environ,SQUEAL_NODE=subprocess.check_output(['which','node'],text=True).strip(),SQUEAL_PEER_NODE=os.environ['FLOOR_NODE'])
    (target/'tmp').mkdir(parents=True,exist_ok=True)
    run(label+'-fmt',['cargo','fmt','--check'],root/'rust')
    build=run(label+'-compile',['cargo','test','--locked','-j','6','-p','squeal-cli','--test','cli','--no-run','--message-format=json'],root/'rust',2400,env)
    if build: continue
    # There is no integration-test target named update. It is a module of cli.
    run(label+'-update',['cargo','test','--locked','-j','6','-p','squeal-cli','--test','cli','--','update::','--nocapture','--test-threads=1'],root/'rust',1800,env)
    run(label+'-clippy',['cargo','clippy','--locked','-j','6','-p','squeal-cli','--all-targets','--','-D','warnings'],root/'rust',1200,env)
    tests=sorted(str(p.relative_to(root)) for p in (root/'test/cli').glob('install-sh*.test.ts'))
    env['SQUEAL_BIN']=str(target/'debug/squeal')
    run(label+'-installer',['pnpm','exec','vitest','run',*tests,'--reporter=verbose','--maxWorkers=1'],root,1800,env)
    run(label+'-floor',['pnpm','exec','vitest','run','test/cli/install-sh-rust.test.ts','--reporter=verbose','--maxWorkers=1'],root,1200,dict(env,PATH=str(Path(os.environ['FLOOR_NODE']).parent)+os.pathsep+os.environ['PATH']))
    run(label+'-probes',[sys.executable,str(probe),str(root),str(target/'debug/squeal'),label],root,3600,env)
    run(label+'-clean',['git','status','--short'],root)

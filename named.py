import os, sys, tempfile, subprocess as sp, json, shutil
from pathlib import Path
src=Path(sys.argv[1]); expected=int(sys.argv[2]); value=int(sys.argv[3]); cli=os.environ['SQUEAL_BIN']
home=Path(tempfile.mkdtemp()).resolve(); root=home/'repo'; remote=os.getenv('HUNT_MACHINE')=='1'
shutil.copytree(src,root,symlinks=True,ignore=shutil.ignore_patterns('.git'))
env=dict(HOME=str(home),XDG_RUNTIME_DIR=str(home),TMPDIR=str(home),PATH=str(home)+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1')
if remote:
    previous=src.parent
    pools=json.loads((previous/'.config/squeal/pools.json').read_text()); lane=next(iter(pools['repositories'].values()))
    pools['repositories']={str(root):lane}; (home/'.config/squeal').mkdir(parents=True)
    (home/'.config/squeal/pools.json').write_text(json.dumps(pools))
    shutil.copy2(previous/'ssh',home/'ssh')
def run(*a,check=True):
    p=sp.run(a,cwd=root,env=env,capture_output=True,text=True,timeout=100)
    if check and p.returncode: raise RuntimeError((a,p.returncode,p.stdout[-1200:],p.stderr[-1200:]))
    return p
cfg=root/'vitest.config.mjs'; text=cfg.read_text(); cfg.write_text(text.replace(f"'{value}'",f"'{value+1}'"))
run('git','init','-q');run('git','add','.');run('git','-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed')
def wait(names,code):
    p=run(cli,'status','--wait=60000','--json',*names,check=False)
    s=json.loads(p.stdout)['selection']; print('named CLI',remote,names,'expected',code,'got',s['result'],s.get('reason'))
    assert s['code']==p.returncode==code and len(s['testFiles'])==len(names) and all(f['state']=='current' for f in s['testFiles']), (s,p.stderr[-1000:])
try:
    run(cli,'start'); wait(['conf.test.mjs'],int(value%2==0)); cfg.write_text(text); wait(['conf.test.mjs','list.test.mjs'],expected)
finally: run(cli,'stop')

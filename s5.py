"""Throwaway S5 runner checks. GitHub Actions only."""
import json, os, shutil, subprocess as sp, sys, tempfile, time
from pathlib import Path
stable,beta,case=sys.argv[1:]
with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as work:
 for mode in ('smoke',case):
  for side,entry in [('stable',stable),('beta',beta)]:
   base=Path(work)/mode/side
   home,root,tmp=[base/x for x in ('home','repo','tmp')]
   for d in (root,home,tmp,home/'runtime'): d.mkdir(mode=0o700,parents=True)
   env={'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(tmp),
        'XDG_CONFIG_HOME':str(home/'.config'),'XDG_CACHE_HOME':str(home/'.cache'),
        'XDG_DATA_HOME':str(home/'.local/share'),'XDG_RUNTIME_DIR':str(home/'runtime'),
        'GIT_CONFIG_NOSYSTEM':'1','GIT_NO_REPLACE_OBJECTS':'1','LANG':'C.UTF-8',
        'CLAUDE_PLUGIN_ROOT':str(Path(entry).parents[2 if side=='stable' else 1]),
        'CLAUDE_PLUGIN_DATA':str(home/'plugin-data')}
   cmd=['node',entry] if side=='stable' else [entry]
   def run(*args,check=True):
    p=sp.run(args,cwd=root,env=env,text=True,capture_output=True,timeout=60)
    if check and p.returncode: print(p.stderr); p.check_returncode()
    return p
   def call(*args):
    p=run(*cmd,*args,check=False)
    print(mode,side,args,p.returncode,(p.stdout+p.stderr).replace(work,'<tmp>'))
    return p
   def write(path,text):
    f=root/path; f.parent.mkdir(parents=True,exist_ok=True); f.write_text(text)
   def config(): write('squeal.config.json',json.dumps(cfg))
   run('git','init','-qb','main')
   write('package.json','{"name":"probe","private":true}')
   write('.gitignore','node_modules/\n.venv/\n.pytest_cache/\n__pycache__/\n')
   cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
   if mode in ('smoke','notes'):
    cfg['nodeTest']=[{'name':'unit','include':['*.test.cjs']}]
    write('a.test.cjs',"require('node:test')('one',()=>{require('node:assert/strict').equal(1,"+('2' if mode=='smoke' else '1')+")});\n")
   import threading
   cfg['pytest']=[{'name':'small','include':['**/test_*.py'],'python':'.venv'}] if mode!='smoke' else []
   if mode!='smoke':
    write('tests/test_a.py','def test_one(): assert True\n')
    if mode!='listing':
     run('python3','-m','venv','.venv');run('.venv/bin/python','-m','pip','install','pytest==8.4.2')
     site=next((root/'.venv/lib').glob('python*/site-packages'))
    if mode=='groups':
     cfg['nodeTest']=[{'name':'unit','include':['*.test.cjs']}]
     cfg['checks']=[{'name':'low-'+runner,'runner':runner,'at':'edit','tests':[path],'limits':{'priority':'low'}} for runner,path in [('nodeTest','low.test.cjs'),('pytest','tests/test_a.py')]]
     write('tests/test_a.py',"import os,subprocess,pathlib\ndef test_io(): pathlib.Path(%r).write_bytes(subprocess.check_output(['ionice','-p',str(os.getpid())]))\n"%str(base/'pytest.io'))
     for name in ['fast','low']:
      write(name+'.test.cjs',"require('node:test')('io',()=>{require('fs').writeFileSync(%s,require('child_process').execFileSync('ionice',['-p',String(process.pid)]))})"%json.dumps(str(base/(name+'.io'))))
    if mode=='skip':
     write('tests/test_a.py',"import pytest\npytest.skip('no server',allow_module_level=True)\ndef test_one(): assert False\nclass TestGroup:\n def test_two(self): assert False\n@pytest.mark.parametrize('x',[1,2])\ndef test_p(x): assert x>0\n")
     write('tests/build/test_b.py','def test_build(): assert False\n')
    if mode=='listing':
     write('pytest.ini','[pytest]\nnorecursedirs =\n');write('.venv/test_env.py','def test_env(): assert False\n');write('tests/build/test_b.py','def test_build(): assert True\n')
    if mode=='plugin':
     write('tests/conftest.py',"def make(): return ['plug']\npytest_plugins=make()\n");write('plug.py','import pytest\n@pytest.fixture\ndef number(): return 42\n');write('tests/test_a.py','def test_one(number): assert number==42\n')
    if mode=='graph':
     write('pytest.ini','[pytest]\npythonpath = . src\n');write('tests/test_a.py',"from typing import Any, TYPE_CHECKING\nif TYPE_CHECKING:\n import types_only\nimport app\ndef test_one(): assert app.n==1\n")
     write('app.py','n=1\n');extras=['types_only.py','src/app.py','tests/typing/Any.py']
     for name in extras: write(name,'n=2\n')
    if mode in ('settle','absent'): (site/'pytest').rename(base/'aside')
    if mode=='churn':
     def churn():
      for i in range(106):
       (site/'review.pth').write_text('# %d\n'%i);time.sleep(.2)
   def stores():
    p=run('python3','-c',"import sqlite3; c=sqlite3.connect('file:.git/squeal/store.sqlite?mode=ro',uri=True); print(c.execute('select test_path,kind,full_name,outcome from results join checks on check_id=id').fetchall())",check=False)
    print(mode,side,'RESULTS',p.stdout,p.stderr)
   config();run('git','add','.');run('git','-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','fixture')
   thread=None
   try:
    if mode=='settle': thread=threading.Timer(1.7,lambda:(base/'aside').rename(site/'pytest'))
    if mode=='churn': thread=threading.Thread(target=churn)
    if thread: thread.start()
    begin=time.monotonic();start=call('start');result=call('run','--all','--wait','27000')
    print(mode,side,'elapsed',round(time.monotonic()-begin,3))
    if mode=='smoke':
     snap=json.loads(call('status','--full','--json').stdout)
     assert start.returncode==0 and result.returncode==1 and snap['available'] and len(snap['knownFailures'])==1
     print('SMOKE_EXECUTED',side)
    else:
     call('status','--notes');stores()
     if mode=='groups':
      for f in base.glob('*.io'): print(side,f.name,f.read_text())
     if mode=='graph':
      for name in extras:
       print(side,'EDIT',name);write(name,'n=3\n');time.sleep(1.2);call('run','--all','--wait','6000');stores()
     if mode=='listing':
      write('pytest.ini','[pytest]\nnorecursedirs = build\n');time.sleep(1.5);call('status','--notes')
     if mode=='settle':
      time.sleep(2);call('status','--notes')
   finally:
    if thread: thread.join()
    call('stop')

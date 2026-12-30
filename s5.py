"""Throwaway S5 runner checks. GitHub Actions only."""
import json, os, shutil, subprocess as sp, sys, tempfile, time
from pathlib import Path
stable,beta,case=sys.argv[1:]
with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as work:
 for mode in ('smoke',case):
  for side,entry in [('stable',stable),('candidate',beta)]:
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
   if mode in ['root','projects','shared','stop','mixed','workspace','edited']:
    (root/'node_modules').symlink_to(Path('stable/node_modules').resolve())
    write('package.json',json.dumps({'name':'probe','private':True,'devDependencies':{'vitest':json.loads(Path('stable/node_modules/vitest/package.json').read_text())['version']}}))
    write('a.test.mjs',"import {it} from 'vitest';it('one',()=>{})")
    settings={'globalSetup':['./setup.mjs']}
    if mode not in ('root','stop','edited'):
     settings={'projects':[{'test':{'name':name,'include':['a.test.mjs' if name=='b' or mode=='shared' else 'none.test.mjs'],'globalSetup':['./setup.mjs']}} for name in ['a','b']]}
    if mode in ('mixed','workspace'):
     settings={'projects':[{'test':{'name':name,'include':['a.test.mjs']}} for name in ['a','b']]}
     if mode=='mixed':settings['projects'][0]['test']['globalSetup']=['./setup.mjs']
     else:settings['globalSetup']=['./setup.mjs']
    write('vitest.config.mjs','export default '+json.dumps({'test':settings}))
    write('setup.mjs',"import {appendFileSync,existsSync} from 'node:fs';export default function(){appendFileSync(%s,'1');if(!existsSync(%s))throw new Error('setup-A-failed')}"%(json.dumps(str(base/'count')),json.dumps(str(base/'ok'))))
   if mode=='node':
    cfg['nodeTest']=[{'name':'unit','include':['*.test.cjs'],'prepare':{'command':['node','prepare.cjs']}}]
    write('a.test.cjs',"require('node:test')('one',()=>{});")
    write('prepare.cjs',"require('fs').appendFileSync(%s,'1');throw new Error('prepare-failed')"%json.dumps(str(base/'count')))
   if mode=='jest':
    (root/'node_modules').symlink_to(Path('stable/test/fixtures/jest/jest-30/node_modules').resolve())
    cfg['jest']=[{'name':'unit','config':'jest.config.cjs'}]
    write('jest.config.cjs',"module.exports={globalSetup:'./setup.cjs',testMatch:['**/*.test.js']}")
    write('setup.cjs',"module.exports=async()=>{require('fs').appendFileSync(%s,'1');throw new Error('setup-A-failed')}"%json.dumps(str(base/'count')))
    write('a.test.js',"test('one',()=>{})")
   if mode=='python':
    cfg['pytest']=[{'name':'small','include':['test_*.py'],'python':'.venv'}]
    run('python3','-m','venv','.venv');run('.venv/bin/python','-m','pip','install','pytest==8.4.2')
    write('test_a.py',"import pytest\n@pytest.fixture(scope='session')\ndef session(): raise RuntimeError('setup-A-failed')\ndef test_one(session): pass\n")
   config();run('git','add','.');run('git','-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','fixture')
   def stores():
    p=run('python3','-c',"import sqlite3; c=sqlite3.connect('file:.git/squeal/store.sqlite?mode=ro',uri=True); print(c.execute('select project,test_path,kind,full_name,outcome from results join checks on check_id=id').fetchall());print(c.execute('select project,test_path,c.kind,t.from_outcome,t.to_outcome from transitions t join checks c on check_id=c.id').fetchall())",check=False)
    print(mode,side,'RESULTS',p.stdout,p.stderr)
    if (base/'count').exists():print(side,'attempts',(base/'count').read_text())
    return p.stdout
   def hook(event,bundle):
    data={'session_id':'s5-probe','source':'startup','hook_event_name':event,'tool_calls':[{'tool_name':'Edit'}]}
    data['cwd']=str(root)
    args=['node',str(Path(entry).parent.parent/(bundle+'.mjs'))] if side=='stable' else cmd+['hook','claude-code',bundle]
    p=sp.run(args,cwd=root,env=env,input=json.dumps(data),text=True,capture_output=True,timeout=12)
    print(side,event,p.returncode,p.stdout,p.stderr)
    return p.stdout
   try:
    start=call('start')
    if mode!='smoke':
     hook('SessionStart','session-start');hook('UserPromptSubmit','user-prompt-submit');hook('PostToolBatch','post-tool-batch')
    result=call('run','--all','--wait','12000')
    if mode=='smoke':
     snap=json.loads(call('status','--full','--json').stdout)
     assert start.returncode==0 and result.returncode==1 and snap['available'] and len(snap['knownFailures'])==1
     print('SMOKE_EXECUTED',side)
    else:
     call('status','--notes');stores();time.sleep(.8)
     if mode=='stop':
      failure=hook('Stop','stop');follow=hook('PostToolBatch','post-tool-batch');print('NO_DUP',side,'FAIL' not in follow)
     else:
      failure=hook('PostToolBatch','post-tool-batch');hook('Stop','stop')
     if mode in ('root','projects','shared','stop','mixed','workspace','edited'):
      call('run','--all','--wait','12000');time.sleep(.8);repeat=hook('PostToolBatch','post-tool-batch');stores()
      if mode=='root':
       call('retry','setup.mjs');call('stop')
       if side=='candidate':
        rust_cmd=cmd;cmd=['node',stable];call('start');time.sleep(.9);call('status','--notes');stores();call('stop');cmd=rust_cmd
       call('start');time.sleep(.9);call('status','--notes')
      (base/'ok').touch()
      if mode=='edited':
       write('setup.mjs', (root/'setup.mjs').read_text() + '// edited')
       time.sleep(4);call('status','--wait','12000');stores()
      else: call(*(['retry','a.test.mjs'] if mode=='projects' else ['run','--all','--wait','12000']))
      time.sleep(3);call('status','--notes');summary=stores();recovery=hook('PostToolBatch','post-tool-batch')
      hook('Stop','stop');print('SETUP_PARITY',mode,side,'FAIL' in failure,'FAIL' not in repeat,'PASS' in recovery,summary.count("'setup'"))
      if side=='candidate':
       assert 'FAIL' in failure and 'setup-A-failed' in failure and 'FAIL' not in repeat and 'PASS' in recovery
       assert summary.count("'setup'")== (4 if mode in ('shared','workspace') else 2)
     hook('SessionEnd','session-end')
   finally: call('stop')

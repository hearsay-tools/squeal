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
   if mode in ('batch','fixture'):
    cfg['pytest']=[{'name':'small','include':['**/test_*.py'],'python':'.venv','batchSize':5}]
    run('python3','-m','venv','.venv');run('.venv/bin/python','-m','pip','install','pytest==8.4.2')
    if mode=='batch':
     cfg['checks']=[{'name':'integration','runner':'pytest','at':'edit','tests':['tests/**'],'limits':{'maxParallel':3,'maxWorkers':3}}]
     for name in ['a','b','c']:
      write('tests/test_'+name+'.py',"import os,pathlib\ndef test_io(): pathlib.Path(%r).write_text(str(os.getpid()))\n"%str(base/(name+'.pid')))
    else:
     write('pytest.ini','[pytest]\npythonpath = . src\n');write('tests/test_a.py',"import app\ndef test_one(): assert app.n==1\n")
     write('src/app/__init__.py','from .version import n\n');write('src/app/version.py','n=1\n')
   if mode=='prune':
    import hashlib
    cfg['nodeTest']=[{'name':'unit','include':['*.test.cjs']}];write('a.test.cjs',"require('node:test')('one',()=>{});")
    other=base/'unused';run('git','init','-q',str(other))
    release=base/'release.txt';key=str(other)
    registry=home/'.local/state/squeal/remote-machines.json'
    row=dict(provider='command',id='cmd:unused',worktreeId=hashlib.sha256(key.encode()).hexdigest()[:16],worktreeRoot=key,repositoryKey=key,destination='unused',sshArgs=[],places=dict(node='node',cache='c'),capabilities=dict(hasGitRepository=False,sleepOnIdle=False,ephemeralHostKey=False),status='awake',createdAt=1,lastUsedAt=2,scope=os.uname().nodename+' '+os.readlink('/proc/self/ns/mnt'))
    write(registry,json.dumps(dict(v=1,machines=[row])))
    write(home/'.config/squeal/pools.json',json.dumps({'repositories':{key:{'provider':'command','providerConfig':{'acquire':['false'],'release':['touch',str(release)]},'keepHours':1}}}))
   if mode in ('alert','marker','late','cancel'):
    (root/'node_modules').symlink_to(Path('stable/node_modules').resolve())
    write('package.json',json.dumps({'name':'probe','private':True,'devDependencies':{'vitest':json.loads(Path('stable/node_modules/vitest/package.json').read_text())['version']}}))
    write('a.test.mjs',"import {it} from 'vitest';it('one',()=>{})")
   if mode=='marker':
    cfg['nodeTest']=[{'name':'unit','include':['*.spec.cjs']}];write('a.spec.cjs',"require('node:test')('one',()=>{});")
    write('vitest.config.mjs',"export default {test:{include:['a.test.mjs']}}")
   if mode=='late':
    cfg.pop('coverage');cfg.pop('complexity');write('src/code.mjs','export const one = (n)=>n;\n')
    write('vitest.config.mjs',"export default {test:{pool:'forks',maxWorkers:1,teardownTimeout:2000}}")
    write('a.test.mjs',"import {it,expect} from 'vitest'; import {one} from './src/code.mjs'; process.on('message',m=>{if(m?.type==='stop') Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,4000)});it('one',()=>expect(one(1)).toBe(1))")
   if mode=='cancel':
    cfg['runner']={'timeoutMs':3000};cfg['observe']={'runtimeInputs':False}
    write('a.test.mjs',"""import {it} from 'vitest'; import {spawn} from 'node:child_process'; import {writeFileSync} from 'node:fs';it('cut',()=>{let ch=spawn(process.execPath,['-e','setTimeout(()=>{},10000)'],{stdio:'ignore',detached:true,env:{PATH:process.env.PATH}});writeFileSync(%s,String(ch.pid));ch.unref();Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,12000)},20000)"""%json.dumps(str(base/'child.pid')))
   if mode=='alert':
    write('vitest.config.mjs',"export default {test:{globalSetup:['./setup.mjs']}}")
    write('setup.mjs',"import {appendFileSync,existsSync} from 'node:fs';export default function(){const path=%s;const seen=existsSync(path); appendFileSync(path,'1');if(!seen)throw new Error('setup-A-failed')}"%json.dumps(str(base/'count')))
   config();run('git','add','.');run('git','-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','fixture')
   def stores():
    p=run('python3','-c',"import sqlite3; c=sqlite3.connect('file:.git/squeal/store.sqlite?mode=ro',uri=True); print(c.execute('select test_path,kind,full_name,outcome from results join checks on check_id=id').fetchall());print(c.execute('select test_path,c.kind,t.from_outcome,t.to_outcome from transitions t join checks c on check_id=c.id').fetchall())",check=False)
    print(mode,side,'RESULTS',p.stdout,p.stderr)
   def hook(event,bundle):
    data={'session_id':'s5-probe','source':'startup','hook_event_name':event,'tool_calls':[{'tool_name':'Edit'}]}
    data['cwd']=str(root)
    args=['node',str(Path(entry).parent.parent/(bundle+'.mjs'))] if side=='stable' else cmd+['hook','claude-code',bundle]
    p=sp.run(args,cwd=root,env=env,input=json.dumps(data),text=True,capture_output=True,timeout=12)
    print(side,event,p.returncode,p.stdout,p.stderr)
   try:
    if mode=='late':
     write('src/code.mjs','export const one = (n)=>n>0?n:0;\n');call('code','--base','HEAD','--test','a.test.mjs','--timeout','30');continue
    start=call('start')
    if mode=='alert':
     hook('SessionStart','session-start');hook('UserPromptSubmit','user-prompt-submit');hook('PostToolBatch','post-tool-batch')
    result=call('run','--all','--wait','12000')
    if mode=='smoke':
     snap=json.loads(call('status','--full','--json').stdout)
     assert start.returncode==0 and result.returncode==1 and snap['available'] and len(snap['knownFailures'])==1
     print('SMOKE_EXECUTED',side)
    else:
     call('status','--notes');stores()
     if mode in ('batch','cancel'):
      for f in base.glob('*.pid'): print(side,f.name,f.read_text(),Path('/proc',f.read_text()).exists())
      if mode=='cancel': time.sleep(11)
     if mode=='prune':
      time.sleep(2);print(side,'AUTO_RELEASE',release.exists(),len(json.loads(registry.read_text())['machines']));call('remote','prune');print(side,'MANUAL_RELEASE',release.exists(),len(json.loads(registry.read_text())['machines']))
     if mode in ('marker','fixture'):
      if mode=='marker': cfg.pop('coverage');config()
      else: write('app.py','n=1\n')
      time.sleep(2);call('run','--all','--wait','12000');stores()
      if mode=='fixture':
       write('src/app/version.py','n=2\n');time.sleep(2);call('run','--all','--wait','12000');stores()
     if mode=='alert':
      time.sleep(1);hook('PostToolBatch','post-tool-batch');print(side,'attempts',(base/'count').read_text());call('run','--all','--wait','12000');call('status','--notes');stores();time.sleep(1);hook('PostToolBatch','post-tool-batch');print(side,'attempts',(base/'count').read_text());hook('SessionEnd','session-end')
   finally: call('stop')

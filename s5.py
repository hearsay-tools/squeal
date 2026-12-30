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
   if mode=='notes':
    cfg['requires']={'commands':{'*':['git','s5-no-tool']}}
    write('node_modules/.package-lock.json','{"lockfileVersion":3,"packages":{"":{"name":"probe"}}}')
    write('node_modules/sideloaded/package.json','{"name":"sideloaded","version":"1.0.0"}')
    write('node_modules/sideloaded/index.js','exports.side=1;')
   if mode in ('priority','setup'):
    (root/'node_modules').symlink_to(Path('stable/node_modules').resolve())
    write('package.json',json.dumps({'name':'probe','private':True,'devDependencies':{'vitest':json.loads(Path('stable/node_modules/vitest/package.json').read_text())['version']}}))
   if mode=='setup':
    write('vitest.config.mjs',"export default {test:{globalSetup:['./setup.mjs']}}")
    write('setup.mjs',"export default function(){throw new Error('setup-A-failed')}")
    write('a.test.mjs',"import {it} from 'vitest';it('one',()=>{})")
   if mode=='priority':
    env['VITEST_MAX_WORKERS']='many'
    cfg['runner']={'nice':11};cfg['checks']=[{'name':'low-group','runner':'vitest','at':'edit','tests':['low.test.mjs'],'limits':{'priority':'low'}}]
    def record(name):
     write(name+'.test.mjs',"""import {it} from 'vitest'; import {writeFileSync} from 'node:fs'; import {execFileSync} from 'node:child_process'; import {getPriority} from 'node:os';
it('records',()=>writeFileSync(%s, JSON.stringify({ppid:process.ppid,io:execFileSync('ionice',['-p',String(process.pid)],{encoding:'utf8'}).trim(),nice:getPriority(),cap:process.env.SQUEAL_VITEST_MAX_WORKERS??null,user:process.env.VITEST_MAX_WORKERS??null})));""" % json.dumps(str(base/(name+'.json'))))
    for name in ['fast','low']: record(name)
   if mode=='python':
    cfg['pytest']=[{'name':'small','include':['test_*.py'],'python':'.venv'}]
    write('test_a.py','def test_one(): assert True\n')
   config();run('git','add','.');run('git','-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','fixture')
   for iteration in range(2 if mode in ['notes','python','priority'] else 1):
    if iteration and mode=='python':
     run('python3','-m','venv','.venv');run('.venv/bin/python','-m','pip','install','pytest==8.4.2')
    try:
     start=call('start'); result=call('run','--all','--wait','12000')
     if mode=='smoke':
      snap=json.loads(call('status','--full','--json').stdout)
      assert start.returncode==0 and result.returncode==1 and snap['available'] and len(snap['knownFailures'])==1
      print('SMOKE_EXECUTED',side)
     else: call('status','--notes')
     if mode=='priority' and not iteration:
      cfg['runner']['nice']=15;config();record('third');time.sleep(2);call('run','--all','--wait','12000')
     if mode=='priority':
      for f in base.glob('*.json'): print(side,iteration,f.name,f.read_text());f.unlink()
     if mode=='setup': call('status','--full','--json')
    finally: call('stop')

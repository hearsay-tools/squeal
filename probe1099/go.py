import os, sys, json, time, tempfile, subprocess as sp, shutil, sqlite3, random, traceback
from pathlib import Path

SIDE, CASE = sys.argv[1:]
BIN = str(Path('rust/target/debug/squeal').resolve())
RNG = random.Random(1099)
RECORDS=[]
def emit(**v):
 RECORDS.append(v);print(json.dumps(dict(side=SIDE,case=CASE,**v),sort_keys=True),flush=True)
def put(p,s): p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
def text(p): return p.read_text() if p.exists() else ''
def js(v): return json.dumps(v)

class Fixture:
 def __init__(self,n,v,forms,layout='normal',stable=False,held=False,tracked=False):
  self.n=n;self.v=v;self.forms=forms;self.h=Path(tempfile.mkdtemp(prefix='r1099-',dir='/tmp'));self.r=self.h/'repo';self.r.mkdir()
  self.mark=self.h/'seen';self.gate=self.h/'gate';self.stream=[]
  self.env=dict(HOME=str(self.h),PATH=str(self.h)+':'+os.environ['PATH'],TMPDIR=str(self.h),XDG_RUNTIME_DIR=str(self.h),GIT_NO_REPLACE_OBJECTS='1')
  self.cmd('git','init','-q')
  fixture=Path('/tmp/v'+v)
  shutil.copytree(fixture/'node_modules',self.r/'node_modules',symlinks=True)
  for f in ['package.json','pnpm-lock.yaml']:shutil.copy(fixture/f,self.r/f)
  put(self.r/'.gitignore','node_modules/\n')
  put(self.r/'squeal.config.json',js(dict(coverage=dict(enabled=False),baseline=dict(onStart='lookup-only'))))
  self.roots=['packages/app','packages/other'] if layout=='normal' else ['packages/app','packages/app/sub']
  if layout=='special':self.roots=['packages/app space','packages/other']
  if layout=='root':self.roots=['.']
  if layout=='link':
   self.roots=['linked'];(self.r/'packages/app').mkdir(parents=True);(self.r/'linked').symlink_to('packages/app')
  if layout=='parent':self.roots=['packages/app']
  if layout=='outside':self.roots=['packages/app']
  if layout in ['literal-root','external-root']:self.roots=['packages/app']
  self.paths=[];configs=[]
  self.d=Path(tempfile.mkdtemp(prefix='squeal1099-',dir='/tmp'))
  for i,form in enumerate(forms):
   root=self.roots[i%len(self.roots)];p=f'{root}/src/{form}.test.mjs'.removeprefix('./');self.paths.append(p)
   d=str(self.d) if stable else None
   body=self.body(form,d,held)
   put(self.r/p,body)
  for i,root in enumerate(self.roots):
   at=self.r/root
   cfg=at/'vitest.config.mjs';extra=''
   directory=''
   test_root=''
   if layout=='parent':
    cfg=at/'config/vitest.config.mjs';extra="root:'..',";directory="dir:new URL('../src',import.meta.url).pathname,"
   include="['src/*.test.mjs']"
   if layout=='parent':include="['*.test.mjs']"
   if layout=='outside':extra="root:new URL('../../../',import.meta.url).pathname,";directory="dir:new URL('./src',import.meta.url).pathname,";include="['*.test.mjs']"
   if layout=='literal-root':cfg=at/'config/vitest.config.mjs';test_root="root:'..',";directory="dir:new URL('../src',import.meta.url).pathname,";include="['*.test.mjs']"
   if layout=='external-root':test_root="root:new URL('../../../',import.meta.url).pathname,";directory="dir:new URL('./src',import.meta.url).pathname,";include="['*.test.mjs']"
   capture=''
   if layout in ['literal-root','external-root']:
    capture=f"plugins:[{{name:'record-root',configResolved(c){{fs.appendFileSync({js(str(self.h/'roots'))},JSON.stringify({{root:c.root,testRoot:c.test?.root,dir:c.test?.dir}})+'\\n')}}}}],"
   put(cfg,f"import fs from 'node:fs';export default {{{extra}{capture}test:{{{test_root}{directory}name:'p{i}',cache:false,include:{include},maxWorkers:1}}}}")
   configs.append(str(cfg.relative_to(self.r)))
  if layout!='root':put(self.r/'vitest.config.mjs',f'export default {{test:{{projects:{js(configs)}}}}}')
  if layout=='link':self.paths=[str((self.r/p).resolve().relative_to(self.r)) for p in self.paths]
  if tracked:
   put(self.r/self.roots[0]/(str(self.d).lstrip('/')+'.ts'),'export default 7;')
  self.cmd('git','add','.')
  self.cmd('git','-c','user.name=probe','-c','user.email=test@example.com','commit','-qm','seed')
  pool=dict(target='fake',maxLeases=1,runners=['vitest'],lanes='all',planning='remote',whenLost='not-run',diskCheck=dict(enabled=False))
  put(self.h/'.config/squeal/pools.json',js(dict(pools=dict(box=pool),repositories={str(self.r):dict(start='on-demand',whenFull='wait',stack=['box'])})))
  put(self.h/'ssh','''#!/bin/sh
set -eu
for cmd;do :;done
echo called >> "$HOME/ssh.log"
export HOME="$HOME/there"
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
''');(self.h/'ssh').chmod(0o700)
 def body(self,form,d,held):
  # Append through a child, so the observation file is not an input of the test.
  make=f'const d={js(d)};' if d else "const d=fs.mkdtempSync('/tmp/squeal1099-');"
  setup="fs.writeFileSync(d+'/index.mjs','export default 1');"
  imp="(await import(pathToFileURL(d+'/index.mjs').href)).default"
  if d:imp="(await import(d+'/index.mjs')).default"
  if form=='two':setup+="fs.writeFileSync(d+'/second.mjs','export default 1');";imp="((await import(pathToFileURL(d+'/index.mjs').href)).default+(await import(pathToFileURL(d+'/second.mjs').href)).default)/2"
  if form=='query':imp="(await import(pathToFileURL(d+'/index.mjs').href+'?x=1')).default"
  if form=='query' and d:imp="(await import(d+'/index.mjs?x=1')).default"
  if form=='nested':setup+="fs.writeFileSync(d+'/second.mjs','export default 1');fs.writeFileSync(d+'/index.mjs',\"export {default} from './second.mjs'\");"
  if form=='extension':imp="(await import(d+'/index')).default"
  if form=='folder':
   setup="fs.mkdirSync(d+'/pkg',{recursive:true});fs.writeFileSync(d+'/pkg/index.mjs','export default 1');";imp="(await import(d+'/pkg')).default"
  shell='printf \'%s\\n\' "$1" >> "$2"'
  note=f"execFileSync('/bin/sh',['-c',{js(shell)},'probe',JSON.stringify({{form:{js(form)},d,cwd:process.cwd(),value}}),{js(str(self.mark))}]);"
  wait=f"while(fs.existsSync({js(str(self.gate))}))await new Promise(r=>setTimeout(r,5));" if held else ''
  return f"import fs from 'node:fs';import {{execFileSync}} from 'node:child_process';import {{pathToFileURL}} from 'node:url';import {{it}} from 'vitest';it('loads',async()=>{{{make}{setup}const value={imp};{note}{wait}if(value!==1)throw Error('shadow '+value)}},20000);"
 def cmd(self,*args,limit=35):
  r=sp.run(args,cwd=self.r,env=self.env,text=True,capture_output=True,timeout=limit)
  if args[0]=='git' and r.returncode:raise RuntimeError(r.stderr)
  return r
 def cli(self,*args):
  r=self.cmd(BIN,*args);self.stream.append(r.stdout+r.stderr);return r
 def launch(self):
  r=self.cli('start')
  if r.returncode:raise RuntimeError(r.stdout+r.stderr)
 def status(self,wait=0):
  r=self.cli('status','--json',*([f'--wait={wait}'] if wait else []),*self.paths)
  if not r.stdout:raise RuntimeError(r.stderr)
  return json.loads(r.stdout)
 def result(self,s):
  return {f['path']:(f.get('verdict') if f['state']=='current' else f['state']) for f in s['selection']['testFiles']}
 def records(self):
  s=text(self.mark).replace('\\n','\n');return [json.loads(v) for v in s.splitlines() if v]
 def plain(self):
  p=self.h/'plain.json'
  r=self.cmd(str(self.r/'node_modules/.bin/vitest'),'run','--reporter=json','--outputFile='+str(p),limit=30)
  if not p.exists():return dict(error=(r.stdout+r.stderr)[-1000:])
  j=json.loads(p.read_text());return {str(Path(t['name']).relative_to(self.r)):('pass' if t['status']=='passed' else 'fail') for t in j['testResults']}
 def db(self):
  p=self.r/'.git/squeal/store.sqlite'
  if not p.exists():return {}
  with sqlite3.connect(f'file:{p}?mode=ro',uri=True) as db:
   return dict(runs=db.execute('select count(*) from runs').fetchone()[0],keys=db.execute('select project,path,key from test_file_keys order by project,path').fetchall(),runRows=db.execute('select id,revision,end_state from runs order by started_at,id').fetchall(),resultRows=db.execute('select run_id,outcome,key from results order by recorded_at,check_id').fetchall())
 def close(self):
  self.gate.unlink(missing_ok=True)
  try:self.cli('stop')
  except Exception as e:emit(stop=str(e))

def cold(n,pilot=False):
 v='4.1.10' if n>=8 else '5.0.3';layout=['normal','normal','normal','nested','nested','special','root','parent','normal','nested'][n]
 x=Fixture(n,v,['one','two','query','nested'],layout)
 try:
  x.launch();s=x.status(6500 if SIDE=='base' else 12000);before=x.db();records=x.records();oracle=x.plain()
  emit(round=n,version=v,layout=layout,result=x.result(s),plain=oracle,executions={f:sum(r['form']==f for r in records) for f in x.forms},away=all(r['cwd']!=str(x.r) for r in records),ssh=len(text(x.h/'ssh.log').splitlines()),db=before,reason=s['selection'].get('reason'))
  if pilot:emit(pilot=s,records=records,cli=x.stream[-1][-3000:])
  # Base/head reuse of an already accepted worktree is checked in a separate case.
  return bool(records)
 finally:x.close()

def wrong(n,project_only=False):
 version='4.1.10' if n>=36 else '5.0.3'
 if n>=60:version='5.0.3'
 form=['one','extension','folder','query'][n%4];during=n%2==1;placement='worktree' if n%8==0 else 'other' if n%8==1 else 'project'
 if project_only:placement='project'
 # Query at the project covers both exact-file and directory-end variants.
 x=Fixture(n,version,[form],stable=True,held=during,tracked=n%5==0)
 try:
  if during:put(x.gate,'held')
  x.launch()
  if during:
   # A path wait wakes remote planning, but returns before the held test completes.
   x.status(2000)
   if not text(x.mark):x.status(4000)
   by=time.monotonic()+12
   while not text(x.mark) and time.monotonic()<by:time.sleep(.01)
   if not text(x.mark):
    x.gate.unlink(missing_ok=True);emit(unfinished=n,why='remote test did not reach gate',status=x.status(),plain=x.plain(),info=x.cli('status').stdout);return False
   before=x.status()
  else:before=x.status(10000)
  delay=RNG.randrange(5,160);time.sleep(delay/1000)
  prefix={'project':x.roots[0],'worktree':'.','other':x.roots[1]}[placement]
  rel=str(x.d).lstrip('/')+('/pkg/index.js' if form=='folder' else '/index.ts' if form=='extension' else '/index.mjs')
  at=x.r/prefix/rel;put(at,'export default 2;')
  if during:x.gate.unlink()
  after=x.status(7000)
  # Settle watcher processing without using plain Vitest to stimulate Squeal.
  time.sleep(.25);final=x.status(1200);records=x.records();db=x.db();oracle=x.plain();observed=x.result(final)
  wrongpass=any(v=='pass' and oracle.get(p)=='fail' for p,v in observed.items())
  eligible=any(v=='fail' for v in oracle.values()) and (during or (bool(x.result(before)) and all(v=='pass' for v in x.result(before).values())))
  emit(round=n,version=version,form=form,during=during,placement=placement,trackedStem=n%5==0,delayMs=delay,before=x.result(before),after=x.result(after),final=observed,plain=oracle,wrongPass=wrongpass,eligible=eligible,db=db,executions=len(records),away=all(r['cwd']!=str(x.r) for r in records),input=str(at.relative_to(x.r)),reason=final['selection'].get('reason'))
  if wrongpass:emit(fault=dict(input=text(at),test=text(x.r/x.paths[0]),status=final));return False
  if not records or 'error' in oracle:emit(unfinished=n,why='no test executions or oracle failed');return False
  return True
 finally:x.close()

def run(n,fn,*a):
 try:
  if not fn(n,*a):emit(unfinished=n)
 except Exception as e:emit(unfinished=n,error=str(e));traceback.print_exc()

if CASE=='pilot':run(0,cold,True);run(1,wrong)
if CASE=='A':
 for n in range(10):run(n,cold)
if CASE=='B':
 for n in range(40):run(n,wrong)
 from collections import Counter
 rows=[r for r in RECORDS if r.get('eligible')]
 emit(summary=dict(eligible=len(rows),byPlacement=dict(Counter(r['placement'] for r in rows)),byForm=dict(Counter(r['form'] for r in rows)),byTime=dict(Counter('during' if r['during'] else 'rest' for r in rows)),unfinished=[r['unfinished'] for r in RECORDS if 'unfinished' in r]))
if CASE=='keys':
 import pickle
 saved=Path('/tmp/r1099-used-fixture')
 if SIDE=='base':
  x=Fixture(0,'5.0.3',['one'],stable=True)
 else:
  x=Fixture.__new__(Fixture);x.__dict__.update(pickle.loads(saved.read_bytes()))
 try:
  x.launch();s=x.status(12000);before=x.db();time.sleep(.4);after=x.db()
  emit(upgrade=x.result(s),db=before,after=after,executions=len(x.records()))
 finally:x.close()
 if SIDE=='base':saved.write_bytes(pickle.dumps(x.__dict__))

def edge(n,layout):
 x=Fixture(n,'5.0.3',['one'],layout)
 try:
  x.launch();s=x.status(7000);records=x.records();oracle=x.plain()
  emit(round=n,layout=layout,result=x.result(s),plain=oracle,records=records,db=x.db(),roots=text(x.h/'roots'),info=x.cli('status').stdout)
  return True
 finally:x.close()

def transient(n):
 x=Fixture(n,'5.0.3',['one'],stable=True,held=True)
 try:
  p=x.r/x.paths[0];body=p.read_text();body=body.replace('while(fs.existsSync(',f'if(process.cwd()!=={js(str(x.r))})while(fs.existsSync(');put(p,body)
  x.cmd('git','add','.');x.cmd('git','-c','user.name=probe','-c','user.email=test@example.com','commit','-qm','gate')
  put(x.gate,'held');x.launch();before=x.status(2000)
  if not text(x.mark):before=x.status(4000)
  by=time.monotonic()+10
  while not text(x.mark) and time.monotonic()<by:time.sleep(.01)
  if not text(x.mark):emit(unfinished=n,why='transient run did not enter');return False
  rel=str(x.d).lstrip('/')+'/index.mjs';shadow=x.r/x.roots[0]/rel
  put(shadow,'export default 2;');time.sleep(.08);during=x.plain()
  # Only remove the exact directory the probe made, never any standing parent.
  shutil.rmtree(shadow.parent)
  time.sleep(.08);x.gate.unlink();after=x.status(6000);records=x.records()
  emit(round=n,transient=True,before=x.result(before),duringPlain=during,after=x.result(after),finalPlain=x.plain(),executions=len(records),db=x.db(),input=str(shadow.relative_to(x.r)))
  return True
 finally:x.close()

if CASE=='E':
 for n,layout in enumerate(['link','outside']):run(n,edge,layout)
 for n in range(3):run(n,transient)
if CASE=='Aextra':
 for n in [5,7]:run(n,cold)
if CASE=='Bextra':
 for n in range(40,60):run(n,wrong,True)
if CASE=='F':
 for n,layout in enumerate(['literal-root','external-root']):run(n,edge,layout)
if CASE=='G':
 for n in range(60,80):run(n,wrong,True)
 for n in [80,81]:run(n,wrong)
 from collections import Counter
 rows=[r for r in RECORDS if r.get('eligible')]
 emit(summary=dict(eligible=len(rows),byPlacement=dict(Counter(r['placement'] for r in rows)),byForm=dict(Counter(r['form'] for r in rows)),byTime=dict(Counter('during' if r['during'] else 'rest' for r in rows)),unfinished=[r['unfinished'] for r in RECORDS if 'unfinished' in r]))
if CASE=='H':
 for n in range(3):run(n,transient)

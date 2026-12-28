import os,sys,json,time,tempfile,subprocess as sp,shutil,sqlite3,random,traceback
from pathlib import Path
SIDE,CASE=sys.argv[1:3]; BIN=os.environ.get('REVIEW_BIN',str(Path('rust/target/debug/squeal').resolve())); RNG=random.Random(1106)
def put(p,s):p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
def emit(**x):print(json.dumps(dict(side=SIDE,case=CASE,**x),sort_keys=True),flush=True)
class Fixture:
 def __init__(self,v,files):
  self.v=v;self.h=Path(tempfile.mkdtemp(prefix='rev1108-'));self.r=self.h/'repo';self.r.mkdir();self.mark=self.h/'seen';self.gate=self.h/'gate';self.paths=[]
  self.env=dict(HOME=str(self.h),PATH=str(self.h)+':'+os.environ['PATH'],TMPDIR=str(self.h),XDG_RUNTIME_DIR=str(self.h),GIT_NO_REPLACE_OBJECTS='1')
  self.cmd('git','init','-q');shutil.copytree(Path('/tmp/v'+v)/'node_modules',self.r/'node_modules',symlinks=True)
  for f in ['package.json','pnpm-lock.yaml']:shutil.copy(Path('/tmp/v'+v)/f,self.r/f)
  put(self.r/'.gitignore','node_modules/\n');put(self.r/'data/seed.mjs','good')
  put(self.r/'squeal.config.json',json.dumps(dict(runner=dict(tierSize=4,backlogTierSize=4),coverage=dict(enabled=False),baseline=dict(onStart='lookup-only'))))
  put(self.r/'vitest.config.mjs',"export default {test:{cache:false,include:['*.test.mjs'],setupFiles:['./setup.mjs'],maxWorkers:4}}")
  put(self.r/'setup.mjs',"import fs from 'node:fs';const names=fs.readdirSync('data');globalThis.bad=names.filter(n=>n.endsWith('.mjs')).some(n=>fs.readFileSync('data/'+n,'utf8').includes('bad'))||fs.existsSync('data/absent');")
  for n in files:self.add(n)
  self.commit('seed')
  pool=dict(target='fake',maxLeases=1,runners=['vitest'],lanes='all',planning='remote',whenLost='not-run',diskCheck=dict(enabled=False))
  put(self.h/'.config/squeal/pools.json',json.dumps(dict(pools=dict(box=pool),repositories={str(self.r):dict(start='on-demand',whenFull='wait',stack=['box'])})))
  put(self.h/'ssh','''#!/bin/sh
set -eu
for cmd;do :;done
printf '%s\n' "$cmd" >> "$HOME/ssh.log"
export HOME="$HOME/there"
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
''');(self.h/'ssh').chmod(0o700)
 def add(self,n,held=False):
  self.paths.append(n)
  shell='printf "%s\\n" "$1" >> "$2"; '+('while [ -f "$3" ]; do sleep 0.01; done' if held else ':')
  put(self.r/n,"import {it} from 'vitest';import {execFileSync} from 'node:child_process';it('names',()=>{execFileSync('/bin/sh',['-c',"+json.dumps(shell)+",'probe',"+json.dumps(n)+","+json.dumps(str(self.mark))+","+json.dumps(str(self.gate))+"]);if(globalThis.bad)throw Error('bad names')},20000)")
 def cmd(self,*a,limit=35):
  r=sp.run(a,cwd=self.r,env=self.env,text=True,capture_output=True,timeout=limit)
  if a[0]=='git' and r.returncode:raise RuntimeError(r.stderr)
  return r
 def commit(self,msg):
  self.cmd('git','add','.');self.cmd('git','-c','user.name=probe','-c','user.email=t@example.org','commit','--allow-empty','-qm',msg)
 def cli(self,*a):return self.cmd(BIN,*a)
 def start(self):
  r=self.cli('start');assert r.returncode==0,(r.stdout,r.stderr)
 def status(self,wait=0,paths=None):
  r=self.cli('status','--json',*(['--wait='+str(wait)] if wait else []),*(paths or self.paths))
  if not r.stdout:raise RuntimeError(r.stderr)
  return json.loads(r.stdout)
 def result(self,s):return {f['path']:(f.get('verdict') if f['state']=='current' else f['state']) for f in s['selection']['testFiles']}
 def records(self):return self.mark.read_text().splitlines() if self.mark.exists() else []
 def plain(self):
  p=self.h/'plain.json';r=self.cmd(str(self.r/'node_modules/.bin/vitest'),'run','--reporter=json','--outputFile='+str(p),limit=30)
  if not p.exists():return dict(error=(r.stdout+r.stderr)[-1500:])
  j=json.loads(p.read_text());return {str(Path(t['name']).relative_to(self.r)):('pass' if t['status']=='passed' else 'fail') for t in j['testResults']}
 def db(self):
  p=self.r/'.git/squeal/store.sqlite'
  if not p.exists():return {}
  with sqlite3.connect(f'file:{p}?mode=ro',uri=True) as db:return dict(keys=db.execute('select project,path,key from test_file_keys order by project,path').fetchall(),results=db.execute('select run_id,outcome,key from results order by recorded_at,check_id').fetchall())
 def close(self):
  self.gate.unlink(missing_ok=True)
  try:self.cli('stop')
  except Exception as e:emit(stopError=str(e))

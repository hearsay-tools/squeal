import os,sys,subprocess as sp, json, time, tempfile, select, sqlite3, collections
from pathlib import Path as P
T=P(os.environ['TMPDIR']); B=T/'bins'; SRC=P.cwd(); N={i:os.environ['N'+str(i)] for i in [22,26]}
V,J,U='v.spec.mjs','j.test.js','u.test.mjs'
ALL=[V,J,U]
def say(*a):print(*a,flush=True)
def short(o):return json.dumps(o,separators=(',',':'))
def write(p,s):p.write_text(s);return p
def exe(p,s):write(p,s).chmod(0o755)
def read(p):return p.read_text() if p.exists() else ''
class Fixture:
 def __init__(self,label,side,mode='shared',idle=0):
  self.h=h=P(tempfile.mkdtemp(dir=T,prefix='r'))
  self.r=r=h/'repo'; r.mkdir(); (h/'bin').mkdir(); (r/'node_modules').mkdir(); self.label=label+' '+side
  self.link=h/'bin/node'; self.point(26); self.side=side
  self.env=dict(HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),PATH=str(h/'bin')+':/usr/bin:/bin',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(SRC/'plugins/claude-code/dist/cli/squeal.mjs'))
  self.trace=h/'trace'; self.pipe=h/'tell'; os.mkfifo(self.pipe); self.fd=os.open(self.pipe,os.O_RDWR|os.O_NONBLOCK)
  self.conf={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'runner':{'hostIdleMinutes':idle},'stop':{'waitMs':0}}
  write(r/'.gitignore','node_modules/\n')
  if mode in ('shared','pin','node'):
   self.conf['nodeTest']=[{'name':'unit','node':N[26] if mode=='pin' else str(self.link),'include':['**/u*.test.mjs']}]
   write(r/U,"import test from 'node:test';import fs from 'node:fs';test('unit-version',()=>{"+self.runjs('unit')+'});')
  if mode in ('shared','pin','js'):
   (r/'node_modules/vitest').symlink_to(SRC/'node_modules/vitest');(r/'node_modules/jest').symlink_to(T/'kit/node_modules/jest')
   write(r/'package.json',short({'name':'test-bed','private':True,'devDependencies':{'vitest':'5.0.3','jest':'30.5.2'}}))
   self.conf['jest']=[{'name':'jestcase','config':'jest.config.js'}]
   write(r/'vitest.config.mjs',"import fs from 'node:fs';"+self.logjs('v-config')+"export default {test:{include:['v.spec.mjs']}};")
   write(r/'jest.config.js',"const fs=require('node:fs');"+self.logjs('j-config')+"module.exports={testEnvironment:'node',testMatch:['<rootDir>/j.test.js']};")
   write(r/V,"import {it} from 'vitest';import fs from 'node:fs';it('vitest-version',()=>{"+self.runjs('vitest')+'});')
   write(r/J,"const fs=require('node:fs');test('jest-version',()=>{"+self.runjs('jest')+'});')
  self.files=[name for name in ALL if (r/name).exists()]; self.commit(); self.offset=0
 def commit(self):
  write(self.r/'squeal.config.json',short(self.conf))
  for args in [['init','-q'],['add','.'],['-c','user.name=Reviewer','-c','user.email=r@example.org','commit','--allow-empty','-qm','seed']]:sp.run(['git',*args],cwd=self.r,env=self.env,check=True)
 def logjs(self,tag):
  return "fs.appendFileSync('"+str(self.trace)+"',`"+tag+" ${process.version} ${process.pid} ${Date.now()}\\n`);if(fs.existsSync('"+str(self.h/tag)+"')){fs.writeFileSync('"+str(self.pipe)+"','!');Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,1900);};"
 def runjs(self,tag):return self.logjs(tag)+"if(!process.version.startsWith('v26.'))throw Error('OBSERVED '+process.version);"
 def point(self,n):
  p=self.h/'bin/next';p.symlink_to(N[n]);p.replace(self.link);say(self.label,'link',n,time.time_ns()//1000000)
 def log(self):
  text=read(self.trace);say('observed',text[self.offset:].splitlines());self.offset=len(text)
 def ask(self,*args,body=''):
  t=time.monotonic(); p=sp.run([str(B/self.side),*args],cwd=self.r,env=self.env,input=body,text=True,capture_output=True,timeout=55)
  self.log();say(self.label,' '.join(args),body,'exit',p.returncode,'ms',round(1000*(time.monotonic()-t)))
  if '--json' in args and p.stdout.strip().startswith('{'):
   obj=json.loads(p.stdout); sel=obj.get('selection');say('JSON',short({k:v for k,v in obj.items() if k in ['revision','testFileCounts','testFilesByPhase','knownFailures','result','reason','remote','remoteState','configProblems','selection','outstanding','daemonNotes','testCounts','failures'] or k=='wait' and not sel}), 'alias',sel==obj.get('wait',obj.get('named')) if sel else '-')
  else:say(p.stdout.strip())
  if p.stderr:say('stderr',p.stderr.strip())
  return p
 def hook(self,start=False,id='s'):
  return self.ask('hook','codex','session-start' if start else 'post-tool-use',body=short(dict(cwd='.',session_id=id,source='startup',hook_event_name='SessionStart' if start else 'PostToolUse')))
 def named(self,ms='20000',files=None):return self.ask('status','--json',*(['--wait',ms] if ms else []),*(files or self.files))
 def begin(self):
  self.ask('start'); p=self.named();self.hook(True);self.ask('status');self.live();return p
 def live(self):
  procs=[]
  for p in P('/proc').glob('[0-9]*/cmdline'):
   try:
    a=p.read_bytes().replace(b'\0',b' ').decode(errors='replace')
    if str(self.r) in a and 'runner-host' in a: procs.append((p.parent.name,os.readlink(p.parent/'exe'),a.split('--runner')[-1]))
   except OSError:pass
  say(self.label,'hosts',procs)
 def edit(self,files):
  for f in files:
   with (self.r/f).open('a') as fd:fd.write('\n// '+str(time.time_ns())+'\n')
  say(self.label,'edit',files)
 def gate(self,tag):write(self.h/tag,'')
 def cross(self,tag):
  ok=bool(select.select([self.fd],[],[],12)[0]);say(self.label,'barrier',tag,ok);(self.h/tag).unlink()
  if ok:os.read(self.fd,20)
  self.point(22)
 def finish(self):self.ask('stop');os.close(self.fd)
 def inspect(self,reverse=False):
  self.ask('status');self.ask('status','--json');self.ask('why',V);self.hook();self.named(None,[V]);self.named(None,[J]);self.named(None,[U]);self.ask('status','--wait','4500');self.named();self.ask('run','--fast','--wait','15000');self.hook();self.ask('why',J);self.live()
  if reverse:
   self.point(26); self.named();self.hook();self.ask('status')
 def db(self):
  path=self.r/'.git/squeal/store.sqlite'
  if path.exists():
   with sqlite3.connect(f'file:{path}?mode=ro',uri=True) as db:say(self.label,'results',db.execute('select check_id,outcome,key,revision from results order by recorded_at').fetchall())
if sys.argv[1]=='1':
 rests=[]
 for side in ['base','head']:
  x=Fixture('rest',side,'pin',1);x.begin();rests.append((x,time.monotonic()+66))
 for case in ['open','shared','run','listing','bounce']:
  for side in ['base','head']:
   x=Fixture(case,side,'shared' if case=='shared' else 'pin')
   if case=='listing':
    x.gate('v-config');x.ask('start');x.cross('v-config');x.hook(True)
   else:
    x.begin()
    if case=='run':x.gate('vitest');x.edit([V]);x.cross('vitest')
    else:
     x.point(22)
     if case=='bounce':x.point(26)
     if case=='open':x.edit([V,J]);time.sleep(2.4)
   x.inspect(case in ['shared','open']);x.db();x.finish()
 for x,end in rests:
  time.sleep(max(0,end-time.monotonic()));x.live();x.point(22);x.inspect(True);x.db();x.finish()

import os,sys,json,subprocess,tempfile,time,random,signal,sqlite3,shutil
from pathlib import Path
ROOT=Path.cwd(); ENGINE=os.environ.get('ENGINE','head'); RUNNER=os.environ.get('RUNNER','node'); CASE=os.environ.get('CASE','random')
BIN=ROOT/'review-bin'/ENGINE; STABLE=ROOT/'stable/plugins/claude-code/dist/cli/squeal.mjs'
def row(**kw): print(json.dumps(dict(engine=ENGINE,runner=RUNNER,case=CASE,**kw)),flush=True)
def waitfor(fn,seconds=15):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  if fn():return True
  time.sleep(.025)
 return False
class Fixture:
 def __init__(self):
  self.tmp=tempfile.TemporaryDirectory(prefix='review1128-'); self.home=Path(self.tmp.name);self.root=self.home/'repo';self.root.mkdir();self.peer=self.home/'peer';self.daemon=None;self.logs=[]
  self.env={'PATH':os.environ['PATH'],'HOME':str(self.home),'TMPDIR':str(self.home),'XDG_RUNTIME_DIR':str(self.home),'XDG_CONFIG_HOME':str(self.home/'.config'),'GIT_NO_REPLACE_OBJECTS':'1','GIT_CONFIG_NOSYSTEM':'1'}
  self.prefix=[os.environ.get('SQUEAL_NODE','node'),str(STABLE)] if ENGINE=='stable' else [str(BIN)]
  self.test='test_probe.py' if RUNNER=='pytest' else ('x.test.cjs' if RUNNER=='jest' else 'x.test.mjs')
  self.cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'observe':{'runtimeInputs':False},'baseline':{'onStart':'lookup-only'},'slow':{'include':[self.test]},'inputs':['value.txt']}
  if RUNNER=='node':self.cfg['nodeTest']=[{'name':'app','include':['*.test.mjs']}]
  if RUNNER=='pytest':self.cfg['pytest']=[{'name':'app','include':['test_*.py'],'python':os.environ['REVIEW_PYTHON']}]
  if RUNNER=='jest':self.cfg['jest']=[{'name':'app','config':'jest.config.cjs'}];(self.root/'jest.config.cjs').write_text("module.exports={testMatch:['**/*.test.cjs']}")
  if RUNNER=='vitest':(self.root/'vitest.config.mjs').write_text("export default {test:{include:['*.test.mjs']}}")
  (self.root/'node_modules').symlink_to(ROOT/'node_modules',target_is_directory=True)
  (self.root/'package.json').write_text('{"type":"module"}')
  (self.root/'.gitignore').write_text('node_modules\nflag.dat\nother.dat\n.runs\n.gate\n__pycache__\n.pytest_cache\n')
  (self.root/'squeal.config.json').write_text(json.dumps(self.cfg))
  self.write(self.root,0,0)
  self.git(['init','-q']);self.git(['add','.']);self.git(['-c','user.name=Review','-c','user.email=review@example.invalid','commit','-qm','fixture'])
  self.git(['worktree','add','-q','--detach',str(self.peer)])
  (self.peer/'node_modules').symlink_to(ROOT/'node_modules',target_is_directory=True);(self.peer/'flag.dat').write_text('0');(self.peer/'other.dat').write_text('0')
 def git(self,args):return subprocess.run(['git',*args],cwd=self.root,env=self.env,check=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
 def write(self,w,value,nonce,delay=0):
  (w/'value.txt').write_text(str(value));(w/'flag.dat').write_text('0');(w/'other.dat').write_text('0')
  if RUNNER=='pytest':text=f"import pathlib,json,time\ndef test_probe():\n v=int(pathlib.Path('value.txt').read_text()); f=int(pathlib.Path('flag.dat').read_text()); p=pathlib.Path('.runs')\n with p.open('a') as out: out.write(json.dumps({{'v':v,'f':f,'nonce':{nonce}}})+'\\n')\n time.sleep({delay})\n assert v==f\n"
  else:
   imp="const {test}=require('@jest/globals'); const fs=require('node:fs');" if RUNNER=='jest' else f"import {{test}} from '{'vitest' if RUNNER=='vitest' else 'node:test'}';import fs from 'node:fs';"
   text=imp+f"test('probe',async()=>{{const v=Number(fs.readFileSync('value.txt','utf8')),f=Number(fs.readFileSync('flag.dat','utf8'));fs.appendFileSync('.runs',JSON.stringify({{v,f,nonce:{nonce}}})+'\\n');await new Promise(r=>setTimeout(r,{int(delay*1000)}));if(v!==f)throw Error('truth mismatch');}});"
  (w/self.test).write_text(text)
 def calls(self,args,w=None,timeout=35):
  t=time.monotonic()
  try:
   p=subprocess.run([*self.prefix,*args],cwd=w or self.root,env=self.env,capture_output=True,text=True,timeout=timeout)
   return {'code':p.returncode,'out':p.stdout,'err':p.stderr,'ms':round(1000*(time.monotonic()-t),2)}
  except subprocess.TimeoutExpired as e:return {'code':'timeout','out':(e.stdout or b'').decode() if isinstance(e.stdout,bytes) else (e.stdout or ''),'err':'probe timeout','ms':round(1000*(time.monotonic()-t),2)}
 def begin(self,args,w=None):return subprocess.Popen([*self.prefix,*args],cwd=w or self.root,env=self.env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 def finish(self,p,timeout=25):
  try:o,e=p.communicate(timeout=timeout);return {'code':p.returncode,'out':o,'err':e}
  except subprocess.TimeoutExpired:p.kill();o,e=p.communicate();return {'code':'timeout','out':o,'err':e}
 def start(self):
  log=open(self.home/f'daemon-{len(self.logs)}.log','w+');self.logs.append(log)
  self.daemon=subprocess.Popen([*self.prefix,'daemon','.'],cwd=self.root,env=self.env,stdout=log,stderr=log)
  row(phase='start',result=self.calls(['start']))
  row(phase='peer-start',result=self.calls(['start'],self.peer))
 def stop(self,kill=False):
  if kill and self.daemon and self.daemon.poll() is None:self.daemon.kill()
  else:self.calls(['stop'])
  if self.daemon:
   try:self.daemon.wait(timeout=10)
   except subprocess.TimeoutExpired:self.daemon.kill();self.daemon.wait()
  self.daemon=None
 def marks(self,w=None):
  try:return [json.loads(x) for x in ((w or self.root)/'.runs').read_text().splitlines()]
  except (FileNotFoundError,json.JSONDecodeError):return []
 def close(self):
  self.stop()
  for l in self.logs:
   l.flush();l.seek(0);row(phase='daemon-log',text=l.read()[-6000:]);l.close()
  self.tmp.cleanup()
def random_series(f):
 rng=random.Random(1128); stats={'series':0,'wrong':0,'missing_runs':0,'missing_ignored':0,'no_verdict':0,'peer_runs':0,'kills':0}
 # Admit both worktrees without a cache, then each series changes ignored and tracked content.
 for w in [f.root,f.peer]:row(phase='initial',worktree=w.name,result=f.calls(['warmup'],w))
 for i in range(75):
  w=rng.choice([f.root,f.peer]);value=rng.randrange(2);flag=rng.randrange(2);action=rng.choice(['warmup','warmup','force','edit','restart','kill'])
  # Most series preserve bytes to detect joining an old result. A third change tracked content.
  if i%3==0:f.write(w,value,i+1)
  else:value=int((w/'value.txt').read_text())
  (w/'flag.dat').write_text(str(flag));before=len(f.marks(w));other=f.peer if w==f.root else f.root;other_before=len(f.marks(other))
  if action in ['kill','restart']:
   f.stop(action=='kill');stats['kills']+=int(action=='kill');f.start()
  args=['run','--all','--force','--wait','20000'] if action=='force' else ['warmup']
  result=f.calls(args,w);marks=f.marks(w);new=marks[before:];expected=int(value!=flag)
  if result['code'] not in [0,1]:stats['no_verdict']+=1
  elif result['code']!=expected:stats['wrong']+=1
  stats['missing_runs']+=int(not new);stats['missing_ignored']+=int(args==['warmup'] and result['code'] in [0,1] and 'flag.dat' not in result['out']);stats['peer_runs']+=max(0,len(f.marks(other))-other_before);stats['series']+=1
  row(phase='series',i=i,action=action,worktree=w.name,expected=expected,new_runs=new,result=result)
 row(phase='summary',stats=stats)
def individual(f):
 row(phase='initial',result=f.calls(['warmup']))
 if CASE in ['twice','two-worktrees','force-overlap','run-overlap','edit-during','kill-during','stop-during','restart-during']:
  f.write(f.root,0,99,.8);f.calls(['status',f.test,'--wait','10000','--json'])
  before=len(f.marks());p=f.begin(['warmup']);seen=waitfor(lambda:len(f.marks())>before,8)
  row(phase='warmup-started',seen=seen)
  if CASE in ['twice','two-worktrees']:
   q=f.begin(['warmup'],f.peer if CASE=='two-worktrees' else f.root);row(phase='first',result=f.finish(p));row(phase='second',result=f.finish(q))
  elif CASE in ['run-overlap','force-overlap']:
   args=['run','--all','--wait','15000']+(['--force'] if CASE=='force-overlap' else []);q=f.begin(args);row(phase='warmup',result=f.finish(p));row(phase='run',result=f.finish(q))
  elif CASE=='edit-during':
   (f.root/'value.txt').write_text('1');row(phase='changed-warmup',result=f.finish(p));row(phase='settled',result=f.calls(['status',f.test,'--wait','15000','--json']))
  else:
   f.stop(CASE!='stop-during')
   if CASE=='restart-during':f.start()
   row(phase='interrupted-warmup',result=f.finish(p,8));f.start();row(phase='after-interruption',result=f.calls(['warmup']))
 elif CASE=='ignored-old':
  (f.root/'flag.dat').write_text('1');row(phase='second',result=f.calls(['warmup']));row(phase='peer',result=f.calls(['warmup'],f.peer));row(phase='third',result=f.calls(['warmup']))
 elif CASE=='manual':
  f.cfg.pop('slow',None);f.cfg['checks']=[{'name':'manual','runner':'nodeTest','project':'app','tests':[f.test],'at':'manual'}];(f.root/'squeal.config.json').write_text(json.dumps(f.cfg));row(phase='manual',result=f.calls(['warmup']),marks=f.marks())
 elif CASE=='paused':
  f.cfg.pop('slow',None);f.cfg['checks']=[{'name':'manual','runner':'nodeTest','project':'app','tests':[f.test],'at':'manual'}];(f.root/'squeal.config.json').write_text(json.dumps(f.cfg));row(phase='pause',result=f.calls(['pause','manual']));row(phase='paused',result=f.calls(['warmup']),marks=f.marks())
 elif CASE=='notes':
  tests=[('initial',['absent/**','!absent/drop/**','value.txt']),('match',['absent/**','!absent/drop/**','value.txt']),('removed',[]),('flood',[f'absent-{i:04}/**' for i in range(1000)])]
  for phase,inputs in tests:
   if phase=='match':(f.root/'absent/drop').mkdir(parents=True);(f.root/'absent/drop/a').write_text('')
   f.cfg['inputs']=inputs
   if phase=='flood':f.cfg['unknownReviewKey']=True
   (f.root/'squeal.config.json').write_text(json.dumps(f.cfg));row(phase=phase+'-warmup',result=f.calls(['warmup']))
   for n in range(3):row(phase=phase+'-notes',n=n,result=f.calls(['status','--notes','--json']))
 elif CASE=='remote-asleep':
  row(phase='not-tested',reason='No real remote machine is configured in the review fixture.')
 row(phase='marks',root=f.marks(),peer=f.marks(f.peer))
if __name__=='__main__':
 f=Fixture()
 try:
  f.start()
  if CASE=='random':random_series(f)
  else:individual(f)
 except Exception as e:row(phase='probe-error',error=repr(e));raise
 finally:f.close()

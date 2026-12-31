import os,time,tempfile,shutil,json,sqlite3,subprocess as sp,collections,traceback,threading,concurrent.futures as cf
from pathlib import Path as P
T=P(os.environ['TMPDIR']); side=os.environ['SIDE']; cli=T/'bins'/side; src=P.cwd(); N={k:P(os.environ['N'+str(k)]).resolve() for k in (22,26)}
clock=time.monotonic
out=(T/'observations.jsonl').open('w',buffering=1); lock=threading.Lock()
def raw(x):
 with lock:out.write(json.dumps(x)+'\n')
def ms():return time.time_ns()//1000000
def until(t):time.sleep(max(0,t-clock()))
class Trial:
 def __init__(self,mode,runner,slow=False):
  self.tag=mode+'-'+runner;self.mode=mode;self.runner=runner;self.slow=slow;self.t0=clock()
  self.d=d=P(tempfile.mkdtemp(dir=T,prefix='nr'));self.r=r=d/'repo';r.mkdir();b=d/'bin';b.mkdir();self.node=b/'node';self.trace=d/'trace';self.hold=d/'hold';self.regular=mode in ['file','sameinode','touch'];self.place(26)
  for name in ['git','sh','env','uname','which','cat','sed','grep','dirname','readlink','realpath','sleep']:
   if shutil.which(name):(b/name).symlink_to(shutil.which(name))
  pre=d/'pre.cjs'
  pre.write_text(r'''const fs=require('node:fs');
if(process.argv.includes('runner-host') || process.argv.includes('--runner')){
 const runner=process.argv[process.argv.indexOf('--runner')+1];
 const say=s=>fs.appendFileSync('TRACE',`${Date.now()} ${process.pid} ${process.version} ${runner} ${s}\n`);
 say('start'); const arr=new Int32Array(new SharedArrayBuffer(4));let end=Date.now()+18000;
 while(process.version.startsWith('v22.')&&fs.existsSync('HOLD')&&Date.now()<end)Atomics.wait(arr,0,0,20);
 say('ready');const emit=process.stdin.emit;let carry='';process.stdin.emit=function(ev,...a){if(ev==='data'){
 let lines=(carry+a[0]).split('\n');carry=lines.pop();for(const line of lines){const m=line.match(/"m":"([^"]+)"/);if(m)say('wire:'+m[1]);}}
 return emit.call(this,ev,...a)};
}'''.replace('TRACE',str(self.trace)).replace('HOLD',str(self.hold)))
  self.env=dict(HOME=str(d),TMPDIR=str(d),XDG_RUNTIME_DIR=str(d),PATH=str(b),GIT_NO_REPLACE_OBJECTS='1',NODE_OPTIONS='--require='+str(pre),SQUEAL_RUNNER_HOST=str(src/'plugins/claude-code/dist/cli/squeal.mjs'),NO_COLOR='1')
  cfg={'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'},'runner':{'hostIdleMinutes':1 if slow else 0},'stop':{'waitMs':0}}
  (r/'package.json').write_text('{"name":"fixture","private":true}');(r/'.gitignore').write_text('node_modules/\n');self.files=[]
  for adapter in (['vitest','node'] if runner=='both' else [runner]):
   if adapter=='node':
    cfg['nodeTest']=[{'name':'unit','include':['**/u.test.mjs'],'node':str(self.node)}];file='u.test.mjs';imp="import test from 'node:test';"
   else:
    (r/'node_modules').mkdir();(r/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve());(r/'vitest.config.mjs').write_text("export default {test:{include:['v.spec.mjs']}};");file='v.spec.mjs';imp="import {test} from 'vitest';"
   self.files.append(file)
   condition="!process.version.startsWith('v26.')" if slow else ("process.version.startsWith('v26.')" if mode=='fail' and adapter=='vitest' else 'true' if mode=='fail' else 'false')
   (r/file).write_text(imp+"import fs from 'node:fs';test('check',()=>{fs.appendFileSync('"+str(self.trace)+"',`${Date.now()} ${process.pid} ${process.version} "+adapter+" test\\n`);if("+condition+")throw Error('"+('SAME-FAILURE' if mode=='fail' else 'WRONG-NODE '+"'+process.version+'")+"')});\n")
  (r/'squeal.config.json').write_text(json.dumps(cfg))
  for a in [['init','-q'],['add','.'],['-c','user.name=Review','-c','user.email=r@example.org','commit','-qm','seed']]:sp.run(['git',*a],cwd=r,env=self.env,check=True)
 def place(self,k):
  p=self.node.with_name('next')
  if self.regular:shutil.copy2(N[k],p)
  else:p.symlink_to(N[k])
  p.replace(self.node)
 def ask(self,*args,body='',sample=None):
  start=clock();p=sp.run([cli,*args],input=body,text=True,cwd=self.r,env=self.env,capture_output=True,timeout=35);end=clock()
  data=dict(case=self.tag,side=side,start=round(start-self.t0,4),end=round(end-self.t0,4),cmd=' '.join(args),i=sample,rc=p.returncode,text=p.stdout,err=p.stderr);raw(data)
  if sample is None:
   text=p.stdout.strip()
   if '--json' in args and text.startswith('{'):
    a=json.loads(text);text=json.dumps([a.get('revision'),a.get('testFileCounts'),a.get('knownFailures'),a.get('selection'),a.get('outstanding')])
   print('CMD',self.tag,*args,'rc',p.returncode,text[:950],p.stderr[:250])
  return p
 def hook(self,start=False):
  self.ask('hook','codex','session-start' if start else 'post-tool-use',body=json.dumps(dict(cwd='.',session_id='trial',source='startup',hook_event_name='SessionStart' if start else 'PostToolUse')))
 def counts(self,label):
  rows=self.trace.read_text().splitlines() if self.trace.exists() else []
  print('TRACE',self.tag,label,ms(),rows)
  print('COUNT',self.tag,label,dict(collections.Counter(' '.join(t.split()[2:]) for t in rows if t.split()[-1] in ['start','wire:testFiles','wire:run','test'])))
  path=self.r/'.git/squeal/store.sqlite'
  if path.exists():
   with sqlite3.connect(path.as_uri()+'?mode=ro',uri=True) as db:
    print('DB',self.tag,label,list(db.execute("SELECT c.test_path,s.validity,s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id WHERE kind='file'")),list(db.execute("SELECT c.test_path,r.run_id,r.outcome FROM results r JOIN checks c ON c.id=r.check_id WHERE kind='file'")))
 def begin(self):
  self.ask('start');p=self.ask('status','--json','--wait','18000',*self.files);self.hook(True);time.sleep(1.3);self.hook();self.hook();self.ask('status');self.ask('why',self.files[0]+' > check');self.counts('start');self.ready=clock()
  if p.returncode!=(1 if self.mode=='fail' else 0):raise RuntimeError('baseline')
 def slowchange(self):
  until(self.ready+66);live=[]
  for q in P('/proc').glob('[0-9]*/cmdline'):
   try:
    line=q.read_bytes();
    if str(self.r).encode() in line and b'runner-host' in line:live.append(q.parent.name)
   except OSError:pass
  print('REST',self.tag,'seconds',round(clock()-self.ready,2),'hosts',live);self.hold.touch();before=self.node.lstat();start=ms()
  if self.mode=='sameinode':shutil.copyfile(N[22],self.node)
  else:self.place(22)
  self.t0=clock();after=self.node.lstat();print('SWITCH',self.tag,start,ms(),before.st_ino,after.st_ino,before.st_size,after.st_size)
  # No CLI traffic until after 1.5 s. Open DB read-only and finish each read before sleeping.
  path=self.r/'.git/squeal/store.sqlite'
  with sqlite3.connect(path.as_uri()+'?mode=ro',uri=True) as db:
   for i in range(31):
    until(self.t0+i*.05)
    rows=list(db.execute("SELECT c.kind,s.validity,s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id ORDER BY 1"))
    print('PASSIVE',self.tag,round(clock()-self.t0,4),ms(),rows)
  self.ask('why',('[unit] ' if self.runner=='node' else '')+self.files[0]);self.ask('why',self.files[0]+' > check');self.ask('status','--json');self.ask('status');self.ask('status','--wait','120')
  print('RELEASE',self.tag,ms());self.hold.unlink()
  self.ask('status','--wait','16000','--json',*self.files);time.sleep(.8);self.ask('status');self.ask('why',self.files[0]+' > check');self.counts('end');self.hook();self.hook()
 def other(self):
  if self.mode=='touch':os.utime(self.node,None)
  elif self.mode=='missing':self.node.unlink()
  else:
   if self.mode=='bounce':self.hold.touch()
   self.place(22)
  self.t0=clock();print('SWITCH',self.tag,ms())
  if self.mode=='missing':
   time.sleep(2);self.ask('status','--json');self.ask('why',self.files[0]);time.sleep(1.1);self.place(26);print('BACK',self.tag,ms())
  if self.mode in ['quick','bounce']:
   time.sleep(.25 if self.mode=='quick' else 1.65);self.place(26);print('BACK',self.tag,ms());self.hold.unlink(missing_ok=True)
  if self.mode=='fail':
   time.sleep(1.2);self.ask('status','--json');self.hook()
  time.sleep(4);self.ask('status');self.counts('settled');self.ask('status','--json','--wait','13000',*self.files);self.hook();self.hook();time.sleep(3);self.ask('status');self.counts('end');self.hook()
 def finish(self):self.ask('stop')
print('TEST',side,cli,N)
rest=[]
for mode in ['link','file']:
 for runner in ['vitest','node']:
  x=Trial(mode,runner,True)
  try:x.begin();rest.append(x)
  except Exception:traceback.print_exc();x.finish()
for x in rest:
 try:x.slowchange()
 except Exception:traceback.print_exc()
 finally:x.finish()

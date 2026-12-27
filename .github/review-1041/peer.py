import os,sys,json,time,sqlite3,subprocess as sp,shutil,signal,traceback
from pathlib import Path
R=Path(os.environ['GITHUB_WORKSPACE']);OUT=R/'evidence';OUT.mkdir(exist_ok=True);BINS=R/'binaries';NODE=shutil.which('node');PY=str(R/'tools/venv/bin/python')
os.environ.update(GIT_AUTHOR_NAME='Independent reviewer',GIT_AUTHOR_EMAIL='review@example.test',GIT_COMMITTER_NAME='Independent reviewer',GIT_COMMITTER_EMAIL='review@example.test',GIT_NO_REPLACE_OBJECTS='1',PYTHONDONTWRITEBYTECODE='1')
RUNNER=sys.argv[1];VERSION=sys.argv[2];MODE=sys.argv[3]
def put(p,s):p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
def lines(p):
 try:return [json.loads(x) for x in p.read_text().splitlines() if x]
 except (OSError,ValueError):return []
def command(args,cwd,env,timeout=90,input=None):
 t=time.monotonic();p=sp.run(list(map(str,args)),cwd=cwd,env=env,capture_output=True,text=True,timeout=timeout,input=input);return {'args':list(map(str,args)),'exit':p.returncode,'out':p.stdout,'err':p.stderr,'seconds':time.monotonic()-t}
class Project:
 def __init__(self,name):
  self.d=OUT/f'{RUNNER}-{VERSION}'/name;self.w=self.d/'w';self.w.mkdir(parents=True);self.control=self.d/'control';self.control.mkdir();self.scope='w';self.log=[];self.bin=BINS/VERSION/'squeal';self.env=os.environ.copy();self.env.update(SQUEAL_RUNNER_HOST=str(BINS/VERSION/'dist/cli/squeal.mjs'),PROBE_CONTROL=str(self.control),XDG_RUNTIME_DIR=str(self.d/'runtime'));(self.d/'runtime').mkdir(mode=0o700)
  self.write_fixture(self.w);self.names={'a':self.path('a'),'b':self.path('b')};self.db=self.w/'.git/squeal/store.sqlite'
  for a in [['git','init','-q'],['git','add','-A'],['git','commit','-qm','fixture']]:assert self.run(a)['exit']==0
 def path(self,letter):return f'test_{letter}.py' if RUNNER=='pytest' else f'{letter}.test.mjs'
 def write_fixture(self,w):
  put(w/'.gitignore','.venv/\nnode_modules/\n__pycache__/\n.pytest_cache/\n');put(w/'package.json','{"private":true,"type":"module"}');(w/'node_modules').mkdir();(w/'.venv').symlink_to(R/'tools/venv')
  cfg={'vitest':{'exclude':['**/*']},'runner':{'tierSize':2},'observe':{'runtimeInputs':False},'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'lint':{'enabled':False}}
  if RUNNER=='node':cfg['nodeTest']=[{'name':'app','node':NODE,'include':['*.test.mjs']}]
  else:cfg['pytest']=[{'name':'app','python':'.venv/bin/python','batchSize':1,'include':['test_*.py']}]
  put(w/'squeal.config.json',json.dumps(cfg));put(w/('value.py' if RUNNER=='pytest' else 'value.mjs'),'N=0\n' if RUNNER=='pytest' else 'export const N=0;\n')
  for l in ['a','b']:put(w/self.path(l),self.test(l))
 def test(self,l):
  if RUNNER=='pytest':
   src='from value import N\n' if l=='a' else 'N=1\n'
   return src+f'''import os,time,json
from pathlib import Path
def test_it():
    c=Path(os.environ['PROBE_CONTROL']);scope=Path.cwd().name;p=c/(scope+'-{l}.jsonl')
    seen=[json.loads(s) for s in p.read_text().splitlines()] if p.exists() else []
    n=1+sum(s['phase']=='start' for s in seen)
    def tell(phase):
        with p.open('a') as f:f.write(json.dumps(dict(file='{l}',phase=phase,n=n,value=N,pid=os.getpid(),at=time.time_ns()))+'\\n')
    tell('start')
    while (c/('hold-'+scope+'-{l}-'+str(n))).exists():time.sleep(.005)
    tell('end')
    assert N==1
'''
  src="import {N} from './value.mjs';" if l=='a' else 'const N=1;'
  return src+f'''import test from 'node:test';import fs from 'node:fs';import path from 'node:path';
test('it',async()=>{{const c=process.env.PROBE_CONTROL,scope=path.basename(process.cwd()),p=path.join(c,scope+'-{l}.jsonl');const seen=fs.existsSync(p)?fs.readFileSync(p,'utf8').trim().split('\\n').filter(Boolean).map(s=>JSON.parse(s)):[];const n=1+seen.filter(s=>s.phase==='start').length;const tell=phase=>fs.appendFileSync(p,JSON.stringify({{file:'{l}',phase,n,value:N,pid:process.pid,at:Date.now()*1e6}})+'\\n');tell('start');while(fs.existsSync(path.join(c,'hold-'+scope+'-{l}-'+n)))await new Promise(r=>setTimeout(r,5));tell('end');if(N!==1)throw Error('value '+N);}});
'''
 def run(self,args,timeout=90,input=None):
  x=command(args,self.w,self.env,timeout,input);self.log.append(x);return x
 def cli(self,*args,**kw):return self.run([self.bin,*args],**kw)
 def start(self):
  x=self.cli('start');assert x['exit']==0,x
 def stop(self):return self.cli('stop',timeout=40)
 def hold(self,l,n,scope=None):put(self.control/f'hold-{scope or self.scope}-{l}-{n}','hold')
 def release(self,l,n,scope=None):(self.control/f'hold-{scope or self.scope}-{l}-{n}').unlink(missing_ok=True)
 def release_all(self):
  for p in self.control.glob('hold-*'):p.unlink(missing_ok=True)
 def trace(self,l,scope=None):return lines(self.control/f'{scope or self.scope}-{l}.jsonl')
 def count(self,l,phase='start',scope=None):return sum(r['phase']==phase for r in self.trace(l,scope))
 def wait(self,predicate,label,timeout=45):
  end=time.monotonic()+timeout
  while time.monotonic()<end:
   if predicate():return
   time.sleep(.025)
  raise TimeoutError(label+' '+str(self.state()))
 def query(self,q,args=()):
  if not self.db.exists():return []
  with sqlite3.connect(f'file:{self.db}?mode=ro',uri=True,timeout=2) as c:
   try:return c.execute(q,args).fetchall()
   except sqlite3.Error:return []
 def wid(self):
  rows=self.query('select id from worktrees where root=?',(str(self.w),));return rows[0][0] if rows else None
 def state(self):
  wid=self.wid();marks=self.query('select path,key,pending,revision from test_file_keys where worktree_id=? order by path',(wid,));known=self.query("select c.test_path,k.outcome,k.validity,k.pending_phase from known_states k join checks c on c.id=k.check_id where k.worktree_id=? and c.kind='test' order by c.test_path",(wid,));runs=self.query('select id,revision,end_state,test_files from runs where worktree_id=?',(wid,));meta=self.query("select value from meta where key=?",('reruns:'+str(wid),));second=json.loads(meta[0][0]) if meta else []
  return {'wid':wid,'marks':marks,'known':known,'runs':runs,'open':sum(r[2] is None for r in runs),'second':second,'trace':{l:self.trace(l) for l in self.names}}
 def pending_second(self):return any(bool(r.get('pending')) for r in self.state()['second'])
 def key(self,l):return next((r[1] for r in self.state()['marks'] if r[0]==self.path(l)),None)
 def mark(self,l):return next((r[2] for r in self.state()['marks'] if r[0]==self.path(l)),None)
 def known(self,l):return [r for r in self.state()['known'] if r[0]==self.path(l)]
 def status(self,wait=1500):return self.cli('status','--wait',str(wait),'--json','--full')
 def plain(self):
  control=self.d/'plain-control';control.mkdir(exist_ok=True);env=self.env.copy();env['PROBE_CONTROL']=str(control)
  paths=sorted(self.w.glob('test_*.py' if RUNNER=='pytest' else '*.test.mjs'))
  args=[PY,'-m','pytest','-q',*paths] if RUNNER=='pytest' else [NODE,'--test',*paths]
  x=command(args,self.w,env,timeout=90);self.log.append(x);events=[]
  for p in control.glob('*.jsonl'):events.extend(lines(p))
  expected={self.path(r['file']):('pass' if r['value']==1 else 'fail') for r in events if r['phase']=='end'};assert len(expected)==len(paths),(expected,x)
  assert (x['exit']==0)==all(v=='pass' for v in expected.values()),x
  return {'command':x,'expected':expected}
 def compare(self,state,plain):
  actual={r[0]:r[1] for r in state['known'] if r[2]=='current'}
  return {p:{'stored':actual.get(p),'plain':v} for p,v in plain['expected'].items() if actual.get(p)!=v}
 def kill(self):
  git=str(self.w/'.git').encode();candidates=[]
  for p in Path('/proc').glob('[0-9]*'):
   try:
    args=(p/'cmdline').read_bytes().split(b'\0');exe=os.readlink(p/'exe')
    if exe==str(self.bin) and any(a.startswith(b'--serve-live') for a in args) and git in args:candidates.append(int(p.name))
   except OSError:pass
  assert len(candidates)==1,('own daemon PID',candidates);os.kill(candidates[0],signal.SIGKILL);time.sleep(.25);return candidates[0]
 def peer(self):
  w=self.d/'peer';x=self.run(['git','worktree','add','--detach',w,'HEAD']);assert x['exit']==0,x
  p=object.__new__(Project);p.__dict__={**self.__dict__,'w':w,'scope':'peer','log':[],'names':dict(self.names)};(w/'node_modules').mkdir(exist_ok=True);
  if not (w/'.venv').is_symlink():(w/'.venv').symlink_to(R/'tools/venv')
  return p
 def save(self,data):
  put(self.d/f'result-{self.scope}.json',json.dumps(data,indent=2));put(self.d/f'commands-{self.scope}.json',json.dumps(self.log,indent=2))
  if self.db.exists():
   with sqlite3.connect(self.db) as src,sqlite3.connect(self.d/f'store-{self.scope}.sqlite') as dst:src.backup(dst)
   for f in (self.db.parent).glob('*.log'):shutil.copy2(f,self.d/f.name)

def bed(name,hold_other=False):
 p=Project(name);p.hold('a',1);p.hold('b',1);p.start();p.wait(lambda:p.count('a')==1,'first a run');first=p.state();p.stop();stopped=p.state();assert p.mark('a')=='queued',stopped
 p.release('a',1);p.release('b',1);p.hold('a',3)
 if hold_other:p.hold('b',2)
 p.start();p.wait(lambda:p.count('a')>=3,'confirming run begins');assert p.pending_second(),p.state()
 return p,{'initial':first,'stopped':stopped,'confirming':p.state()}
def relist(p):
 p.names['c']=p.path('c');put(p.w/p.path('c'),p.test('c'));p.wait(lambda:any(r[0]==p.path('c') for r in p.state()['marks']),'publication during confirmation');return p.state()
def drain(p,minimum=3):
 p.release_all();p.wait(lambda:p.count('a','end')>=minimum-1 and not p.pending_second() and p.state()['open']==0 and all(p.known(l) for l in p.names),'runs and second looks finish',timeout=70);time.sleep(.4);return p.state()
def main_trial(i):
 p=None;result={'version':VERSION,'runner':RUNNER,'rep':i,'order':'forced' if i%2 else 'natural'}
 try:
  p,result0=bed(f'main-{i:02}');result.update(result0)
  result['during_publication']=relist(p)
  result['final']=drain(p);result['queued_idle']=[r[0] for r in result['final']['marks'] if r[2]=='queued'];result['status']=p.status()
  result['plain']=p.plain();result['differences']=p.compare(result['final'],result['plain'])
  if i%2:
   result['checkpoint']=p.cli('run','--all','--force','--wait','5000',timeout=30)
  else:result['checkpoint']=p.cli('run','--all','--wait','5000',timeout=30)
  result['after_checkpoint']=p.state();result['bad_wait']=result['status']['exit'] not in [0,1] or result['checkpoint']['exit'] not in [0,1]
 except Exception as e:result['error']=repr(e);result['traceback']=traceback.format_exc()
 finally:
  if p:
   p.release_all()
   try:p.stop()
   except Exception:pass
   p.save(result)
 print(json.dumps({k:v for k,v in result.items() if k in ['version','runner','rep','order','queued_idle','differences','error']}),flush=True);return result

def opposite(kind,rep):
 p=None;peer=None;result={'version':VERSION,'runner':RUNNER,'kind':kind,'rep':rep}
 try:
  p,s=bed(f'{kind}-{rep}',hold_other=kind=='two-owed');result.update(s);result['during_publication']=relist(p)
  before=p.count('a');oldkey=p.key('a')
  if kind=='stop':
   p.stop();result['cut']=p.state();p.release_all();p.start();p.wait(lambda:p.count('a')>before,'confirmation runs after stop')
  elif kind=='kill':
   result['killed_pid']=p.kill();result['cut']=p.state();p.release_all();p.start();p.wait(lambda:p.count('a')>before,'confirmation runs after kill')
  elif kind=='change':
   p.hold('a',before+1);put(p.w/('value.py' if RUNNER=='pytest' else 'value.mjs'),'N=1\n' if RUNNER=='pytest' else 'export const N=1;\n');p.wait(lambda:p.key('a') not in [None,oldkey],'new input key');result['changed']=p.state();result['changed_status']=p.status(100);result['old_failure_reported_current']=any(r[1]=='fail' and r[2]=='current' and r[3] is None for r in p.known('a'));assert not result['old_failure_reported_current'],result['changed'];p.release_all();p.wait(lambda:any(r['phase']=='end' and r['value']==1 for r in p.trace('a')),'new-key result')
  elif kind=='two-owed':
   p.release('a',3);p.wait(lambda:p.count('a','end')>=2,'a confirmation ends');result['other_still_owed']=p.state();assert p.mark('b') is not None or any(r['phase']=='end' for r in p.trace('b')),result['other_still_owed'];p.release_all();p.wait(lambda:p.count('b','end')>=1,'other owed file runs')
  elif kind=='peer':
   peer=p.peer();peer.hold('a',1);peer.start();peer.wait(lambda:peer.count('a')>=1,'peer confirms inherited failure');peer.wait(lambda:peer.key('a') is not None,'peer key');result['peer_same_key']=peer.key('a')==oldkey;assert result['peer_same_key'],(peer.key('a'),oldkey);result['peer_during']=peer.state();peer.release_all();peer.wait(lambda:peer.count('a','end')>=1 and not peer.pending_second() and peer.mark('a') is None and any(r[1]=='fail' and r[2]=='current' for r in peer.known('a')),'peer finishes');result['peer_final']=peer.state();result['peer_plain']=peer.plain();result['peer_differences']=peer.compare(result['peer_final'],result['peer_plain'])
  result['final']=drain(p,minimum=before);result['plain']=p.plain();result['differences']=p.compare(result['final'],result['plain']);result['queued_idle']=[r[0] for r in result['final']['marks'] if r[2]=='queued'];result['status']=p.status()
 except Exception as e:result['error']=repr(e);result['traceback']=traceback.format_exc()
 finally:
  if p:
   p.release_all()
   for q in [peer,p]:
    if q:
     try:q.stop()
     except Exception:pass
     q.save(result)
 print(json.dumps({k:v for k,v in result.items() if k in ['version','runner','kind','rep','queued_idle','differences','peer_differences','error']}),flush=True);return result

if __name__=='__main__':
 results=[]
 if MODE=='pilot':results=[main_trial(0)]
 elif MODE=='main':results=[main_trial(i) for i in range(6 if VERSION=='combined' else 20)]
 elif MODE=='peer':results=[opposite('peer',i) for i in range(2)]
 elif MODE=='opposite':results=[opposite(kind,i) for i in range(2) for kind in ['stop','kill','change','two-owed','peer']]
 put(OUT/'summary.json',json.dumps(results,indent=2))
 errors=[r for r in results if r.get('error')];bad=[r for r in results if VERSION!='base' and (r.get('differences') or r.get('peer_differences') or r.get('queued_idle') or r.get('bad_wait'))]
 print(json.dumps({'count':len(results),'errors':len(errors),'bad':len(bad)}),flush=True)
 sys.exit(bool(errors or bad))

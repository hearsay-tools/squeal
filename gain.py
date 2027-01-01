# gain.py name=binary ... : one edit that about 800 of 2400 tests load, asked for by the name of its own test.
import os,sys,json,time,tempfile,subprocess as sp,sqlite3,traceback
from pathlib import Path
base=Path(os.environ['GITHUB_WORKSPACE']);own='shared.test.mjs'
class Side:
 def __init__(s,name,binary):
  s.name=name;s.sq=['node',binary] if binary.endswith('.mjs') else [binary];s.h=Path(tempfile.mkdtemp(prefix='g'));s.r=s.h/'repo';s.r.mkdir()
  s.env=dict(PATH=os.environ['PATH'],HOME=str(s.h),TMPDIR=str(s.h),XDG_RUNTIME_DIR=str(s.h),SQUEAL_RUNNER_HOST=str(base/'plugins/claude-code/dist/cli/squeal.mjs'));_=s.env.pop('SQUEAL_RUNNER_HOST') if name=='stable' else 0;s.cg='/sys/fs/cgroup/gain_'+name
  sp.run(['sudo','mkdir',s.cg],check=True)
  put=lambda n,b:((s.r/n).parent.mkdir(exist_ok=True,parents=True),(s.r/n).write_text(b))
  put('.gitignore','node_modules/\n');put('package.json','{"type":"module"}');put('vitest.config.mjs',"export default {test:{include:['**/*.test.mjs']}};");put('squeal.config.json','{"coverage":{"enabled":false},"lint":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}')
  (s.r/'node_modules').mkdir()
  for n in ('vitest','@vitest'):(s.r/'node_modules'/n).symlink_to((base/'node_modules'/n).resolve())
  put('shared.mjs','export const n=0;')
  for j in range(400):put('lib/l%d.mjs'%j,("import {n} from '../shared.mjs';" if j<200 else 'const n=0;')+"export const v=()=>n+%d;"%j)
  for j in range(1600):put('t%d/u%d.test.mjs'%(j%40,j),"import {test} from 'vitest';import {v} from '../lib/l%d.mjs';test('u',()=>{v()});"%(j%400))
  put(own,"import {test} from 'vitest';import {n} from './shared.mjs';test('own',()=>{if(n<0)throw Error('negative')});")
  for a in (['init','-q'],['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','before']):sp.run(['git',*a],cwd=s.r,env=s.env,check=True)
  join=lambda:os.system('echo %d | sudo tee %s/cgroup.procs >/dev/null'%(os.getpid(),s.cg))
  t=time.monotonic();c=sp.run([*s.sq,'start'],cwd=s.r,env=s.env,preexec_fn=join,capture_output=True,text=True,timeout=120);assert c.returncode==0,c
  s.n=0;s.settle(300);print(name,'first whole pass s',round(time.monotonic()-t,1),flush=True)
 def q(s,*a,t=400):return sp.run([*s.sq,*a],cwd=s.r,env=s.env,capture_output=True,text=True,timeout=t)
 def cpu(s):return int(next(l.split()[1] for l in open(s.cg+'/cpu.stat') if l.startswith('usage_usec')))/1e6
 def db(s,sql):
  f=next(p for p in s.r.joinpath('.git').rglob('store.sqlite'));d=sqlite3.connect('file:%s?mode=ro'%f,uri=True);x=d.execute(sql).fetchall();d.close();return x
 def state(s):
  v=json.loads(s.q('status','--json').stdout);return v
 def settle(s,limit):
  """Until every file has a current result, and when the whole list stood first."""
  t=time.monotonic();listed=None
  while time.monotonic()-t<limit:
   v=s.state();c=v['testFileCounts'];x=v.get('refinedRevision')
   if listed is None and x is not None and x==v.get('revision') and not v.get('runnerPartPending') and v.get('revision',0)>=s.n:listed=time.time()
   if listed and c['current']>=1601 and not (c['stale'] or c['unknown'] or c.get('pending')):return listed,time.time()
   time.sleep(.5)
  raise Exception('not settled '+json.dumps(v)[:900])
 def edit(s,k,named):
  runs=s.db('select count(*) from runs')[0][0];c0=s.cpu();s.n=s.state()['revision']+1;t0=time.time();value=-k if k%2 else k;(s.r/'shared.mjs').write_text('export const n=%d;'%value)
  out={}
  if named:
   c=s.q('status','--wait=300000','--json',own);out=dict(answer=round(time.time()-t0,2),rc=c.returncode,right=c.returncode==(1 if value<0 else 0),part=json.loads(c.stdout)['selection'].get('othersListed')==False)
  listed,done=s.settle(600);time.sleep(2);return dict(out,listed=round(listed-t0,1),all_current=round(done-t0,1),runs=s.db('select count(*) from runs')[0][0]-runs,cpu=round(s.cpu()-c0,1))
sides=[]
try:
 for a in sys.argv[1:]:
  n,b=a.split('=');sides.append(Side(n,b))
 k=0
 for turn in range(4):
  for s in (sides if turn%2==0 else sides[::-1]):
   k_=turn+1;print('EDIT',turn,s.name,json.dumps(s.edit(k_,turn<3)),flush=True)
except Exception:print('ERROR',traceback.format_exc()[-2500:],flush=True)
finally:
 for s in sides:s.q('stop')

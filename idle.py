# idle.py name=binary ... : a second edit after an idle time; is it seen, and what does the named question say?
import os,sys,json,time,tempfile,subprocess as sp,concurrent.futures as cf,traceback
from pathlib import Path
base=Path(os.environ['GITHUB_WORKSPACE']);own='shared.test.mjs'
def one(job):
 name,binary,idle,ask=job;tag='%s idle %ds %s'%(name,idle,'asked' if ask else 'not asked');h=Path(tempfile.mkdtemp(prefix='i'));r=h/'repo';r.mkdir();sq=['node',binary] if binary.endswith('.mjs') else [binary]
 env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h))
 if name!='stable':env['SQUEAL_RUNNER_HOST']=str(base/'plugins/claude-code/dist/cli/squeal.mjs')
 def put(n,b):(r/n).parent.mkdir(exist_ok=True,parents=True);(r/n).write_text(b)
 def q(*a):return sp.run([*sq,*a],cwd=r,env=env,capture_output=True,text=True,timeout=200)
 def log(*a):print(tag,'|',*a,flush=True)
 def daemons():
  out=[]
  for p in Path('/proc').iterdir():
   if p.name.isdigit():
    try:
     if ('HOME='+str(h)).encode() in (p/'environ').read_bytes().split(b'\0'):out.append(p.name+':'+(p/'cmdline').read_bytes().replace(b'\0',b' ').decode()[:70].split('/')[-1])
    except OSError:pass
  return out
 def state():
  v=json.loads(q('status','--json').stdout);return dict(rev=v['revision'],counts=v['testFileCounts'],daemon=(v.get('daemon') or {}).get('state') if isinstance(v.get('daemon'),dict) else v.get('daemon'))
 try:
  put('.gitignore','node_modules/\n');put('package.json','{"type":"module"}');put('vitest.config.mjs',"export default {test:{include:['**/*.test.mjs']}};");put('squeal.config.json','{"coverage":{"enabled":false},"lint":{"enabled":false}}');(r/'node_modules').mkdir()
  for n in ('vitest','@vitest'):(r/'node_modules'/n).symlink_to((base/'node_modules'/n).resolve())
  put('shared.mjs','export const n=0;')
  for j in range(40):put('lib/l%d.mjs'%j,("import {n} from '../shared.mjs';" if j<4 else 'const n=0;')+"export const v=()=>n+%d;"%j)
  for j in range(400):put('t%d/u%d.test.mjs'%(j%10,j),"import {test} from 'vitest';import {v} from '../lib/l%d.mjs';test('u',()=>{v()});"%(j%40))
  put(own,"import {test} from 'vitest';import {n} from './shared.mjs';test('own',()=>{if(n<0)throw Error('negative')});")
  for a in (['init','-q'],['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','before']):sp.run(['git',*a],cwd=r,env=env,check=True)
  c=q('start');assert c.returncode==0,c
  put('shared.mjs','export const n=-1;');c=q('status','--wait=120000',own);log('first edit: exit',c.returncode,'(1 is right)')
  end=time.monotonic()+90
  while time.monotonic()<end and not (state()['counts']['current']>=41 and not state()['counts'].get('pending')):time.sleep(1)
  log('before the idle time',state(),daemons());time.sleep(idle);log('after the idle time, no call yet',daemons())
  if ask!='edit first':log('status before the edit',state())
  put('shared.mjs','export const n=2;');t=time.monotonic()
  if ask:
   c=q('status','--wait=60000','--json',own);v=json.loads(c.stdout);s=v['selection'];log('SECOND EDIT: exit',c.returncode,'(0 is right)','RIGHT' if c.returncode==0 else 'WRONG' if c.returncode==1 else 'NO ANSWER','after %.1f s'%(time.monotonic()-t),'revision',v['revision'],'early',s.get('othersListed')==False,s.get('outcome'),s.get('reason'),[(f.get('state'),f.get('verdict')) for f in s['testFiles']])
  for w in (3,12,45):
   time.sleep(max(0,w-(time.monotonic()-t)));log('%d s after the edit'%w,state(),daemons())
  c=q('status',own);log('last plain question: exit',c.returncode,'RIGHT' if c.returncode==0 else 'NOT RIGHT',c.stdout[:500].replace('\n',' / '))
 except Exception:log('ERROR',traceback.format_exc()[-900:])
 finally:q('stop')
jobs=[(n,b,i,a) for n,b in (x.split('=') for x in sys.argv[1:]) for i,a in ((20,True),(330,True),(700,True),(700,False),(700,'edit first'))]
with cf.ThreadPoolExecutor(len(jobs)) as pool:list(pool.map(one,jobs))

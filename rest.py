# rest.py <idle s> name=binary ... : one edit after an idle time. Nobody asks Squeal anything between; the store and /proc are read instead.
import os,sys,json,time,tempfile,sqlite3,subprocess as sp,concurrent.futures as cf,traceback
from pathlib import Path
base=Path(os.environ['GITHUB_WORKSPACE']);own='shared.test.mjs';idle=int(sys.argv[1])
def one(job):
 name,binary,how,wake=job;tag='%s idle %ds %s then %s'%(name,idle,how,wake);h=Path(tempfile.mkdtemp(prefix='r'));r=h/'repo';r.mkdir()
 env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),SQUEAL_RUNNER_HOST=str(base/'plugins/claude-code/dist/cli/squeal.mjs'));t0=time.monotonic();lines=[]
 def log(*a):print(tag,'| %.1f'%(time.monotonic()-t0),*a,flush=True)
 def put(n,b):(r/n).parent.mkdir(exist_ok=True,parents=True);(r/n).write_text(b)
 def q(*a,**k):return sp.run([binary,*a],cwd=r,env=env,capture_output=True,text=True,timeout=200,**k)
 def edit(n):
  b='export const n=%d;'%n
  if how=='rename':(r/'.new').write_text(b);os.replace(r/'.new',r/'shared.mjs')
  else:put('shared.mjs',b)
 def store(sql='select count(*) from runs'):
  f=next(r.joinpath('.git').rglob('store.sqlite'));d=sqlite3.connect('file:%s?mode=ro'%f,uri=True,timeout=5)
  try:return d.execute(sql).fetchall()
  finally:d.close()
 def procs():
  out=[]
  for p in Path('/proc').iterdir():
   if p.name.isdigit():
    try:
     if ('HOME='+str(h)).encode() not in (p/'environ').read_bytes().split(b'\0'):continue
     cmd=(p/'cmdline').read_bytes().replace(b'\0',b' ').decode()[:90];st=(p/'stat').read_text().rsplit(')',1)[1].split();w=0
     for f in (p/'fdinfo').iterdir():
      w+=f.read_text().count('inotify wd')
     out.append(dict(pid=p.name,cmd=cmd.split('/')[-1],state=st[0],cpu=int(st[11])+int(st[12]),watches=w))
    except OSError:pass
  return out
 def logs():
  n=sum((f.read_text(errors='replace').splitlines() for f in r.joinpath('.git').rglob('logs/*.log')),[]);new=n[len(lines):];lines[:]=n;return new[-12:]
 def snap(what):log(what,'runs',store()[0][0],'procs',procs(),'NEW LOG',logs())
 def ask(what,*a):
  t=time.monotonic();c=q(*a);log(what,'exit',c.returncode,'%.2f s'%(time.monotonic()-t))
  try:v=json.loads(c.stdout);log(what,'revision',v.get('revision'),v.get('testFileCounts'),'daemon',json.dumps(v.get('daemon'))[:400],(v.get('selection') or {}).get('testFiles'))
  except ValueError:log(what,(c.stdout+c.stderr)[:400].replace('\n',' / '))
  return c
 try:
  put('.gitignore','node_modules/\n.new\n');put('package.json','{"type":"module"}');put('vitest.config.mjs',"export default {test:{include:['**/*.test.mjs']}};");put('squeal.config.json','{"coverage":{"enabled":false},"lint":{"enabled":false}}');(r/'node_modules').mkdir()
  for n in ('vitest','@vitest'):(r/'node_modules'/n).symlink_to((base/'node_modules'/n).resolve())
  edit(0)
  for j in range(40):put('lib/l%d.mjs'%j,("import {n} from '../shared.mjs';" if j<4 else 'const n=0;')+"export const v=()=>n+%d;"%j)
  for j in range(200):put('t%d/u%d.test.mjs'%(j%10,j),"import {test} from 'vitest';import {v} from '../lib/l%d.mjs';test('u',()=>{v()});"%(j%40))
  put(own,"import {test} from 'vitest';import {n} from './shared.mjs';test('own',()=>{if(n<0)throw Error('negative')});")
  for a in (['init','-q'],['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','before']):sp.run(['git',*a],cwd=r,env=env,check=True)
  c=q('start');assert c.returncode==0,c
  edit(-1);c=q('status','--wait=120000',own);log('first edit: exit',c.returncode,'(1 is right)')
  n=-1
  for _ in range(60):
   time.sleep(3);m=store()[0][0]
   if m==n:break
   n=m
  snap('idle begins');time.sleep(idle);snap('idle ends, nobody asked')
  before=store()[0][0];edit(2);seen=None;t=time.monotonic()
  while time.monotonic()-t<60:
   if store()[0][0]>before:seen=round(time.monotonic()-t,1);break
   time.sleep(.5)
  log('EDIT','SEEN by itself after %s s'%seen if seen is not None else 'NOT SEEN in 60 s, nobody asked');snap('after the edit')
  if wake=='plain question':ask('WAKE plain question','status','--json')
  elif wake=='named question':ask('WAKE named question','status','--wait=60000','--json',own)
  elif wake=='hook':
   for e,sub in (('UserPromptSubmit','user-prompt-submit'),('PostToolBatch','post-tool-batch')):
    c=q('hook','claude-code',sub,input=json.dumps(dict(session_id='s1',cwd=str(r),hook_event_name=e,prompt='x',tool_name='Edit',tool_input=dict(file_path=str(r/'shared.mjs')))));log('WAKE hook',e,'exit',c.returncode,(c.stdout+c.stderr)[:300].replace('\n',' / '))
  elif wake=='second edit':edit(3);log('WAKE second edit')
  for w in (3,20):time.sleep(w);log('after the wake, runs went from',before,'to',store()[0][0])
  snap('end');c=q('status',own);log('LAST exit',c.returncode,'RIGHT' if c.returncode==0 else 'NOT RIGHT',c.stdout[:300].replace('\n',' / '))
 except Exception:log('ERROR',traceback.format_exc()[-900:])
 finally:q('stop')
jobs=[(n,b,how,w) for n,b in (x.split('=') for x in sys.argv[2:]) for how,w in (('write','plain question'),('write','named question'),('write','hook'),('write','second edit'),('rename','plain question'))]
with cf.ThreadPoolExecutor(len(jobs)) as pool:list(pool.map(one,jobs))

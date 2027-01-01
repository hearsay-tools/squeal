# says.py <idle s> name=binary ... : after an idle time, an edit that makes the named test FAIL. What does each first question say?
import os,sys,json,time,tempfile,subprocess as sp,concurrent.futures as cf,traceback
from pathlib import Path
base=Path(os.environ['GITHUB_WORKSPACE']);own='shared.test.mjs';idle=int(sys.argv[1])
def one(job):
 name,binary,session,way=job;tag='%s idle %ds %s | %s'%(name,idle,'session' if session else 'no session',way);h=Path(tempfile.mkdtemp(prefix='s'));r=h/'repo';r.mkdir();old=binary.endswith('.mjs');sq=['node',binary] if old else [binary]
 env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),CLAUDE_CODE_SESSION_ATTENDED='1')
 if not old:env['SQUEAL_RUNNER_HOST']=str((Path(os.environ['TMPDIR'])/'b266' if name=='beta266' else base)/'plugins/claude-code/dist/cli/squeal.mjs')
 def log(*a):print(tag,'|',*a,flush=True)
 def put(n,b):(r/n).parent.mkdir(exist_ok=True,parents=True);(r/n).write_text(b)
 def q(*a,**k):return sp.run([*sq,*a],cwd=r,env=env,capture_output=True,text=True,timeout=200,**k)
 def daemons():
  out=[]
  for p in Path('/proc').iterdir():
   if p.name.isdigit():
    try:
     if ('HOME='+str(h)).encode() in (p/'environ').read_bytes().split(b'\0'):
      c=(p/'cmdline').read_bytes().replace(b'\0',b' ').decode().strip()
      if c:out.append(c.split('/')[-1][:60])
    except OSError:pass
  return sorted(out)
 def ask(what,*a):
  t=time.monotonic();c=q(*a);s=(c.stdout+c.stderr).strip();log(what,'EXIT',c.returncode,'%.1f s'%(time.monotonic()-t),'TEXT',s[:900].replace('\n',' / '));return c
 def hook(event,sub,**x):
  cmd=['node',str(Path(binary).parents[1]/(sub+'.mjs'))] if old else [binary,'hook','claude-code',sub]
  c=sp.run(cmd,cwd=r,env=env,capture_output=True,text=True,timeout=60,input=json.dumps(dict(cwd=str(r),session_id='s700',hook_event_name=event,source='startup',prompt='edit x',transcript_path=str(h/'t.jsonl'),**x)));log('hook',sub,'exit',c.returncode,(c.stdout+c.stderr)[:260].replace('\n',' / '))
 try:
  put('.gitignore','node_modules/\n');put('package.json','{"type":"module"}');put('vitest.config.mjs',"export default {test:{include:['**/*.test.mjs']}};");put('squeal.config.json','{"coverage":{"enabled":false},"lint":{"enabled":false}}');(r/'node_modules').mkdir()
  for n in ('vitest','@vitest'):(r/'node_modules'/n).symlink_to((base/'node_modules'/n).resolve())
  put('shared.mjs','export const n=0;')
  for j in range(40):put('t/u%d.test.mjs'%j,"import {test} from 'vitest';import {n} from '../shared.mjs';test('u',()=>{n});")
  put(own,"import {test} from 'vitest';import {n} from './shared.mjs';test('own',()=>{if(n<0)throw Error('negative')});")
  for a in (['init','-q'],['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','before']):sp.run(['git',*a],cwd=r,env=env,check=True)
  c=q('start');assert c.returncode==0,c
  if session:hook('SessionStart','session-start');hook('UserPromptSubmit','user-prompt-submit')
  put('shared.mjs','export const n=1;');c=q('status','--wait=120000',own);log('first edit: exit',c.returncode,'(0 is right)');assert c.returncode==0,'SETUP FAULT '+c.stdout[:600]+c.stderr[:300];time.sleep(20)
  if session:hook('Stop','stop',stop_hook_active=False)
  log('idle begins',daemons());time.sleep(idle);log('idle ends',daemons())
  put('shared.mjs','export const n=-1;');time.sleep(3)
  if way=='nobody asks':time.sleep(25)
  first={'plain':('status',),'file':('status',own),'wait file':('status','--wait=60000',own),'nobody asks':('status',own)}[way]
  c=ask('FIRST squeal '+' '.join(first),*first);ok=c.stdout+c.stderr
  log('after it',daemons());time.sleep(15);ask('15 s later, status file','status',own)
  if way!='wait file':ask('then wait file','status','--wait=60000',own)
 except Exception:log('ERROR',traceback.format_exc()[-900:])
 finally:q('stop')
jobs=[(n,b,s,w) for n,b in (x.split('=') for x in sys.argv[2:]) for s in (False,True) for w in ('plain','file','wait file','nobody asks')]
def late(i):time.sleep(i*4);one(jobs[i])
with cf.ThreadPoolExecutor(len(jobs)) as pool:list(pool.map(late,range(len(jobs))))

import json,os,sqlite3,sys,time,traceback,subprocess as sp,threading,uuid,contextlib,re
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path as P
T=P(os.environ['TMPDIR']); monotime=time.monotonic
def one(side,kind):
 h=T/(side+kind); h.mkdir(); r=h/'r'; r.mkdir(); peer=h/'peer'; (h/'tmp').mkdir(); binary=T/'bins'/side
 dist=P.cwd()/('prev' if side=='base' else '.')/'plugins/claude-code/dist'
 env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h/'tmp'),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(dist/'cli/squeal.mjs'),SQUEAL_CI_DIST=str(dist))
 label=kind+':'+side
 def git(*args): sp.run(['git','-c','user.name=x','-c','user.email=x@example.org',*args],env=env,cwd=r,check=True)
 def write(f,text,root=r):
  p=root/f;p.parent.mkdir(parents=True,exist_ok=True); new=h/('new'+p.name);new.write_text(text);new.replace(p)
 def cli(*args,root=r,data=None):
  start=monotime(); p=sp.run([binary,*args],text=True,input=data,env=env,cwd=root,capture_output=True,timeout=38)
  return p.returncode,p.stdout,p.stderr,round(monotime()-start,3)
 def rows(sql):
  with contextlib.closing(sqlite3.connect(f'file:{r}/.git/squeal/store.sqlite?mode=ro',uri=True)) as db:return db.execute(sql).fetchall()
 def until(f):
  end=monotime()+15
  while not f():
   if monotime()>end:raise Exception(cli('status'))
   time.sleep(.025)
 def wait(args,root=r,ms='15000'):
  c,o,e,d=cli('status','--wait',ms,'--json',*args,root=root)
  try:
   v=json.loads(o); sel=v['selection']; files=sorted(((f.get('testFile') or f)['path'],f['state']) for f in sel['testFiles']); assert sel==v['wait']
  except Exception:print('invalid',label,c,o[-1100:],e);raise
  obs=[c,sel['result'],files,d,sel.get('reason'),sel.get('complete'),v.get('revision')]; print('WAIT',label,root.name,args,obs,flush=True);return obs
 def hook(s,n='post-tool-batch'):
  name={'session-start':'SessionStart','session-end':'SessionEnd','post-tool-batch':'PostToolBatch'}[n];data=dict(session_id=s,cwd=str(r),permission_mode='default',hook_event_name=name)
  if name=='SessionStart':data['source']='startup'
  if name=='SessionEnd':data['reason']='other'
  if name=='PostToolBatch':data['tool_calls']=[dict(tool_name='Read',tool_input=dict(file_path=str(r/'lib.mjs')),tool_use_id=str(uuid.uuid4()),tool_output='ok',tool_output_error=False)]
  c,o,e,d=cli('hook','claude-code',n,data=json.dumps(data));print('HOOK',label,s[-3:],name,c,d,(o+e).strip()[:850]);assert c==0 and d<1.8;return o
 write('.gitignore','node_modules/\n');write('package.json','{"name":"example","type":"module"}');(r/'node_modules').mkdir();(r/'node_modules/vitest').symlink_to(P.cwd()/'node_modules/vitest')
 cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}
 if kind=='hang':
  cfg['checks']=[dict(name='suite',runner='vitest',at='manual')]
  write('vitest.config.mjs',"export default {test:{cache:false,include:['*.test.mjs'],globalSetup:['./global.mjs']}};")
  write('global.mjs',"""import fs from 'node:fs';export default ()=>{
const old=fs.existsSync('../pid')?Number(fs.readFileSync('../pid','utf8')):0;let alive=false;
if(old)try{process.kill(old,0);alive=true}catch{}
fs.writeFileSync('../pid',String(process.pid));fs.appendFileSync('../events',`start ${Date.now()} ${process.pid} previous ${old} alive ${alive}\\n`);
return async()=>{fs.appendFileSync('../events',`close ${Date.now()} ${process.pid}\\n`);await new Promise(r=>setTimeout(r,45000))}};""")
  for i in range(9):write(f't{i}.test.mjs',"import {test} from 'vitest';import fs from 'node:fs';test('t',()=>fs.appendFileSync('../events',`body ${Date.now()} ${process.ppid} "+str(i)+"\\n`));")
 else:
  write('lib.mjs','export default 0;');write('a.test.mjs',"import {test} from 'vitest';import v from './lib.mjs';test('signal268',()=>{if(v%2)throw Error('RED268')});")
 write('squeal.config.json',json.dumps(cfg));git('init','-qb','main');git('add','.');git('commit','-qm','seed')
 try:
  q=cli('start');assert q[0]==0,q
  if kind=='hang':
   for turn in [1,2]:
    report=cli('run','suite',*(['t0.test.mjs'] if turn==1 else []),'--wait','25000');print('TEARDOWN',side,turn,report[0],report[3],report[1][:650],report[2]);print('EVENTS',side,(h/'events').read_text());assert report[0]==0
    if turn==1:until(lambda:'close' in (h/'events').read_text());write('other.mjs','export default 1;')
   return
  assert wait(['a.test.mjs'])[0]==0
  a,b=[str(uuid.uuid4()) for _ in range(2)]
  for s in [a,b]:hook(s,'session-start');hook(s)
  for turn in range(1,5):
   write('lib.mjs',f'export default {turn};');assert wait(['lib.mjs'])[0]==turn%2
   time.sleep(.42)
   if turn==1:hook(a);hook(a,'session-end')
   if turn==3:
    a=str(uuid.uuid4());hook(a,'session-start');hook(a,'session-end')
   news=[]
   for i in range(3):news.append(hook(b));time.sleep(.18)
   lines=[l for m in news if m for l in json.loads(m)['hookSpecificOutput']['additionalContext'].splitlines() if re.search(r'\b(FAIL|PASS)\s+',l) and 'signal268' in l]
   print('SURVIVING',side,turn,lines);assert len(lines)==1 and ('FAIL' if turn%2 else 'PASS') in lines[0]
  hook(b,'session-end')
 finally:print('STOP',label,cli('stop')[:2])
red=0
for k in ['hang','end']:
 for s in ['base','head']:
  try:one(s,k)
  except Exception:traceback.print_exc();red+=1
raise SystemExit(red)

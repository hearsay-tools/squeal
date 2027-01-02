import json,os,sqlite3,sys,time,traceback,subprocess as sp,threading,uuid,contextlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path as P
T=P(os.environ['TMPDIR']); kind=sys.argv[1]; monotime=time.monotonic
V=kind in ['broken','listed','unlisted','drop']; B=kind=='broken'; S=kind=='shared'
A='spec/a.'+('spec' if V else 'test')+'.mjs'; X='spec/x.test.mjs' if B or not V else 'spec/x.spec.mjs'; M='lib.mjs'; C='vitest.config.mjs'
paths=[[A],[M],['spec'],[A,X,M]]
config='export default {test:{include:["spec/*.spec.mjs"],cache:false,maxWorkers:2}};'
def one(side,fail):
 h=T/(side+str(fail)); h.mkdir(); r=h/'r'; r.mkdir(); peer=h/'peer'; (h/'tmp').mkdir(); binary=T/'bins'/side
 dist=P.cwd()/('prev' if side=='base' else '.')/'plugins/claude-code/dist'
 env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h/'tmp'),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(dist/'cli/squeal.mjs'),SQUEAL_CI_DIST=str(dist))
 label=kind+':'+side+':'+str(fail)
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
 def hook(first=False):
  name='SessionStart' if first else 'PostToolBatch';data=dict(session_id=session,cwd=str(r),permission_mode='default',hook_event_name=name)
  if first:data['source']='startup'
  else:data['tool_calls']=[dict(tool_name='Read',tool_input=dict(file_path=str(r/M)),tool_use_id=str(uuid.uuid4()),tool_output='ok',tool_output_error=False)]
  c,o,e,d=cli('hook','claude-code','session-start' if first else 'post-tool-batch',data=json.dumps(data));print('HOOK',label,name,c,d,(o+e).strip()[:920]);return d
 def test(path,body,read=True):
  start="import {test} from 'vitest';" if '.spec.' in path else "import test from 'node:test';"
  return start+"import fs from 'node:fs';"+("import v from '../lib.mjs';" if read else '')+"test('signal268',async()=>{"+body+"});"
 delay="await new Promise(r=>setTimeout(r,350));"
 lose="if(v)throw Error('RED268');"; src=f'export default {fail}; // edited'
 session=str(uuid.uuid4());write(M,'export default 0;'); write('.gitignore','node_modules/\nout/\n');write('package.json','{"name":"example","type":"module"}')
 cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'},'observe':{'runtimeInputs':True}}
 if B or not V:cfg['nodeTest']=[{'name':'app','include':['spec/*.test.mjs']}]
 if V:write(C,config)
 write('squeal.config.json',json.dumps(cfg));(r/'node_modules').mkdir()
 if V:(r/'node_modules/vitest').symlink_to(P.cwd()/'node_modules/vitest')
 body=lose
 if kind in ['listed','unlisted']:
  (r/'out').mkdir();body="fs.existsSync('out');"+lose
  if kind=='listed':body="if(fs.readdirSync('out').includes('bad'))throw Error('RED268');"
 if S:body="if(v!==2){fs.appendFileSync('../who',process.cwd()+'\\n');"+delay+lose+"}"
 if kind=='drop':body="if(v===2){fs.writeFileSync('../began','');"+delay+"}"+lose
 write(A,test(A,body));write(X,test(X,'void v;'));git('init','-qb','main');git('add','.');git('commit','-qm','seed')
 if S:git('worktree','add','-q','--detach',peer);(peer/'node_modules').mkdir()
 try:
  for root in ([r,peer] if S else [r]):
   a=cli('start',root=root);assert a[0]==0,a
   seed=wait([A,X],root=root);assert seed[0]==0,seed
  hook(True);hook();time.sleep(.18)
  if kind=='back':
   (r/A).unlink(); assert len(wait([M])[2])==1
   write(A,test(A,delay+('throw Error("RED268");' if fail else 'void v;')))
  if B:
   write(C,"throw Error('BROKEN268');\n"+config);write(M,src)
   time.sleep(.65);print('BROKEN',label,cli('status')[1][:700]);
   for args in paths[1:]: print('PARTIAL',label,wait(args,ms='3000'))
   print('PARTIAL-RUN',label,cli('run','tests',M,'--wait','3000'));write(C,config+'//back')
  if kind=='listed':write('out/'+('bad' if fail else 'good'),'written')
  if kind=='unlisted':write(M,src)
  if kind=='drop':
   write(M,'export default 2;');until(lambda:(h/'began').exists());write(X,test(X,'',False));write(M,src)
  if S:
   (h/'who').write_text('');write(M,src,peer);until(lambda:(h/'who').read_text()!='');write(M,src)
  def build():
   for i in range(25):write(f'out/noise{i}/value','same');time.sleep(.024)
  with ThreadPoolExecutor(6) as pool:
   if kind=='unlisted':pool.submit(build)
   jobs=[pool.submit(wait,args) for args in paths];res=[j.result() for j in jobs]
  print('RUN',label,cli('run','tests',M,'--wait','15000'))
  if S:print('SHARE',label,(h/'who').read_text().splitlines(),rows('select path,count(key),count(distinct key) from test_file_keys group by path'))
  for i in range(3):time.sleep(.25);hook()
  print('SEEN',label,rows('select c.test_path,s.validity,s.outcome from checks c join known_states s on c.id=s.check_id where c.kind="test"'))
  return res
 finally:
  for root in ([peer,r] if S else [r]): print('STOP',label,cli('stop',root=root)[0])
red=0
for fail in [1,0]:
 results={}
 for side in (['base','head'] if fail else ['head','base']):
  try:results[side]=one(side,fail)
  except Exception:traceback.print_exc();red+=1
 if len(results)<2:continue
 for i,(base,head) in enumerate(zip(results['base'],results['head'])):
  want=[fail,'fail' if fail else 'pass',sorted([(f,'current') for f in ([A] if i==0 or (i==1 and kind=='drop') else [A,X])])]
  delta=round(head[3]-base[3],3);ok=head[:3]==want;print('PAIR',kind,fail,i,'match',ok,'control',base[:3]==want,'delta',delta,'old',base,'new',head)
  red+=int(not ok or delta>.5)
raise SystemExit(red)

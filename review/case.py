import json,os,sqlite3,subprocess as sp,sys,shutil,tempfile,time,uuid,contextlib
from pathlib import Path
T=Path(os.environ['TMPDIR']);cli=T/'squeal';ROOT=Path.cwd();start=time.monotonic()
def say(*a):print(round(time.monotonic()-start,2),*a,flush=True)
def call(t,*args,text=None,ok=False,timeout=125,env=None):
 p=sp.run(args,cwd=t,env=env or E,input=text,timeout=timeout,capture_output=True,text=True)
 if ok and p.returncode:raise RuntimeError((t.name,args,p.returncode,p.stdout[-800:],p.stderr[-800:]))
 return p.returncode,(p.stdout+p.stderr).strip()
def git(t,*args):return call(t,'git',*args,ok=True)[1]
def sq(t,*args,**kw):return call(t,cli,*args,**kw)
def sql(q,*args):
 with contextlib.closing(sqlite3.connect(f'file:{db}?mode=ro',uri=True)) as c:return c.execute(q,args).fetchall()
def put(t,n,s):p=t/n;p.parent.mkdir(exist_ok=True,parents=True);p.write_text(s)
def fixture(n=2):
 global E,B,A,trees,db,sessions
 B=Path(tempfile.mkdtemp(dir=T));A=B/'a';A.mkdir();trees=[B/x for x in 'abc'[:n]];db=A/'.git/squeal/store.sqlite';sessions={t:str(uuid.uuid4()) for t in trees}
 for d in ['h','r','tmp']:(B/d).mkdir(mode=0o700)
 E=dict(HOME=str(B/'h'),PATH=str(Path(shutil.which('node')).parent)+':/usr/bin:/bin',TMPDIR=str(B/'tmp'),XDG_RUNTIME_DIR=str(B/'r'),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',SQUEAL_RUNNER_HOST=str(ROOT/'plugins/claude-code/dist/cli/squeal.mjs'),**{f'GIT_{a}_{b}':'x@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
 git(A,'init','-q','-b','main');put(A,'.gitignore','node_modules/\n');put(A,'package.json','{"type":"module","private":true}');put(A,'package-lock.json','{"lockfileVersion":3}')
def seed(policy):
 put(A,'squeal.config.json',json.dumps(dict(coverage=dict(enabled=False),lint=dict(enabled=False),**policy)));git(A,'add','.');git(A,'commit','-qm','initial')
 for t in trees[1:]:git(A,'worktree','add','-q','-b',t.name,t)
 for t in trees:modules(t)
def modules(t):
 m=t/'node_modules';m.mkdir();(m/'vitest').symlink_to(ROOT/'node_modules/vitest')
def begin(t,warm=False):
 say(t.name,'start',sq(t,'start',ok=True))
 if warm:
  rc,s=sq(t,'run','--all','--wait','110000');say(t.name,'warm',rc,s[-500:]);assert not rc
hist=[]
def hook(t,name,path='signal.mjs'):
 ev,cmd={'open':('SessionStart','session-start'),'prompt':('UserPromptSubmit','user-prompt-submit'),'edit':('PostToolBatch','post-tool-batch'),'read':('PostToolBatch','post-tool-batch'),'stop':('Stop','stop')}[name];data=dict(cwd=str(t),session_id=sessions[t],hook_event_name=ev)
 if name=='open':data.update(source='startup')
 elif name=='stop':data.update(stop_hook_active=False,last_assistant_message='Done.')
 elif name=='prompt':data.update(prompt='go on')
 else:data.update(tool_calls=[dict(tool_name='Edit' if name=='edit' else 'Read',tool_use_id=str(uuid.uuid4()),tool_input=dict(file_path=str(t/path)),tool_output='ok',tool_output_error=False)])
 rc,s=sq(t,'hook','claude-code',cmd,text=json.dumps(data),timeout=22)
 if s or rc or name!='read':say('hook',t.name,name,rc,s[:1800 if name!='open' else 370])
 hist.append((t,name,rc,s));return s
def state(t,file,store=None):
 return sql('select k.path,k.revision,m.value,k.pending,s.validity,s.outcome,substr(k.key,1,10),substr(w2.root,-1) from test_file_keys k join worktrees w on w.id=k.worktree_id left join checks c on c.project=k.project and c.test_path=k.path and c.kind="test" left join known_states s on s.check_id=c.id and s.worktree_id=w.id left join meta m on m.key="dev.ledger."||k.worktree_id||".listed" left join test_files f on f.path=k.path and f.project=k.project left join worktrees w2 on w2.id=f.updated_by where w.root=? and k.path=?',str(t),file)
def wait(pred,sec=70):
 end=time.monotonic()+sec
 while not pred():
  if time.monotonic()>end:raise RuntimeError('wait expired')
  time.sleep(.15)
def finish():
 for t in trees:say('stop',t.name,sq(t,'stop'))
def sample(t,file,expect):
 for args in [['status'],['status',file],['status','--wait','15000',file],['why',file]]:
  rc,s=sq(t,*args);say(t.name,args,rc,s[:850]);
  if '--wait' in args and rc!=expect:say('DISAGREE',expect,rc)
 say(t.name,'SQL',state(t,file))
def modules(t):
 src=ROOT/'node_modules';dst=t/'node_modules';dst.mkdir();(dst/'.pnpm').mkdir();ln=os.readlink(src/'vitest');todo=[Path(ln).parts[1]];seen=set();store=(src/'.pnpm').resolve()
 while todo:
  x=todo.pop()
  if x in seen:continue
  seen.add(x);p=store/x;shutil.copytree(p,dst/'.pnpm'/x,symlinks=True,copy_function=os.link)
  for f in p.rglob('*'):
   if f.is_symlink() and f.resolve().is_relative_to(store):todo.append(f.resolve().relative_to(store).parts[0])
 os.symlink(ln,dst/'vitest');shutil.copyfile(store/'lock.yaml',dst/'.pnpm/lock.yaml')
def walks():
 for log in (db.parent/'logs').glob('daemon*.log'):
  for ln in log.read_text(errors='replace').splitlines():
   if 'walks of test files' in ln or 'ended with an error' in ln:say(ln[-165:])
def facts(t,store):
 with contextlib.closing(sqlite3.connect(f'file:{store}?mode=ro',uri=True)) as conn:
  return {p:(k,v,o) for p,k,v,o in conn.execute('select k.path,k.key,s.validity,s.outcome from test_file_keys k join worktrees w on w.id=k.worktree_id join checks c on c.project=k.project and c.test_path=k.path join known_states s on s.check_id=c.id and s.worktree_id=w.id where w.root=? and c.kind="test"', [str(t)])}
def show(t):return {p:((k or '-')[:8],v,o) for p,(k,v,o) in t.items() if not p.startswith('pad')}
def cold(t):
 d=Path(tempfile.mkdtemp(dir=B))/'fresh';shutil.copytree(t,d,ignore=shutil.ignore_patterns('.git','node_modules'));git(d,'init','-q','-b','main');git(d,'add','.');git(d,'commit','-qm','fresh');modules(d);time.sleep(.4);begin(d);rc,s=sq(d,'run','--all','--force','--wait','55000');r=facts(d,d/'.git/squeal/store.sqlite');sq(d,'stop');say('fresh',t.name,rc,len(r),show(r));return r
fixture();a,b=trees
put(A,'vitest.config.mjs',"export default {resolve:{alias:{'~':import.meta.dirname+'/src','ui?local':import.meta.dirname+'/src'}},test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};")
for j in range(8):put(A,f'pad{j}.test.mjs',"import {it} from 'vitest';it('pad',()=>{});")
put(A,'src/choice.js','export default 0;')
for prefix,source in [('choice','./src/choice'),('later','~/later'),('query','ui?local/query'),('gone','./src/gone.mjs')]:
 for i in [1,2]:
  put(A,f'{prefix}{i}.test.mjs',f"import {{it,expect}} from 'vitest';it('{prefix}{i}',async()=>{{const x=await import('{source}').then(m=>m.default,()=>0);expect(x).toBe(0)}});")
seed({'baseline':{'onStart':'lookup-then-run-missing'}});time.sleep(2);begin(a,True);time.sleep(2);walks();begin(b,True);time.sleep(.8);walks()
for t in trees:hook(t,'open');say('initial',t.name,show(facts(t,db)))
def edit(t,src):
 for p in src:put(t,'src/'+p+'.mjs','export default 1;\n')
 hook(t,'edit','src/'+src[0]+'.mjs')
def check(t,src):
 say('automatic',t.name,show(facts(t,db)));hook(t,'read')
 for p in src:
  rc,s=sq(t,'status','--wait','16000','src/'+p+'.mjs');say('source',t.name,p,rc,s[:650]);
  if rc!=1 or any(f'{p}{i}.test.mjs' not in s for i in [1,2]):say('SOURCE CHECK',t.name,p)
 rc,s=sq(t,'status','--wait','25000',*[p.name for p in t.glob('*.test.mjs')]);say('wait',t.name,rc,s[:700]);given=facts(t,db);fresh=cold(t);delta=[p for p in set(given)|set(fresh) if given.get(p)!=fresh.get(p)];say('DIFF',t.name,delta,show(given));hook(t,'stop')
edit(a,['choice']);edit(b,['later','query','gone']);time.sleep(9);check(a,['choice']);check(b,['later','query','gone'])
edit(a,['later','query','gone']);edit(b,['choice']);time.sleep(10)
for t in trees:check(t,['choice','later','query','gone'])
walks();finish();say('END')

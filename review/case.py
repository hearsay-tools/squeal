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
 if 'stable-checkout' in str(cli):
  p=cli.parent.parent;rc,s=call(t,p/'hooks/run','node','--disable-warning=ExperimentalWarning',p/'dist'/(cmd+'.mjs'),env=dict(E,CLAUDE_PLUGIN_ROOT=str(p),CLAUDE_PROJECT_DIR=str(t)),text=json.dumps(data),timeout=22)
 else:rc,s=sq(t,'hook','claude-code',cmd,text=json.dumps(data),timeout=22)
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
def use(v):
 global cli
 cli={'stable':ROOT/'stable-checkout/plugins/claude-code/bin/squeal','b259':T/'b259/bin/squeal','b260':T/'squeal'}[v]
 if v=='b260':E['SQUEAL_RUNNER_HOST']=str(ROOT/'plugins/claude-code/dist/cli/squeal.mjs')
 else:E.pop('SQUEAL_RUNNER_HOST',None)
 say('use',v,sq(A,'--version',ok=True))
def owned():
 for pp in Path('/proc').glob('[0-9]*'):
  if int(pp.name)==os.getpid():continue
  try:
   if (pp/'cwd').resolve().is_relative_to(B) or any(os.readlink(f).startswith(str(B)+'/') for f in (pp/'fd').iterdir()):yield int(pp.name)
  except OSError:pass
def crash():
 n=0
 for _ in range(3):
  for pid in list(owned()):
   try:os.kill(pid,9);n+=1
   except ProcessLookupError:pass
  time.sleep(.15)
 say('stopped fixture processes',n,list(owned()))
def inspect(tag):
 say(tag,'busy',sql('select substr(w.root,-1),pending,count(*) from test_file_keys k join worktrees w on w.id=k.worktree_id group by 1,2'))
 for t in trees:say(tag,t.name,'stored failure',state(t,'r0.test.mjs'),'unchanged',state(t,'r7.test.mjs'))
 say(tag,'lists',sql('select substr(w.root,-1),count(*) from test_files f join worktrees w on w.id=f.updated_by group by 1'))
def verify(tag):
 for t in trees:
  files=sorted(p.name for p in t.glob('*.test.mjs'));rc,s=sq(t,'status','--wait','40000',*files);rt=facts(t,db);wrong=[]
  for i,name in enumerate(files):
   k,v,o=rt.get(name,(None,None,None));target='fail' if 'default 1' in (t/f'src/{i}.mjs').read_text() else 'pass'
   if v!='current' or target!=o or not k:wrong.append((name,v,o,target))
  say(tag,'verdict',t.name,rc,len(rt),[p for p,(_,_,o) in rt.items() if o=='fail'],wrong,s[:850]);
  if wrong or rc!=int(any(o=='fail' for _,_,o in rt.values())):say('FAULT',tag,t.name,wrong,s[-700:]);
  hook(t,'prompt');hook(t,'stop')
 inspect(tag)
def change(t,i,v,marker):put(t,f'src/{i}.mjs',f'export default {v}; // {marker}\n')
def cycle(old):
 fixture();a,b=trees;use(old)
 put(a,'vitest.config.mjs',"export default {test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};")
 for i in range(9):
  change(a,i,0,'initial');delay='await new Promise(r=>setTimeout(r,2600));' if i in (1,2) else ''
  put(a,f'r{i}.test.mjs',f"import {{test}} from 'vitest';import x from './src/{i}.mjs';test('red{i}',async()=>{{{delay}if(x)throw Error('RED{i}')}});")
 seed({'baseline':{'onStart':'lookup-then-run-missing'}});time.sleep(2)
 for t in trees:begin(t,True);hook(t,'open')
 change(a,0,1,'first');time.sleep(1);verify('stored');walks()
 for turn,nxt in enumerate(['b260',old]):
  for t in trees:change(t,6,0,'advance'+str(turn)+t.name);say('advance',t.name,sq(t,'status','--wait','20000','r6.test.mjs'))
  time.sleep(1);inspect('advanced');change(a,1,1-turn,'next'+str(turn));change(b,2,1-turn,'next'+str(turn));
  try:wait(lambda:sql('select count(*) from test_file_keys where pending is not null')[0][0]>=2,2)
  except RuntimeError: say('only one pending?')
  inspect('handoff');crash();change(b,3,turn,'offline'+str(turn));use(nxt)
  for t in trees:begin(t)
  verify(nxt);walks()
 change(a,0,0,'repair');change(b,3,0,'repair');verify('repair');finish();say('END',old)
for v in ['stable']:
 try:cycle(v)
 except Exception:
  import traceback;traceback.print_exc();crash()

fixture(1);use("stable")
put(A,'both.mjs','export default 0;');put(A,'vitest.config.mjs',"export default {test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};")
for j,expr in enumerate(["fs.readFileSync('.git/HEAD','utf8').includes('other')","fs.readFileSync('.git/config','utf8').includes('red')","x",'false',"fs.readFileSync('.git/HEAD','utf8').includes('other')","fs.readFileSync('.git/config','utf8').includes('red')"]):
 if j<2:continue
 probe="fs.statSync('.git');" if j<=1 else ''
 put(A,f'r{j}.test.mjs',f"import {{test}} from 'vitest';import fs from 'node:fs'; import x from './both.mjs'; test('red{j}',()=>{{{probe}if({expr})throw Error('RED{j}')}});")
seed({});git(A,'branch','other');git(A,'config','test.mode','blue');begin(A,True);hook(A,'open');seen={}
for i,(branch,setting,data) in enumerate(['000','100','110','111','011','010','000','111','101','001','000']):
 b=['main','other'][int(branch)];s=['blue','red'][int(setting)];git(A,'switch','-q',b);git(A,'config','test.mode',s)
 if data not in (A/'both.mjs').read_text():put(A,'both.mjs','export default '+data+';')
 say('raw',git(A,'branch','--show-current'),git(A,'config','test.mode'));time.sleep(.6);rc,s=sq(A,'status','--wait','18000',*[p.name for p in A.glob('*.test.mjs')]);r=facts(A,db);say('KEYS',i,b,setting,data,rc,show(r));
 if i in (0,1,2):
  say('closure',sql('select path,closure_paths from test_files'));say('status',s[:1300]);rc,s=call(A,'node','node_modules/vitest/vitest.mjs','run','--reporter=verbose');say('PLAIN',rc,s[:1800])
 for j,x in enumerate([branch,branch+setting,'','',branch,branch+setting]):
  if j<2:continue
  name=f'r{j}.test.mjs';k,v,o=r.get(name,(None,None,None));target='fail' if (branch+setting+data+'0'+branch+setting)[j]=='1' else 'pass';expect=seen.setdefault((name,x,data),k)
  if k!=expect or not k or v!='current' or o!=target:say('MISMATCH',i,name,expect,target)
 hook(A,'read')
finish();say('END')

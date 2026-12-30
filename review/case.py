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
 for args in [['status'],['status',file],['status','--wait','15000',file],['why','red260']]:
  rc,s=sq(t,*args);say(t.name,args,rc,s[:850]);
  if '--wait' in args and rc!=expect:say('DISAGREE',expect,rc)
 say(t.name,'SQL',state(t,file))
fixture();a,b=trees;f='evidence.test.mjs'
for j in range(430):put(A,'data/'+str(j)+'x'*218+'.txt','ok')
for j in range(48):put(A,f'p{j}.test.mjs',f"import test from 'node:test';test('p{j}',()=>{{}});")
put(A,f,"import test from 'node:test'; import x from './signal.mjs';test('red260',()=>{if(x)throw Error('RED260')});")
put(A,'signal.mjs','export default 0;');seed({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'inputs':{'p*.test.mjs':['data/*.txt']}})
for t in trees:begin(t,True)
who={}
for role in ['hot','aged','restart']:
 sessions={t:str(uuid.uuid4()) for t in trees};who[role]=sessions
 for t in trees:hook(t,'open')
sessions=who['hot']
say('list bytes, paths',sql('select sum(length(closure_paths)),sum(json_array_length(closure_paths)) from test_files'))
for t in trees:
 put(t,'signal.mjs','export default 1;');hook(t,'edit');rc,s=sq(t,'status','--wait','30000',f);say('failing',t.name,rc,s[:550]);time.sleep(1)
for t in trees:hook(t,'prompt');hook(t,'stop')
put(b,'signal.mjs','export default 0; // repair');hook(b,'edit');say('repaired',sq(b,'status','--wait','30000',f));time.sleep(1)
for i,t in enumerate(trees):
 put(t,'p1.test.mjs',(t/'p1.test.mjs').read_text()+'// save'+str(i));say('advance',t.name,sq(t,'status','--wait','30000','p1.test.mjs'))
for stage in ["hot","restart"]:
 if stage=='aged':time.sleep(64)
 if stage=='restart':
  import signal
  owners=[]
  for p in Path("/proc").iterdir():
   try:
    if p.name.isdigit() and (p/"exe").samefile(cli):owners.append(int(p.name))
   except OSError:pass
  say('live candidate processes',len(owners));assert len(owners)==1
  os.kill(owners[0],signal.SIGKILL);time.sleep(2)
  for t in trees:begin(t)
  time.sleep(3)
 sessions=who[stage];say('STAGE',stage)
 for t in trees:
  if stage=='aged':hook(t,'stop');hook(t,'prompt')
  else:hook(t,'prompt');hook(t,'stop')
  sample(t,f,int(t==a));hook(t,'read')
for t in trees:say('TRANSITIONS',t.name,sql('select t.revision,t.from_outcome,t.to_outcome from transitions t join worktrees w on w.id=t.worktree_id join checks c on c.id=t.check_id where w.root=? and c.test_path=? and c.kind="test"',str(t),f))
finish();say('END')

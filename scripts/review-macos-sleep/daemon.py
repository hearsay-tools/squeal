import json,os,pathlib,subprocess,time,sqlite3,statistics,uuid,sys
repo=pathlib.Path.cwd(); out=repo/'review-sleep-evidence';out.mkdir(exist_ok=True)
node=os.environ['SQUEAL_NODE'];bundle=repo/'plugins/claude-code/dist/cli/squeal.mjs';work=pathlib.Path(os.environ['RUNNER_TEMP'])/'squeal-sleep-review';work.mkdir(mode=0o700,exist_ok=True)
rows=[]
def say(kind,**kw):
 r={'kind':kind,**kw};rows.append(r);print(json.dumps(r),flush=True);(out/'rows.json').write_text(json.dumps(rows,indent=2))
def call(cmd,root,env,input=None,timeout=40):
 p=subprocess.run([str(x) for x in cmd],cwd=root,env=env,text=True,input=input,capture_output=True,timeout=timeout)
 if p.returncode:raise RuntimeError((cmd,p.returncode,p.stdout[-1200:],p.stderr[-1200:]))
 return p.stdout

def cpu(pid,env):
 s=call(['ps','-o','time=','-p',str(pid)],repo,env).strip();parts=s.split(':');v=0
 for part in parts:v=v*60+float(part)
 return v
for leg in ['base','head']:
 cli=repo/('review-squeal-'+leg); top=work/leg;top.mkdir(mode=0o700);home=top/'home';home.mkdir(mode=0o700);main=top/'repo';main.mkdir(mode=0o700)
 env={**os.environ,'HOME':str(home),'TMPDIR':str(home),'XDG_RUNTIME_DIR':str(home),'PATH':str(pathlib.Path(node).parent)+':'+os.environ['PATH'],'SQUEAL_RUNNER_HOST':str(bundle),'GIT_NO_REPLACE_OBJECTS':'1','CLAUDE_CODE_SESSION_ATTENDED':'1','SQUEAL_WAITER_TIMEOUT_MS':'50'}
 def git(root,*args):return call(['git','-c','user.name=review','-c','user.email=review@example.invalid','-c','protocol.file.allow=always',*args],root,env).strip()
 git(main,'init','-q');(main/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}));(main/'value.mjs').write_text('export default 0;');(main/'a.test.mjs').write_text("import test from 'node:test';import n from './value.mjs';import s from './sub/n.mjs';test('value:'+n+':'+s,()=>{});")
 # Track the inputs first, then make the inner repository. The linked worktree has its Git directory outside its root.
 (main/'sub').mkdir();(main/'sub/n.mjs').write_text('export default 0;');git(main,'add','.');git(main,'commit','-qm','seed')
 tree=git(main,'rev-parse','HEAD^{tree}');parent=git(main,'rev-parse','HEAD');branches=[]
 for n in range(10):
  oid=git(main,'commit-tree',tree,'-p',parent,'-m',f'empty-tree-{n}');name=f'review-{n}';git(main,'branch',name,oid);branches.append(name);parent=oid
 linked=top/'linked';git(main,'worktree','add','-q','--detach',str(linked),'HEAD');roots=[main,linked]
 for root in roots:
  git(root/'sub','init','-q');git(root/'sub','add','.');git(root/'sub','commit','-qm','nested')
 dbpath=main/'.git/squeal/store.sqlite'
 log=open(out/(leg+'-daemon.log'),'w');proc=subprocess.Popen([str(cli),'daemon','.'],cwd=main,env=env,stdout=log,stderr=log)
 db=None
 try:
  ready_by=time.monotonic()+30
  while time.monotonic()<ready_by:
   q=subprocess.run([str(cli),'status','--json'],cwd=main,env=env,text=True,capture_output=True,timeout=10)
   try:ready=json.loads(q.stdout).get('daemon',{}).get('state')=='alive'
   except:ready=False
   if ready:break
   assert proc.poll() is None,(leg,'startup ended',proc.returncode)
   time.sleep(.1)
  else:raise RuntimeError((leg,'daemon not ready'))
  for root in roots:
   payload=json.dumps({'cwd':str(root),'session_id':str(uuid.uuid4()),'source':'startup','hook_event_name':'SessionStart'})
   text=call([cli,'hook','claude-code','session-start'],root,{**env,'CLAUDE_PLUGIN_ROOT':str(repo/'plugins/claude-code'),'CLAUDE_PROJECT_DIR':str(root)},input=payload,timeout=10);say('register',leg=leg,root=root.name,text=text)
   call([cli,'run','--all','--wait','60000'],root,env,timeout=90)
  db=sqlite3.connect('file:'+str(dbpath)+'?mode=ro',uri=True,timeout=1);db.execute('pragma query_only=on')
  ids={str(root):db.execute('select id from worktrees where root=?',(str(root.resolve()),)).fetchone()[0] for root in roots}
  def hashof(root,path):
   row=db.execute('select hash from file_hashes where worktree_id=? and path=?',(ids[str(root)],path)).fetchone();return None if row is None else row[0]
  def head(root):
   row=db.execute('select head from revisions where worktree_id=? order by number desc limit 1',(ids[str(root)],)).fetchone();return None if row is None else row[0]
  def noticed(root,kind,changed,predicate,quiet=0):
   began=time.monotonic();changed();first=None
   while time.monotonic()-began<35:
    if predicate():first=(time.monotonic()-began)*1000;break
    if proc.poll() is not None:raise RuntimeError((leg,'daemon exited',proc.returncode))
    time.sleep(.02)
   say('notice',leg=leg,root=root.name,operation=kind,quiet_s=quiet,ms=first,within_5s=first is not None and first<5000)
  for root in roots:
   assert hashof(root,'value.mjs') is not None,(leg,root,'no hash')
  # No status RPC or hook during the measured idle interval. SQLite reads below do not ask the daemon to compare.
  time.sleep(2);before=cpu(proc.pid,env);began=time.monotonic();time.sleep(300);after=cpu(proc.pid,env);say('idle_cpu',leg=leg,seconds=time.monotonic()-began,cpu_seconds=after-before,pid_alive=proc.poll() is None)
  seq=0
  def edit(root,path,quiet=0,extra=False):
   global_seq=None
   old=hashof(root,path);value=f'export default {time.time_ns()};'
   def changed():
    if extra:
     folder=root/f'instant-{time.time_ns()}/deep';folder.mkdir(parents=True);(folder/'filled.mjs').write_text('export default 1;')
    (root/path).write_text(value)
   noticed(root,'edit:'+path,changed,lambda:hashof(root,path) not in [None,old],quiet)
  for root in roots:edit(root,'value.mjs',300)
  for pause in [10,1]:
   time.sleep(pause)
   for root in roots:edit(root,'sub/n.mjs',pause)
  for n in range(100):edit(roots[n%2], 'value.mjs' if n%4<2 else 'sub/n.mjs',extra=n%10==0)
  for n in range(10):
   root=roots[n%2];branch=branches[n];want=git(main,'rev-parse',branch)
   noticed(root,'branch-switch',lambda root=root,branch=branch:git(root,'switch','-q',branch),lambda root=root,want=want:head(root)==want)
  for n in range(10):
   root=roots[n%2];want=[None]
   def commit(root=root):git(root,'commit','--allow-empty','-qm',f'outside-{n}');want[0]=git(root,'rev-parse','HEAD')
   noticed(root,'empty-commit',commit,lambda root=root:head(root)==want[0])
  for root in roots:
   began=time.monotonic();p=subprocess.run([str(cli),'stop'],cwd=root,env=env,text=True,capture_output=True,timeout=25);say('stop',leg=leg,root=root.name,code=p.returncode,ms=(time.monotonic()-began)*1000,out=p.stdout,err=p.stderr)
 finally:
  if db:db.close()
  if proc.poll() is None:proc.terminate()
  try:proc.wait(timeout=20)
  except subprocess.TimeoutExpired:proc.kill();proc.wait(timeout=5);say('forced_shutdown',leg=leg)
  say('exit',leg=leg,code=proc.returncode);log.close()
 vals=[r['ms'] for r in rows if r['kind']=='notice' and r['leg']==leg and r['ms'] is not None];miss=[r for r in rows if r['kind']=='notice' and r['leg']==leg and r['ms'] is None]
 say('summary',leg=leg,notices=len(vals),missed=len(miss),median_ms=statistics.median(vals) if vals else None,max_ms=max(vals) if vals else None)

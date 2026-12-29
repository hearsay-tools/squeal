import os,sys,subprocess,pathlib,time,json,sqlite3,shutil,signal,contextlib
R=pathlib.Path.cwd(); STORE=pathlib.Path('/tmp/disk1154'); OUT=R/'evidence';OUT.mkdir(exist_ok=True)
assert os.path.ismount(STORE) and os.statvfs(STORE).f_blocks*os.statvfs(STORE).f_frsize<=70*1024*1024
bins={'native':[str(R/'rust/target/debug/squeal')],'250':[str(R/'bin250/squeal')],'stable':['node',str(R/'stable/plugins/claude-code/dist/cli/squeal.mjs')]}
def free():s=os.statvfs(STORE);return s.f_bavail*s.f_frsize
def fill(p):
 with p.open('wb',buffering=0) as f:
  while free()>0:
   try:f.write(b'x'*min(1024*1024,free()))
   except OSError:break
 assert free()==0

def until(fn,seconds):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  if fn():return True
  time.sleep(.10)
 return False

def case(side,mode,act,n=0):
 name=f'{side}-{mode}-{act}-{n}';out=OUT/name;out.mkdir(); home=STORE/name;home.mkdir();repo=home/'repo';repo.mkdir();scratch=home/'scratch';scratch.mkdir();filler=home/'filler'
 env=dict(PATH=os.environ['PATH'],HOME=str(home),TMPDIR=str(scratch),XDG_RUNTIME_DIR=str(scratch),XDG_CONFIG_HOME=str(home/'.config'));cli=bins[side]
 test=repo/'x.test.mjs';store=repo/'.git/squeal/store.sqlite';ran=out/'ran';gate=out/'gate';logpath=out/'daemon';log=logpath.open('wb')
 def edit(tag):
  action='';
  if tag=='held':action=f"while (!fs.existsSync({json.dumps(str(gate))})) await new Promise(r=>setTimeout(r,25));"
  fail="throw new Error('latest edit')" if tag in ['latest','later'] else ''
  code=f"import fs from 'node:fs'; import {{test}} from 'node:test';test('disk',async()=>{{fs.appendFileSync({json.dumps(str(ran))},'{tag}\\n');{action}{fail}}});"
  with test.open('r+' if test.exists() else 'w') as f:f.seek(0);f.write(code.ljust(1024));f.truncate(1024)
 def tags():return ran.read_text().splitlines() if ran.exists() else []
 def db(sql):
  try:
   with contextlib.closing(sqlite3.connect(f'file:{store}?mode=ro',uri=True,timeout=.1)) as c:return c.execute(sql).fetchall()
  except sqlite3.Error as e:return [['error',str(e)]]
 def keys():return db('select f.revision,f.pending,substr(f.key,1,7),r.outcome from test_file_keys f left join results r on r.key=f.key')
 def snap():return dict(pid_exit=p.poll(),free=free(),tags=tags(),keys=keys(),runs=db('select revision,end_state from runs'),log=logpath.stat().st_size)
 def call(label,args,data=None,timeout=10):
  try:
   x=subprocess.run(cli+args,cwd=repo,env=env,input=data,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout);text=x.stdout+x.stderr;(out/label).write_text(text);return [x.returncode,text[:280]]
  except subprocess.TimeoutExpired:return [124,'timeout']
 def hook(label,event,arg):return call(label,['hook','claude-code',arg],json.dumps(dict(hook_event_name=event,source='startup',session_id='s',cwd=str(repo),tool_calls=[],tool_name='Bash',tool_input={'command':'true'})))
 subprocess.run(['git','init','-q',str(repo)],check=True)
 (repo/'.gitignore').write_text('node_modules\n');(repo/'node_modules').mkdir();(repo/'package.json').write_text('{}');(repo/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}})); edit('warm')
 for args in [['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed']]:subprocess.run(['git',*args],cwd=repo,check=True)
 p=subprocess.Popen(cli+['daemon','.'],cwd=repo,env=env,stdout=log,stderr=log,start_new_session=True)
 report=dict(name=name,pid=p.pid)
 try:
  time.sleep(.65);report['start']=call('start',['start']);warm=call('warm',['status',test.name,'--wait=15000','--json'],timeout=20)
  if warm[0]!=0 or 'warm' not in tags():report['fixture_error']=warm;return
  if act in ['post','session']:report['registration']=hook('registration','SessionStart','session-start')
  report['warm']=snap()
  if mode=='result':
   edit('held');
   if not until(lambda:'held' in tags(),10):report['fixture_error']='test did not start';return
  fill(filler)
  if mode=='result':gate.touch()
  else:edit('blocked')
  time.sleep(2);report['full']=snap();report['diagnostic']=call('full',['status','--notes']);call('ps-full',['ps','--json'])
  edit('latest');time.sleep(.4);report['blocked']=snap();filler.unlink();t=time.monotonic()
  if act=='edit':edit('later')
  if act=='post':report['action']=hook('action','PostToolUse','post-tool-use')
  if act=='session':report['action']=hook('action','SessionStart','session-start')
  if act=='status':report['action']=call('action',['status'])
  if act=='wait':report['action']=call('action',['status',test.name,'--wait=3500','--json'])
  if act=='run':report['action']=call('action',['run','--all','--wait','3500'])
  if act=='start':report['action']=call('action',['start'])
  def current():return any(r[-1]=='fail' for r in keys()) and ('later' if act=='edit' else 'latest') in tags()
  report['recovered']=until(current,max(.5,6-time.monotonic()+t));report['ms']=int((time.monotonic()-t)*1000);report['final']=snap();report['after']=call('after',['status','--notes']);call('ps-after',['ps','--json'])
  report['errors']=logpath.read_text(errors='replace')[-650:]
 finally:
  print('CASE',json.dumps(report),flush=True);(out/'result.json').write_text(json.dumps(report));filler.unlink(missing_ok=True);gate.touch();call('stop',['stop'],timeout=6)
  try:os.killpg(p.pid,signal.SIGKILL)
  except ProcessLookupError:pass
  p.wait();log.close();shutil.rmtree(home,ignore_errors=True)

for side in ['native','stable','250']:
 for mode in ['edit','result']:
  for act in (['none','edit','post','session','status','wait','run','start'] if side!='250' else ['none','post']):case(side,mode,act)

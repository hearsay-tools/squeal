import concurrent.futures,json,os,pathlib,shutil,sqlite3,subprocess,time,uuid,xml.etree.ElementTree as ET
REPO=pathlib.Path(__file__).resolve().parents[2]
OUT=REPO/'review-macos-list-evidence';OUT.mkdir(exist_ok=True)
ROWS=[]
def emit(kind,**fields):
 row=dict(kind=kind,**fields);ROWS.append(row);print(json.dumps(row),flush=True);(OUT/'rows.json').write_text(json.dumps(ROWS,indent=2))
class World:
 def __init__(self,leg,runner,trees,label):
  self.leg=leg;self.runner=runner;self.label=label;self.cli=REPO/'review-macos-list-bins'/f'{leg}-squeal';self.oracle=REPO/'review-macos-list-bins'/f'{leg}-oracle';self.out=OUT/f'{leg}-{label}';self.out.mkdir()
  self.top=pathlib.Path(os.environ['RUNNER_TEMP'])/f'review-macos-list-{leg}-{label}';self.top.mkdir(mode=0o700);home=self.top/'home';home.mkdir(mode=0o700);main=self.top/'repo';main.mkdir(mode=0o700)
  self.env={**os.environ,'HOME':str(home),'TMPDIR':str(home),'XDG_RUNTIME_DIR':str(home),'SQUEAL_RUNNER_HOST':str(REPO/'plugins/claude-code/dist/cli/squeal.mjs'),'CLAUDE_CODE_SESSION_ATTENDED':'1','SQUEAL_WAITER_TIMEOUT_MS':'50','GIT_NO_REPLACE_OBJECTS':'1','CI':'1'}
  self.node=os.environ['SQUEAL_NODE'];self.env['PATH']=str(pathlib.Path(self.node).parent)+':'+os.environ['PATH'];self.serial=0;self.roots=[main];self.sessions={};self.process=None;self.logs=[];self.last_status={}
  def git(root,*args):
   p=subprocess.run(['git','-c','user.name=Review','-c','user.email=review@example.invalid',*args],cwd=root,env=self.env,capture_output=True,text=True);assert p.returncode==0,(args,p.stderr);return p.stdout
  self.git=git;git(main,'init','-q')
  policy={'coverage':{'enabled':False},'complexity':{'enabled':False},'lint':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}
  if runner=='node':
   policy['nodeTest']=[{'name':'app','include':['*.test.mjs']}]
   policy['vitest']={'exclude':['**/*']}
  (main/'squeal.config.json').write_text(json.dumps(policy));(main/'.gitignore').write_text('node_modules/\n')
  (main/'package.json').write_text(json.dumps({'type':'module','private':True,'devDependencies':({'vitest':'5.0.3'} if runner=='vitest' else {})}))
  if runner=='vitest':(main/'vitest.config.mjs').write_text("export default {test:{include:['*.test.mjs'],globals:false,maxWorkers:1}};")
  (main/'active.test.mjs').write_text(self.source(0,0));(main/'quiet.test.mjs').write_text(self.quiet_source(0))
  for n in range(256):(main/f'dep{n}.mjs').write_text("export default 'good';\n")
  git(main,'add','.');git(main,'commit','-qm','fixture')
  for n in range(1,trees):
   root=self.top/f'peer{n}';git(main,'worktree','add','-q','--detach',str(root),'HEAD');self.roots.append(root)
  for n,root in enumerate(self.roots):
   if runner=='node':(root/'node_modules').mkdir()
   else:(root/'node_modules').symlink_to(REPO/'node_modules',target_is_directory=True)
   (root/'active.test.mjs').write_text(self.source(n,0));(root/'quiet.test.mjs').write_text(self.quiet_source(n));self.sessions[str(root)]='review-'+str(uuid.uuid4())
  if leg=='stable':self.env['SQUEAL_RUNNER_HOST']=str(REPO/'stable/plugins/claude-code/dist/cli/squeal.mjs')
  self.dbPath=main/'.git/squeal/store.sqlite';self.start()
 def source(self,index,n):
  frm='vitest' if self.runner=='vitest' else 'node:test'
  return f"import {{test}} from '{frm}';import assert from 'node:assert/strict';test('ROOT_{index}_active',async()=>{{const p='./'+['dep',{n}].join('')+'.mjs';const value=(await import(p)).default;assert.equal(value,'good','ROOT_{index}_break_{n}')}});\n"
 def quiet_source(self,index):
  frm='vitest' if self.runner=='vitest' else 'node:test';return f"import {{test}} from '{frm}';test('ROOT_{index}_quiet',()=>{{}});\n"
 def call(self,root,args,cli=None,timeout=60):
  prefix=cli if isinstance(cli,list) else [str(cli or self.cli)];began=time.monotonic()
  p=subprocess.run([str(x) for x in prefix+list(args)],cwd=root,env=self.env,text=True,capture_output=True,timeout=timeout)
  self.serial+=1;(self.out/f'call-{self.serial}.json').write_text(json.dumps(dict(args=[str(x) for x in prefix+list(args)],root=root.name,code=p.returncode,out=p.stdout,err=p.stderr,ms=(time.monotonic()-began)*1000),indent=2));return p
 def hook(self,root,event='post-tool-batch',session=None,marked=None):
  session=session or self.sessions[str(root)];hook_event={'session-start':'SessionStart','post-tool-batch':'PostToolBatch','pre-tool-use':'PreToolUse','stop':'Stop'}[event]
  payload={'cwd':str(root),'session_id':session,'hook_event_name':hook_event,'source':'startup'}
  if marked is not None:payload['tool_calls']=[{'tool_name':'Write' if marked else 'Read','tool_input':{'file_path':str(root/'dep0.mjs')}}]
  began=time.monotonic()
  command=([self.node,str(REPO/'stable/plugins/claude-code/dist'/(event+'.mjs'))] if self.leg=='stable' else [str(self.cli),'hook','claude-code',event])
  p=subprocess.run(command,cwd=root,env=self.env,input=json.dumps(payload),text=True,capture_output=True,timeout=12)
  rendered=p.stdout
  try:
   value=json.loads(p.stdout);rendered=value.get('hookSpecificOutput',{}).get('additionalContext',value.get('systemMessage',p.stdout))
  except ValueError:pass
  row=dict(text=rendered,raw_stdout=p.stdout,code=p.returncode,ms=(time.monotonic()-began)*1000,err=p.stderr,root=root.name,event=event)
  emit('hook',leg=self.leg,label=self.label,**row);return row
 def start(self,force_initial=True,resume_stopped=False):
  log=open(self.out/f'daemon-{len(self.logs)}.log','w');self.logs.append(log)
  self.process=subprocess.Popen([str(self.cli),'daemon','.'],cwd=self.roots[0],env=self.env,stdout=log,stderr=log)
  by=time.monotonic()+30
  while time.monotonic()<by:
   assert self.process.poll() is None,('DAEMON_START_EXIT',self.process.returncode)
   p=self.call(self.roots[0],['status','--json'],timeout=10)
   try:ready=json.loads(p.stdout).get('daemon',{}).get('state')=='alive'
   except ValueError:ready=False
   if ready:break
   time.sleep(.05)
  else:raise RuntimeError('DAEMON_NOT_ALIVE')
  for root in self.roots:
   if resume_stopped:
    p=self.call(root,['start']);assert p.returncode==0,('START_STOPPED_PEER',p.stdout,p.stderr)
   h=self.hook(root,'session-start');assert h['code']==0,('REGISTER',h)
   if force_initial:
    p=self.call(root,['run','--all','--wait','30000']);assert p.returncode in (0,1),('INITIAL_RUN',p.stdout,p.stderr)
  self.settle_all()
 def restart(self):
  if self.process is not None and self.process.poll() is None:self.process.terminate()
  if self.process is not None:
   try:self.process.wait(timeout=20)
   except subprocess.TimeoutExpired:self.process.kill();self.process.wait(timeout=5)
  self.start(force_initial=False)
 def change_test(self,root,n):(root/'active.test.mjs').write_text(self.source(self.roots.index(root),n))
 def write_dep(self,root,n,bad=False):(root/f'dep{n}.mjs').write_text("export default '"+('bad' if bad else 'good')+"';\n")
 def settle_all(self):
  for root in self.roots:
   p=self.call(root,['status','--wait','30000','active.test.mjs','quiet.test.mjs','--json'],timeout=40)
   try:j=json.loads(p.stdout)
   except ValueError:raise RuntimeError(('STATUS_NOT_JSON',p.returncode,p.stdout,p.stderr))
   assert p.returncode in (0,1) and j.get('selection',{}).get('result') in ('pass','fail'),('STATUS_UNSETTLED',p.returncode,j,p.stderr)
   self.last_status[str(root)]=j
 def plain(self,root):
  index=self.roots.index(root)
  if self.runner=='node':
   p=subprocess.run([self.node,'--test','--test-reporter=junit','active.test.mjs','quiet.test.mjs'],cwd=root,env=self.env,capture_output=True,text=True,timeout=30)
   try:xml=ET.fromstring(p.stdout)
   except ET.ParseError:raise RuntimeError(('PLAIN_NODE_REPORT',p.returncode,p.stdout,p.stderr))
   results={t.get('name'):('fail' if t.find('failure') is not None else 'pass') for t in xml.iter('testcase') if t.get('name','').startswith('ROOT_')}
  else:
   report=self.out/f'plain-{index}.json';report.unlink(missing_ok=True)
   p=subprocess.run([self.node,str(REPO/'node_modules/vitest/vitest.mjs'),'run','--reporter=json','--outputFile='+str(report),'--maxWorkers=1'],cwd=root,env=self.env,capture_output=True,text=True,timeout=40)
   assert report.exists(),('PLAIN_VITEST_REPORT',p.returncode,p.stdout,p.stderr)
   data=json.loads(report.read_text());results={a['fullName']:('pass' if a['status']=='passed' else 'fail') for f in data['testResults'] for a in f['assertionResults']}
  assert p.returncode in (0,1) and len(results)==2,('PLAIN_TEST_COUNT',results,p.stdout,p.stderr)
  expected={f'ROOT_{index}_active',f'ROOT_{index}_quiet'};assert set(results)==expected,('PLAIN_NAMES',results)
  return results
 def stamp(self):
  with sqlite3.connect('file:'+str(self.dbPath)+'?mode=ro',uri=True) as db:
   row=db.execute("SELECT value FROM meta WHERE key='dev.inventory.growth'").fetchone();return int(row[0]) if row else 0
 def full_oracle(self):
  copy=self.out/'oracle.sqlite';copy.unlink(missing_ok=True)
  with sqlite3.connect('file:'+str(self.dbPath)+'?mode=ro',uri=True) as src,sqlite3.connect(copy) as dst:src.backup(dst)
  p=subprocess.run([str(self.oracle),str(copy)],capture_output=True,text=True,timeout=20);assert p.returncode==0,('ORACLE_HELPER',p.stdout,p.stderr)
  data=json.loads(p.stdout);self.serial+=1;(self.out/f'oracle-{self.serial}.json').write_text(p.stdout)
  before={tuple(r[:2]):r for r in data['before']};after={tuple(r[:2]):r for r in data['after']};diff=[dict(before=before.get(k),after=after.get(k)) for k in before.keys()|after.keys() if before.get(k)!=after.get(k)]
  emit('oracle',leg=self.leg,label=self.label,rows=len(before),diff=diff)
  assert not diff,('FULL_RECLASSIFICATION_MISMATCH',diff)
 def check_all(self,label):
  self.settle_all();plain={str(root):self.plain(root) for root in self.roots};self.settle_all()
  with sqlite3.connect('file:'+str(self.dbPath)+'?mode=ro',uri=True) as db:
   ids={str(root):db.execute('SELECT id FROM worktrees WHERE root=?',(str(root.resolve()),)).fetchone()[0] for root in self.roots}
   for root in self.roots:
    expected=plain[str(root)];want='fail' if 'fail' in expected.values() else 'pass';got=self.last_status[str(root)]['selection']['result'];assert got==want,('STATUS_CONTRADICTS_PLAIN',root.name,want,got)
    rows=db.execute("SELECT c.full_name,s.outcome,s.validity FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.kind='test'",(ids[str(root)],)).fetchall()
    current={name:outcome for name,outcome,validity in rows if validity=='current'}
    for name,value in current.items():
     assert name in expected and value==expected[name],('CURRENT_CONTRADICTS_PLAIN',root.name,name,value,expected)
    assert set(current)==set(expected),('CURRENT_TEST_MISSING',root.name,rows,expected)
  self.full_oracle();emit('checked',leg=self.leg,label=self.label,step=label,trees=len(self.roots),plain=plain)
 def close(self):
  for root in self.roots:
   try:self.call(root,['stop'],timeout=20)
   except (OSError,subprocess.TimeoutExpired):pass
  if self.process is not None and self.process.poll() is None:
   self.process.terminate()
   try:self.process.wait(timeout=20)
   except subprocess.TimeoutExpired:self.process.kill();self.process.wait(timeout=5)
  for log in self.logs:log.close()

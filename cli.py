import os,sys,subprocess as sp, tempfile, sqlite3, hashlib, json, time
from pathlib import Path
exe=Path(sys.argv[1]).absolute();root=Path(tempfile.mkdtemp());a=root/'one';a.mkdir();b=root/'two';runner=Path.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'
env=dict(PI_SESSION_ID='first',PATH=os.environ['PATH'],HOME=str(root),TMPDIR=str(root),XDG_RUNTIME_DIR=str(root),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(runner))
def git(d,*cmd):sp.run(['git','-c','user.name=t','-c','user.email=t@example.org',*cmd],cwd=d,env=env,check=True)
def call(d,*cmd):
 c=sp.run([exe,*cmd],cwd=d,env=env,timeout=35,text=True,capture_output=True)
 print('CMD',d.name,*cmd,c.returncode,(c.stdout+c.stderr).strip()[:3000],flush=True)
 return c.returncode
action=sys.argv[2]; mode='both' if action in ['both','edit'] else 'check';print('CASE',mode);cases=[mode]
def name(k):return '../outside/z.mjs' if mode=='outside' else 'maybe/z.mjs'
def put(p,text="export default 1;"):
 p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
def test(k,ask):
 return f'''import test from 'node:test';import fs from 'node:fs';
 const n={json.dumps(name(k))};
 test('test',async()=>{{
 if({str(ask).lower()}) {{ await eval('imp'+'ort("./'+n+'")').catch(()=>0); return; }}
 fs.appendFileSync('../'+process.cwd().split('/').pop()+'.ran',n+'\\n');
 if((await import("./prior.mjs")).default==2 || !fs.existsSync(n))throw Error('missing '+n);
 }});'''
if action in ['both','edit']: 
 original=test
 def test(k,ask):return original(k,ask).replace('(await import("./prior.mjs")).default==2 || ','')
git(a,'init','-q');put(a/'squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'nodeTest':[{'name':'app','include':['*.test.mjs']}]}));put(a/'.gitignore','node_modules/\ncache/\nignored/\n');
put(a/'prior.mjs')
for k in cases:put(a/(k+'.test.mjs'),test(k,False))
if mode=='both':put(a/'ok.test.mjs',"import test from 'node:test';test('optional',async()=>{await import('./maybe/z.mjs').catch(()=>0)});")
put(a/name(mode));git(a,'add','.');git(a,'commit','-qm','tests');git(a,'worktree','add','--detach','-q',str(b))
if action=='both':(b/name(mode)).unlink();git(b,'commit','-qam','delete')
ds=[b,a]
if mode=='pair':
 c=root/'three';git(a,'worktree','add','--detach','-q',str(c));ds.append(c)
for d in ds: (d/'node_modules').mkdir();put(d/'cache/existing/seed');put(d/'deleted/seed')
def wait(d,k):return call(d,'status','--wait','15000',k+'.test.mjs')
def query(sql,*p):
 with sqlite3.connect('file:'+str(a/'.git/squeal/store.sqlite')+'?mode=ro',uri=True) as db:return db.execute(sql,p).fetchall()
def state(k):return query('select key,pending from test_file_keys where worktree_id=? and path=?',hashlib.sha256(str(b).encode()).hexdigest()[:16],k+'.test.mjs')
def ran(k):return (root/'two.ran').read_text().splitlines().count(name(k)) if (root/'two.ran').exists() else 0
def hook(session,ev):
 c=sp.run([exe,'hook','claude-code',ev],cwd=b,env=dict(env,CLAUDE_CODE_SESSION_ATTENDED='1',SQUEAL_WAITER_TIMEOUT_MS='50'),input=json.dumps(dict(cwd=str(b),session_id=session,hook_event_name={'session-start':'SessionStart','post-tool-batch':'PostToolBatch'}[ev],source='startup')),timeout=25,capture_output=True,text=True)
 print('HOOK',session,ev,c.returncode,(c.stdout+c.stderr)[:2000])
def listed():print('ROWS',query('select t.path,t.closure_paths, t.updated_by=? as mine,w.key=k.key,w.list_updated_by=t.updated_by and w.list_updated_at=t.updated_at from test_files t left join test_file_list_walks w using(project,path) left join test_file_keys k on k.worktree_id=t.updated_by and k.path=t.path and k.project=t.project', hashlib.sha256(str(b).encode()).hexdigest()[:16]))
def ask(session):
 print('ASK',session);listed();wait(b,mode);call(b,'status',name(mode));call(b,'status','--wait','5000',name(mode));call(b,'run','tests',name(mode),'--wait','5000');call(b,'impact',name(mode));call(b,'why','[app] both.test.mjs > test');hook(session,'post-tool-batch');listed()
def divergent():
 def who(d):return d.name+'.mjs'
 def write(d,added):
  setup='if(false)await import("./'+who(d)+'");'
  if added:setup+="await eval('imp'+'ort(\"./new-"+d.name+".mjs\")');"
  put(d/'check.test.mjs',"import test from 'node:test';test('"+d.name+"',async()=>{"+setup+"});")
 def sample(stage):
  print('SAMPLE',action,stage);listed()
  for d in ds:
   for path in ['one.mjs','two.mjs','new-one.mjs','new-two.mjs']:
    for args in [['status','--wait','5000',path],['impact',path]]:
     c=sp.run([exe,*args],cwd=d,env=env,timeout=10,capture_output=True,text=True);text=c.stdout+c.stderr
     print('VIEW',action,stage,d.name,path,args[0],c.returncode,'check.test.mjs' in text,text[:155].replace('\n',' '))
 if action=='right':ds.reverse()
 for d in ds:
  put(d/who(d));put(d/('new-'+who(d)));write(d,False);call(d,'start');wait(d,'check')
 sample('before')
 for d in ds:
  write(d,True);wait(d,'check');time.sleep(.65);print('NEWS',query("select value from meta where key like 'observed.%'"));sample(d.name)
 for d in ds:
  call(d,'stop');call(d,'start');wait(d,'check');sample('again-'+d.name)
try:
 if action in ['left','right']:divergent();sys.exit(0)
 print('ACTION' ,action)
 if action not in ['both','edit']:
  put(a/name(mode),'export default 1;');put(b/name(mode),'export default 1;');put(a/'extra/y.mjs')
 for d in ds:
  assert call(d,'start')==0
  wait(d,mode)
  if mode=='both':wait(d,'ok')
 for session in ['first','second']:hook(session,'session-start')
 k=mode;file=k+'.test.mjs';dest=b/name(k);n=ran(k)
 if action=='edit':dest.unlink();put(b/file,test(k,False)+'\n// here\n');wait(b,'ok');wait(b,k)
 print('INITIAL',query("select value from meta where key like 'observed.%'"),state(k));listed()
 if action in ['both','edit']:
  put(a/file,test(k,True));wait(a,k);time.sleep(1.2)
  print('NEWS',query("select value from meta where key like 'observed.%'"),state(k));ask('first');call(b,'stop');call(a,'stop');call(b,'start');ask('second')
 else:
  from concurrent.futures import ThreadPoolExecutor
  gate=root/'hold';put(gate);put(a/file,test(k,True).replace('maybe/z.mjs','extra/y.mjs'))
  with ThreadPoolExecutor(5) as pool:
   owner=pool.submit(wait,a,k);end=time.monotonic()+7
   while not (root/'arrived').exists() and time.monotonic()<end:time.sleep(.005)
   print('ATGATE', (root/'arrived').exists(),state(k));db=sqlite3.connect(a/'.git/squeal/store.sqlite',timeout=2);db.execute('BEGIN IMMEDIATE')
   if action=='prior':put(b/'prior.mjs','export default 2;')
   gate.unlink();time.sleep(.12)
   if action=='during':put(b/'prior.mjs','export default 2;')
   print('LOCKED',action,'kept',(root/'kept').exists(),state(k));waiter=pool.submit(wait,b,k);status=pool.submit(call,b,'status',file);plain=pool.submit(call,b,'status');tool=pool.submit(hook,'first','post-tool-batch')
   time.sleep(.45);print('UNLOCK',action,state(k));db.rollback();db.close();print('REPLIES',action,waiter.result(),status.result(),plain.result(),tool.result(),owner.result())
  print('AFTER LOCK');wait(b,k);hook('second','post-tool-batch')
 print('FINAL',action,ran(k)-n,state(k))
finally:
 for d in ds:call(d,'stop')

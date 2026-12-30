import os,sys,subprocess as sp, tempfile, sqlite3, hashlib, json, time
from pathlib import Path
exe=Path(sys.argv[1]).absolute();root=Path(tempfile.mkdtemp());a=root/'one';a.mkdir();b=root/'two';runner=Path.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'
env=dict(PATH=os.environ['PATH'],HOME=str(root),TMPDIR=str(root),XDG_RUNTIME_DIR=str(root),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(runner))
def git(d,*cmd):sp.run(['git','-c','user.name=t','-c','user.email=t@example.org',*cmd],cwd=d,env=env,check=True)
def call(d,*cmd):
 c=sp.run([exe,*cmd],cwd=d,env=env,timeout=35,text=True,capture_output=True)
 print('CMD',d.name,*cmd,c.returncode,(c.stdout+c.stderr).strip()[-320:],flush=True)
 return c.returncode
cases=['plain','rename','ignore','hidden','case','deleted','link','before','branch','restart']
def name(k):return { 'case':'Case/Name.mjs','hidden':'cache/existing/x.mjs','ignore':'ignored/new/x.mjs','plain':'plain.mjs' }.get(k,k+'/x.mjs')
def put(p,text="export default 1;"):
 p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
def test(k,ask):
 return f'''import test from 'node:test';import fs from 'node:fs';
 const n={json.dumps(name(k))};
 test('test',async()=>{{
 if({str(ask).lower()}) {{ await eval('imp'+'ort("./'+n+'")').catch(()=>0); return; }}
 fs.appendFileSync('../'+process.cwd().split('/').pop()+'.ran',n+'\\n');
 if(fs.existsSync(n))throw Error('appeared '+n);
 }});'''
git(a,'init','-q');put(a/'squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'nodeTest':[{'name':'app','include':['*.test.mjs']}]}));put(a/'.gitignore','node_modules/\ncache/\nignored/\n');
for k in cases:put(a/(k+'.test.mjs'),test(k,False))
git(a,'add','.');git(a,'commit','-qm','tests');git(a,'worktree','add','--detach','-q',str(b))
for d in [a,b]: (d/'node_modules').mkdir();put(d/'cache/existing/seed');put(d/'deleted/seed')
put(b/'Case/name.mjs');put(b/'target/x.mjs');put(b/name('branch'));git(b,'add',name('branch'));git(b,'commit','-qm','added');git(b,'branch','added');git(b,'checkout','-q','--detach','HEAD~');
def wait(d,k):return call(d,'status','--wait','15000',k+'.test.mjs')
def query(sql,*p):
 with sqlite3.connect('file:'+str(a/'.git/squeal/store.sqlite')+'?mode=ro',uri=True) as db:return db.execute(sql,p).fetchall()
def state(k):return query('select key,pending from test_file_keys where worktree_id=? and path=?',hashlib.sha256(str(b).encode()).hexdigest()[:16],k+'.test.mjs')
def ran(k):return (root/'two.ran').read_text().splitlines().count(name(k)) if (root/'two.ran').exists() else 0
try:
 for d in [b,a]:
  assert call(d,'start')==0
  assert call(d,'status','--wait','15000',*[k+'.test.mjs' for k in cases])==0
 print('INITIAL',query("select substr(value,1,1600) from meta where key='observed.app'"))
 for k in cases:
  old=state(k);n=ran(k);dest=b/name(k)
  if k=='before':put(dest)
  if k=='deleted':(b/'deleted/seed').unlink();(b/'deleted').rmdir()
  file=k+'.test.mjs';put(a/file,test(k,True));rc=wait(a,k)
  observed=query("select value from meta where key='observed.app'");print('NEWS',k,name(k) in str(observed),rc,flush=True)
  if k=='restart':call(b,'stop');call(a,'stop');call(b,'start');wait(b,k)
  if k=='rename':put(root/'aside/x.mjs');(root/'aside').rename(b/k)
  elif k=='link':(b/k).symlink_to('target')
  elif k=='branch':git(b,'checkout','-q','added')
  elif k!='before':put(dest)
  rc=wait(b,k);now=state(k);print('VERDICT',k,'rc',rc,'ran',ran(k)-n,'old',old,'new',now,flush=True)
 print('OBSERVED',query("select value from meta where key='observed.app'"))
finally:
 for d in [b,a]:call(d,'stop')

import os,sys,subprocess as sp, tempfile, sqlite3, hashlib, json, time
from pathlib import Path
exe=Path(sys.argv[1]).absolute();root=Path(tempfile.mkdtemp());a=root/'one';a.mkdir();b=root/'two';runner=Path.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'
env=dict(PATH=os.environ['PATH'],HOME=str(root),TMPDIR=str(root),XDG_RUNTIME_DIR=str(root),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(runner))
def git(d,*cmd):sp.run(['git','-c','user.name=t','-c','user.email=t@example.org',*cmd],cwd=d,env=env,check=True)
def call(d,*cmd):
 c=sp.run([exe,*cmd],cwd=d,env=env,timeout=35,text=True,capture_output=True)
 print('CMD',d.name,*cmd,c.returncode,(c.stdout+c.stderr).strip()[-850:],flush=True)
 return c.returncode
mode=sys.argv[2];print('CASE',mode);cases=[mode]
def name(k):return '../outside/z.mjs' if mode=='outside' else 'maybe/z.mjs'
def put(p,text="export default 1;"):
 p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
def test(k,ask):
 return f'''import test from 'node:test';import fs from 'node:fs';
 const n={json.dumps(name(k))};
 test('test',async()=>{{
 if({str(ask).lower()}) {{ await eval('imp'+'ort("./'+n+'")').catch(()=>0); return; }}
 fs.appendFileSync('../'+process.cwd().split('/').pop()+'.ran',n+'\\n');
 if(!fs.existsSync(n))throw Error('missing '+n);
 }});'''
git(a,'init','-q');put(a/'squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'nodeTest':[{'name':'app','include':['*.test.mjs']}]}));put(a/'.gitignore','node_modules/\ncache/\nignored/\n');
put(a/'prior.mjs')
for k in cases:put(a/(k+'.test.mjs'),test(k,False))
if mode=='both':put(a/'ok.test.mjs',"import test from 'node:test';test('optional',async()=>{await import('./maybe/z.mjs').catch(()=>0)});")
put(a/name(mode));git(a,'add','.');git(a,'commit','-qm','tests');git(a,'worktree','add','--detach','-q',str(b))
(b/name(mode)).unlink();git(b,'commit','-qam','delete');ds=[b,a]
if mode=='pair':
 c=root/'three';git(a,'worktree','add','--detach','-q',str(c));ds.append(c)
for d in ds: (d/'node_modules').mkdir();put(d/'cache/existing/seed');put(d/'deleted/seed')
def wait(d,k):return call(d,'status','--wait','15000',k+'.test.mjs')
def query(sql,*p):
 with sqlite3.connect('file:'+str(a/'.git/squeal/store.sqlite')+'?mode=ro',uri=True) as db:return db.execute(sql,p).fetchall()
def state(k):return query('select key,pending from test_file_keys where worktree_id=? and path=?',hashlib.sha256(str(b).encode()).hexdigest()[:16],k+'.test.mjs')
def ran(k):return (root/'two.ran').read_text().splitlines().count(name(k)) if (root/'two.ran').exists() else 0
try:
 for d in ds:
  assert call(d,'start')==0
  wait(d,mode)
  if mode=='both':wait(d,'ok')
 k=mode;file=k+'.test.mjs';dest=b/name(k);n=ran(k)
 print('INITIAL',query("select substr(value,1,1600) from meta where key like 'observed.%'"),state(k))
 if mode=='pair':
  put(c/file,test(k,True).replace('maybe/z.mjs','other/t.mjs'))
 put(a/file,test(k,True))
 if mode=='prior':put(b/'prior.mjs','export default 2;')
 wait(a,k)
 if mode=='pair':wait(c,k)
 time.sleep(1.2)
 print('NEWS',k,query("select value from meta where key like 'observed.%'"),state(k))
 print('EXACT',query("select substr(value,1,800) from meta where key like 'dev.ledger.%.exact'"))
 print('FAILURE CHECK',wait(b,k));print('PRE-RESTART')
 if mode in ['both','select']:
  call(b,'status',name(k));call(b,'status','--wait','5000',name(k));call(b,'run','tests',name(k),'--wait','5000');print('RESTART');call(b,'stop');call(a,'stop');call(b,'start');wait(b,k);call(b,'status','--wait','5000',name(k));call(b,'run','tests',name(k),'--wait','5000')
 elif mode=='pair':put(b/'other/t.mjs')
 elif mode=='outside':put(dest)
 rc=wait(b,k);print('VERDICT',k,'rc',rc,'ran',ran(k)-n,'new',state(k))
finally:
 for d in ds:call(d,'stop')

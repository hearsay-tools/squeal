import os,subprocess as sp,threading,concurrent.futures as cf,time,json,tempfile,sys,random,shutil,traceback
from pathlib import Path
base=Path.cwd();sq=base/'rust/target/debug/squeal';seed=1362032
mutant='mutant' in sys.argv
scenarios=['dep','self','config','global','package','lock','declared','optional','folder','shadow','new','deleted','project','group','head','switch','merge','rebase','source','mixed','directory','glob','linked','dot','neighbour','repeat','dep','declared','folder','optional','global','self','package','config','fail','new','dot','project','group','merge','switch','repeat','mixed','dep','optional','declared','folder','lock']
def test(job):
 i,kind,case=job;rand=random.Random(seed+i);py=kind=='py';vi=kind=='vitest';x='test_x.py' if py else 'x.test.mjs';dep='dep.py' if py else 'dep.mjs';h=Path(tempfile.mkdtemp());r=h/'repo';r.mkdir();lock=threading.Lock()
 env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),SQUEAL_RUNNER_HOST=str(h/'slow.mjs'))
 def call(*args,root=r,wait=32):return sp.run(args,cwd=root,env=env,timeout=wait,capture_output=True,text=True)
 def git(*args):return call('git','-c','user.name=T','-c','user.email=t@example.org',*args).check_returncode()
 def put(n,b):
  t=h/'atomic';t.write_text(b);t.replace(r/n)
 def log(*a):print(i,kind,case,*a,flush=True)
 # The external JS runner is the committed bundle. Hold just the second project's next list request.
 (h/'slow.mjs').write_text('''import fs from 'node:fs';let other=false,emit=process.stdin.emit;
process.stdin.emit=function(event,...args){if(event==='data'){
 let s=String(args[0]);if(s.includes('"other"'))other=true;
 if(other && fs.existsSync('../armed') && (fs.existsSync('../entered')||fs.existsSync('../py')) && !fs.existsSync('../blocked') && (s.includes('"testFiles"')||s.includes('"environment"')||s.includes('"invalidate"'))){
 fs.writeFileSync('../blocked','1');Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,3200);fs.writeFileSync('../resumed','1');}}
 return emit.call(this,event,...args)};await import('''+json.dumps(str(base/'plugins/claude-code/dist/cli/squeal.mjs'))+');')
 git('init','-q','-b','primary');put('.gitignore','node_modules/\n.venv/\n__pycache__/\n.pytest_cache/\n');(r/'node_modules').mkdir();(r/'items').mkdir();put('items/one','1');put('declared','ok');put('package.json','{"type":"module","flag":true}');put(dep,'ok=True\n' if py else 'export const ok=true;');put('z.spec.mjs',"import test from 'node:test';test('z',()=>{});")
 cfg={'coverage':{'enabled':False},'lint':{'enabled':False},'inputs':{x:['declared','items/*']},'nodeTest':[{'name':'other','include':['*.spec.mjs']}]}
 if py:
  (h/'py').touch();cfg['pytest']=[dict(name='py',include=['test_*.py'],python='.venv/bin/python')];sp.run(['uv','venv','-q',str(r/'.venv')],check=True);sp.run(['uv','pip','install','-q','--python',str(r/'.venv/bin/python'),'pytest'],check=True)
  text='from pathlib import Path\nimport dep\ndef test_it():\n    assert dep.ok and Path("declared").read_text()=="ok" and not Path("optional").exists() and len(list(Path("items").iterdir()))==1\n';wide='def test_ok(): assert True\n'
  edit=text+'# edited\n';fresh=['.venv/bin/python','-m','pytest','-q']
 else:
  if vi:
   for n in ('vitest','@vitest'):(r/'node_modules'/n).symlink_to((base/'node_modules'/n).resolve())
   put('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],globalSetup:['./global.mjs']}};");put('global.mjs','export default function setup(){}');(r/'shadow').mkdir();put('shadow/index.js','export default true;');intro="import {test} from 'vitest';import shade from './shadow';";fresh=['node',str(base/'node_modules/vitest/vitest.mjs'),'run']
  else:
   cfg['nodeTest'].insert(0,dict(name='app',include=['*.test.mjs']));intro="import test from 'node:test';const shade=true;";fresh=['node','--test']
  wide=intro+"test('wide',()=>{});";text=intro+"import fs from 'node:fs';import{ok}from'./dep.mjs';test('x',()=>{if(!shade||!ok||!JSON.parse(fs.readFileSync('package.json')).flag||fs.readFileSync('declared','utf8')!='ok'||fs.existsSync('optional')||fs.readdirSync('items').length!==1)throw Error('broken')});"
  edit=text+"if(!fs.existsSync('../compare')){fs.writeFileSync('../entered','1');await new Promise(r=>setTimeout(r,140))}"
 if case=='fail':edit+= '\ndef test_red(): assert False\n' if py else "test('red',()=>{throw Error('red')});"
 put(x,text);put('squeal.config.json',json.dumps(cfg));(r/'alias').symlink_to(x)
 for j in range(206):put(('test_wide%d.py' if py else 'wide%d.test.mjs')%j,wide)
 git('add','.');git('commit','-qm','before');broken='ok=False\n' if py else 'export const ok=false;'
 if case in ('switch','merge','rebase'):
  git('switch','-qc','otherbranch');put(dep,broken);git('add',dep);git('commit','-qm','break');git('switch','-q','primary')
 names={'source':[dep],'directory':['.'],'glob':['*.test.mjs'],'mixed':[x,dep],'linked':['alias'],'neighbour':['wide3.test.mjs'],'dot':['./'+x],'repeat':[x,x]}.get(case,[x]);
 def move():
  with lock:
   if case=='dep':put(dep,broken)
   if case=='self':put(x,edit+('\ndef test_no(): assert False\n' if py else "test('no',()=>{throw Error('no')});"))
   if case=='global':put('global.mjs',"export default function setup(){throw Error('setup')}")
   if case=='config':put('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],setupFiles:['./bad.mjs']}};");
   if case=='lock':put('pnpm-lock.yaml',"lockfileVersion: '9.0'\n")
   if case=='package':put('package.json','{"type":"module","flag":false}')
   if case=='declared':put('declared','bad')
   if case=='optional':put('optional','yes')
   if case=='folder':put('items/two','2')
   if case=='shadow':put('shadow.js','export default false;')
   if case=='new':put('new.test.mjs',wide)
   if case=='deleted':(r/x).rename(h/'gone')
   if case=='project':cfg['nodeTest'].append(dict(name='also',include=[x]));put('squeal.config.json',json.dumps(cfg))
   if case=='group':cfg['checks']=[{'name':'browser','runner':'vitest' if vi else 'node-test','at':'manual'}];put('squeal.config.json',json.dumps(cfg))
   if case=='head':git('commit','--allow-empty','-qm','head')
   if case=='switch':git('switch','-q','otherbranch')
   if case=='merge':git('merge','--ff-only','otherbranch')
   if case=='rebase':git('add',x);git('commit','-qm','edited');git('rebase','otherbranch')
   (h/'changed').touch()
 def ask(w):
  c=call(sq,'status','--json',*(['--wait=5600'] if w else []),*names)
  with lock:
   moved=(h/'changed').exists();slow=(h/'blocked').exists() and not (h/'resumed').exists();v=json.loads(c.stdout);s=v['selection'];partial=s.get('othersListed')==False
   current=[f for f in s['testFiles'] if f.get('state')=='current'];o=h/('snap'+str(w))/'r'
   if current or c.returncode==0:
    shutil.copytree(r,o,symlinks=True,ignore=shutil.ignore_patterns('.git','.venv','__pycache__','.pytest_cache'));(o.parent/'compare').touch()
    if py:(o/'.venv').symlink_to(r/'.venv')
  assert c.returncode==s['code'] and s==v['wait' if w else 'named'],(c.returncode,s)
  assert not partial or ('still lists the other' in c.stderr and all(p['kind']=='test-file' for p in s['paths'])),s
  if partial and (i<6 or i>=900):log('SAMPLE',c.stderr[:500],v.get('testFileCounts'),v.get('testFilesListed'))
  if c.returncode==0:assert current,s
  mismatch=0
  for f in current:
   check=call(*fresh,f['path'],root=o);passed=check.returncode==0
   if passed != (f.get('verdict')=='pass'):
    mismatch+=1;log('MISMATCH',w,c.returncode,partial,moved,s.get('reason'),f,check.returncode,(check.stdout+check.stderr)[-450:])
  return [c.returncode,int(partial),len(current),mismatch,int(moved),int(slow)]
 try:
  c=call(sq,'start');assert c.returncode==0,c
  c=call(sq,'status','--wait=18000',x);assert c.returncode==0,c
  c=call(sq,'stop');assert c.returncode==0,c
  put(x,edit);(h/'armed').touch();c=call(sq,'start');assert c.returncode==0,c
  end=time.monotonic()+9
  while not (h/'blocked').exists() and time.monotonic()<end:time.sleep(.01)
  if not (h/'blocked').exists():log('NO DELAY',call(sq,'status').stdout[:230])
  delay=rand.choice([-.03,-.01,.001,.005,.01,.03,.18,.85,3.55]);
  if mutant:delay=0;(h/'inject').touch()
  if delay<=0:move()
  with cf.ThreadPoolExecutor(2) as pool:
   jobs=[pool.submit(ask,w) for w in [0,1]]
   if delay>0:time.sleep(delay);move()
   data=[job.result() for job in jobs]
  log('RESULT',delay,data);return data
 finally:call(sq,'stop')
def safe(job):
 try:return test(job)
 except Exception:
  print('ERROR',job,traceback.format_exc()[-1200:],flush=True);return []
jobs=[]
for j,k in enumerate(scenarios):
 for kind in ('node','vitest'):
  if kind=='node' and k in ('global','config','shadow'):k2='dep'
  else:k2=k
  jobs.append((len(jobs),kind,k2))
for k in ['dep','self','folder','declared','optional','dot','dep','folder','declared','fail','head','new']:jobs.append((len(jobs),'py',k))
if 'pilot' in sys.argv:jobs=[(1001,'node','dot'),(1002,'vitest','repeat'),(1003,'py','dot')]
if mutant:jobs=[(900,'node','fault')]
with cf.ThreadPoolExecutor(3) as pool:out=list(pool.map(safe,jobs))
print('TOTAL',len(jobs),sum(bool(x) for x in out),'partial current mismatch moved slow',[sum(a[z] for pair in out for a in pair) for z in range(1,6)])
assert all(out)
assert bool(sum(a[3] for pair in out for a in pair))==mutant

import os,json,subprocess as sp,sqlite3,time,hashlib,signal,sys,uuid,traceback
from pathlib import Path as P
R=P.cwd(); out=R/'out'; out.mkdir(exist_ok=True); log=open(out/'events','w',buffering=1)
def note(*a):print(time.time_ns()//1000,*a,file=log,flush=True); print(*a,flush=True)
home=P('/tmp/p1153'+sys.argv[1]);home.mkdir(mode=0o700);repo=home/'r';repo.mkdir(); works=[home/f'w{i}' for i in range(10)];sessions=[str(uuid.uuid4()) for w in works]
env=dict(HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),PATH=os.environ['PATH'],LANG='C.UTF-8',GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1')
cmd=R/'rust/target/release/squeal'; target='x.test.mjs'; trace=P('/tmp/trace1153');trace.write_text('')
def git(*args):sp.run(['git',*args],cwd=repo,env=env,check=True)
git('init','-q');(repo/'.gitignore').write_text('node_modules\n');(repo/'package.json').write_text('{"type":"module"}');(repo/'squeal.config.json').write_text(json.dumps({'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}));(repo/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['*.test.mjs']}};")
for j in range(28): (repo/f'm{j}.mjs').write_text(f'export default {j};')
for j in range(10): (repo/f'm{28+j}.mjs').write_text(f"import fs from 'node:fs';export default Number(fs.readFileSync('d{4+j}.txt','utf8'))+16;")
for j in range(14): (repo/f'd{j}.txt').write_text(str(j))
for i in range(2499):
 (repo/f'u{i}.test.mjs').write_text("import {test} from 'vitest'; test('known',()=>{});\n"+''.join(f"import './m{(i+j)%16}.mjs';\n" for j in range(8)))
(repo/target).write_text("import {test,expect} from 'vitest';import fs from 'node:fs';test('target',()=>{});\n")
(repo/'helper.mjs').write_text('export const answer = 0;\n')
(repo/target).write_text((repo/target).read_text()+"import {answer} from './helper.mjs';test('indirect',()=>expect(Number.isFinite(answer)).toBe(true));\n")
ver=json.loads((R/'node_modules/vitest/package.json').read_text())['version']
pkgs={f'p{j}':'1.0.0' for j in range(180)}|{'vitest':ver}
lock=f"lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      vitest:\n        specifier: {ver}\n        version: {ver}\npackages:\n"+''.join(f'  {k}@{v}:\n    resolution: {{integrity: sha512-YQ==}}\n' for k,v in pkgs.items())+'snapshots:\n'+''.join(f'  {k}@{v}: {{}}\n' for k,v in pkgs.items())
(repo/'pnpm-lock.yaml').write_text(lock)
git('add','.');git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed')
for w in works:
 git('worktree','add','-q','--detach',str(w),'HEAD');(w/'node_modules').mkdir();(w/'node_modules/vitest').symlink_to((R/'node_modules/vitest').resolve())
 store=w/'node_modules/.pnpm';store.mkdir()
 for k,v in pkgs.items():
  folder=store/f'{k}@{v}/node_modules/{k}';folder.parent.mkdir(parents=True)
  if k=='vitest':folder.symlink_to((R/'node_modules/vitest').resolve())
  else:folder.mkdir()
 (w/'node_modules/.modules.yaml').write_text(json.dumps(dict(nodeLinker='isolated',virtualStoreDir='.pnpm')))
 (store/'lock.yaml').write_text(lock)
ids=[hashlib.sha256(str(w).encode()).hexdigest()[:16] for w in works];note('ids',*ids)
def call(i,*args,data=None):
 x=sp.run([cmd,*args],cwd=works[i],env=env,input=data,stdout=sp.PIPE,stderr=sp.PIPE,timeout=45); note('call',i,args,x.returncode,x.stderr[:300],x.stdout[:120]);return x.returncode
def hook(i,start):
 verb='SessionStart' if start else 'PostToolBatch';data=dict(cwd=str(works[i]),session_id=sessions[i],hook_event_name=verb,source='startup',tool_calls=[dict(tool_name='Read',tool_use_id=str(uuid.uuid4()),tool_input=dict(file_path=str(works[i]/target)))])
 return call(i,'hook','claude-code','session-start' if start else 'post-tool-batch',data=json.dumps(data).encode())
logd=open(out/'daemon','wb');p=sp.Popen([cmd,'daemon','.'],cwd=works[0],env=env,stdout=logd,stderr=logd,start_new_session=True)
def quiet(t,limit,minimum=0):
 start=time.monotonic();end=start+limit;prev=trace.stat().st_size;last=start
 while time.monotonic()<end:
  time.sleep(.25);v=trace.stat().st_size
  if v!=prev:last=time.monotonic();prev=v
  if time.monotonic()-last>t and time.monotonic()-start>=minimum:break
 assert p.poll() is None
 note('quiet',prev,round(time.monotonic()-start,1))
def stats():
 rows=db.execute('select worktree_id,count(*),count(key) from test_file_keys group by worktree_id').fetchall();note('census',[(ids.index(k),n,b) for k,n,b in rows]);return sum(r[2] for r in rows)
def runs():
 rows=db.execute('select worktree_id,started_at,ended_at,end_state,json_array_length(test_files) from runs order by rowid').fetchall();return [(ids.index(k),s,f,e,n) for k,s,f,e,n in rows]
def cpu():
 hz=os.sysconf('SC_CLK_TCK'); roots={};other={}
 for path in P('/proc').glob('[0-9]*'):
  try:
   args=(path/'cmdline').read_bytes().split(b'\0'); stat=(path/'stat').read_text().rsplit(')',1)[1].split()
   is_root=(b'--serve-live-inherited' in args or b'daemon' in args or b'store-process' in args) and any(b'squeal' in a for a in args)
   if is_root and (str(home).encode() in (path/'environ').read_bytes() or int(path.name)==p.pid):
    roots[path.name]=[int(i)/hz for i in stat[11:15]]
   elif int(stat[3])==p.pid:
    other[path.name]=sum(map(int,stat[11:15]))/hz
  except OSError:pass
 assert str(p.pid) in roots,roots
 note('cpu',json.dumps([roots,other]))
def phase(s,i):
 if s in ['growth','end']:cpu()
 note('phase',s,i)
try:
 phase('warm',-1);time.sleep(1)
 for i in range(10):
  hook(i,True);time.sleep(.8 if i else 2)
 db=sqlite3.connect('file:'+str(repo/'.git/squeal/store.sqlite')+'?mode=ro',uri=True,timeout=10,isolation_level=None)
 for j in range(3):
  quiet(5,70,6)
  if stats()==25000:break
  for i in range(10):
   if db.execute('select count(key) from test_file_keys where worktree_id=?',(ids[i],)).fetchone()[0]<2500:call(i,'start')
 assert stats()==25000
 phase('pre',0);call(0,'status',target,'--wait=15000','--json');quiet(4,22,6);stats();note('runs',runs())
 phase('hook',0);hook(0,False);quiet(3,10,3)
 phase('snapshot',0);call(0,'status','--json');quiet(3,10,3)
 phase('wait',0);call(0,'status',target,'--wait=15000','--json');quiet(3,10,3)
 phase('idle',-1);quiet(2,38,34)
 for kind,count in [('comment',2),('static',6),('read',4),('growth',10)]:
  for n in range(count):
   i=n%2;f=works[i]/target
   text={'growth':'','comment':f'// byte {n}', 'static':f"import n{n} from './m{16+n}.mjs';test('growth{n}',()=>expect(n{n}).toBe({16+n}));", 'read':f"test('new-read{n}',()=>expect(fs.readFileSync('d{n}.txt','utf8')).toBe('{n}'));"}[kind]
   if kind=='growth':
    f=works[i]/'helper.mjs';text=''.join(f"import g{x} from './m{28+x}.mjs';\n" for x in range(i,n+1,2))+'export const answer = '+'+'.join(f'g{x}' for x in range(i,n+1,2))+';'
   else:text=f.read_text()+text
   before=len(runs());phase(kind,i);f.write_text(text+'\n');quiet(4,35,8);stats();note('finished',runs()[before:]);
 phase('end',-1);note('all',runs());db.close()
except Exception:
 traceback.print_exc(file=log);raise
finally:
 try:
  for i in reversed(range(10)):call(i,'stop','--until-start')
 finally:
  try:os.killpg(p.pid,signal.SIGKILL)
  except ProcessLookupError:pass
  p.wait();logd.close();print((out/'daemon').read_text(errors='replace')[-1200:]);log.close()

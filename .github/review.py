import json, tempfile, time, subprocess as sp, threading, os, sys, sqlite3, contextlib, traceback
from pathlib import Path
ws=Path.cwd()
tmp=Path(os.environ['TMPDIR'])
base=Path(tempfile.mkdtemp(dir=tmp)); a=base/'a'; b=base/'b'; home=base/'h'; rt=base/'r'; run=base/'t'
for x in [a,home,rt,run]:x.mkdir(mode=0o700)
env=dict(HOME=str(home),XDG_RUNTIME_DIR=str(rt),TMPDIR=str(run),PATH=os.environ['PATH'],LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',GIT_AUTHOR_NAME='test',GIT_AUTHOR_EMAIL='test@example.org',GIT_COMMITTER_NAME='test',GIT_COMMITTER_EMAIL='test@example.org')
old=tmp/'old/bin/squeal'; exe=ws/'rust/target/debug/squeal'; store=a/'.git/squeal/store.sqlite'; bundle=base/'ci.json.gz'
def call(tree,*args,ok=(0,),input=None):
 p=sp.run(args,cwd=tree,env=env,input=input,capture_output=True,text=True,timeout=100)
 s=p.stdout+' '+p.stderr
 print(tree.name,Path(args[0]).name,*args[1:4],p.returncode,s[:380].strip(),flush=True)
 if p.returncode not in ok:raise RuntimeError(s[-1200:])
 return s

def sql(q,*args):
 with contextlib.closing(sqlite3.connect(f'file:{store}?mode=ro',uri=True)) as db:return db.execute(q,args).fetchall()
def until(f,sec=70):
 end=time.monotonic()+sec
 while time.monotonic()<end:
  try:
   if f(): return
  except sqlite3.OperationalError:pass
  time.sleep(.04)
 raise AssertionError(str(f))
def hook(t,event,session=None):
 ev={'session-start':'SessionStart','user-prompt-submit':'UserPromptSubmit','stop':'Stop','post-tool-batch':'PostToolBatch','session-end':'SessionEnd'}[event]
 data=dict(cwd=str(t),session_id=session or 's'+t.name,hook_event_name=ev,source='startup',prompt='work',stop_hook_active=False,tool_calls=[dict(tool_name='Read',tool_use_id='t1',tool_input=dict(file_path=str(t/'m0.js')))])
 return call(t,exe,'hook','claude-code',event,input=json.dumps(data),ok=(0,2))
N=16
(a/'.gitignore').write_text('node_modules/\n')
(a/'package.json').write_text('{"type":"module","private":true}')
(a/'package-lock.json').write_text('{"lockfileVersion":3}')
(a/'squeal.config.json').write_text('{"baseline":{"onStart":"lookup-then-run-missing"},"lint":{"enabled":false},"coverage":{"enabled":false}}')
(a/'vitest.config.mjs').write_text('export default {test:{include:["*.test.mjs"],cache:false,maxWorkers:2}};\n')
for i in range(N):
 (a/f'm{i}.js').write_text('export default 0;\n')
 (a/f't{i}.test.mjs').write_text(f"import {{it,expect}} from 'vitest';import x from './m{i}.js';it('case{i}',async()=>{{if(x===7)await new Promise(r=>setTimeout(r,3000));expect(x%2).toBe(0)}});\n")
for args in (['init','-q','-b','main'],['add','.'],['commit','-qm','base'],['worktree','add','-q','--detach',b]):call(a,'git',*args)
for tree in [a,b]:
 (tree/'node_modules').mkdir();(tree/'node_modules/vitest').symlink_to((ws/'node_modules/vitest').resolve())

def data(t=a):
 return sql("select c.test_path,s.outcome,k.key,k.pending from known_states s join checks c on s.check_id=c.id join worktrees w on s.worktree_id=w.id join test_file_keys k on w.id=k.worktree_id and c.test_path=k.path and k.project=c.project where c.kind='test' and s.validity='current' and w.root=?",str(t))
def compare(label,t=a):
 report=base/'report.json'
 call(t,'node','node_modules/vitest/vitest.mjs','run','--reporter=json','--no-isolate','--maxWorkers=1',f'--outputFile={report}',ok=(0,1))
 expected={Path(r['name']).name:('pass' if r['status']=='passed' else 'fail') for r in json.loads(report.read_text())['testResults']}
 assert len(expected)==N
 def ready():
  rows=data(t)
  return len(rows)==N and {path:o for path,o,key,p in rows if key and not p}==expected
 try:until(ready,45)
 except Exception:
  print('BAD',label,expected,[(path,o,p) for path,o,key,p in data(t)]);call(t,exe,'status','--full',ok=range(6));raise
 print('MATCH',label,len(expected),[k for k,v in expected.items() if v=='fail'])
def edit(n): (a/'m0.js').write_text('export default %d;\n'%n)
def race(n,f):
 gate=threading.Barrier(2);errs=[]
 def go():
  gate.wait()
  try:f()
  except Exception as e:errs.append(e)
 child=threading.Thread(target=go);child.start();gate.wait();edit(n);child.join();assert not errs,errs

source=base/'c'
call(base,'git','clone','-q',a,source)
(source/'node_modules').mkdir();(source/'node_modules/vitest').symlink_to((ws/'node_modules/vitest').resolve())
time.sleep(3)
try:
 call(source,exe,'start');call(source,exe,'run','--all','--force','--wait','60000');call(source,exe,'export','--out',bundle);call(source,exe,'stop');time.sleep(1)
 edit(1); (b/'m0.js').write_text('export default 3;\n')
 for t in (a,b):
  call(t,exe,'start');compare('dirty target',t);hook(t,'session-start')
 edit(2); compare('repair')
 summary=call(a,exe,'import',bundle);print('IMPORTS',sql('select count(*) from imports'));assert 'Imported 0 results' not in summary
 compare('after import, peer still fails',b)
 race(7,lambda:hook(b,'user-prompt-submit'))
 until(lambda:sql("select 1 from test_file_keys k join worktrees w on w.id=k.worktree_id where w.root=? and k.path='t0.test.mjs' and k.pending='running'",str(a)),20)
 current=data();print('DURING',len(current),[(file,outcome) for file,outcome,_,_ in current if file=='t0.test.mjs'])
 assert not any(file=='t0.test.mjs' for file,*_ in current)
 compare('slow failure after import');hook(a,'stop');edit(0);compare('now at imported bytes');compare('peer after repair',b);print('integrity',sql('pragma integrity_check'))
finally:
 for tree in [a,b,source]:call(tree,exe,'stop',ok=range(6))

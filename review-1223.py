import os,json,sqlite3,tempfile,time,subprocess as sp,sys,traceback
from pathlib import Path
repo=Path.cwd();tmp=Path(os.environ['TMPDIR']);cli='plugins/claude-code/dist/cli/squeal.mjs';vitest=repo/'node_modules/vitest/vitest.mjs'
programs={'258':[tmp/'old/rust/target/debug/squeal'],'stable':['node',tmp/'stable'/cli],'head':[repo/'rust/target/debug/squeal']}
for label,cmd in programs.items():print(label,sp.check_output(cmd+['--version'],text=True).strip())

def exercise(setup=False):
 home=Path(tempfile.mkdtemp(dir=tmp));a=home/'a';b=home/'b';a.mkdir();roots=[a,b];env=dict(HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),PATH=os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1')
 def run(r,cmd,limit=55):return sp.run(cmd,cwd=r,env=env,capture_output=True,text=True,timeout=limit)
 def git(*args):run(a,['git',*args]).check_returncode()
 def sku(r,*args):
  z=run(r,programs[phase]+list(args));
  if args[0]!='status':print(phase,r.name,args,z.returncode,z.stdout[:165],z.stderr[:200]);
  return z
 def sql(q):
  with sqlite3.connect(a/'.git/squeal/store.sqlite',timeout=3) as db:return db.execute(q).fetchall()
 def source(r,name,n): (r/(name+'.mjs')).write_text(f'export default {n};\n')
 names=['control'] if setup else ['red','temporary','repair','offline','dependency','control','peer']
 git('init','-q'); (a/'.gitignore').write_text('node_modules/\n'); (a/'package.json').write_text('{"type":"module"}')
 (a/'squeal.config.json').write_text(json.dumps({'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False}}))
 (a/'vitest.config.mjs').write_text("export default {test:{cache:false,isolate:false,include:['*.test.mjs'],globalSetup:['./init.mjs']}};")
 (a/'init.mjs').write_text('export default function setup(){}\n')
 for name in names:
  source(a,name,0 if name in ['red','repair'] else 1);(a/(name+'.test.mjs')).write_text("import {it,expect} from 'vitest';import x from './"+name+".mjs';it('"+name+"',()=>expect(x).toBe(1));\n")
 git('add','.');git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','tests');git('worktree','add','-q','--detach',b)
 for r in roots:
  (r/'node_modules').mkdir();(r/'node_modules/vitest').symlink_to(vitest.parent)
 bad=[]; missing=[]
 for phase in programs:
  if phase=='stable' and not setup:
   for r in roots:source(r,'temporary',0);source(r,'dependency',2)
   source(a,'peer',0)
  if phase=='head':
   if setup:(b/'init.mjs').write_text("export default function setup(){throw Error('offline setup broken')}\n")
   else:
    for r in roots:source(r,'temporary',1);source(r,'offline',0);source(r,'dependency',3 if r==b else 1)
    source(a,'peer',1);source(b,'peer',0)
  try:
   for r in roots:assert sku(r,'start').returncode in [0,3]
   if phase!='head':
    for r in roots:sku(r,'run','--all','--force','--wait','30000')
   if phase=='stable' and not setup:
    for r in roots:source(r,'repair',1)
   for r in roots:
    actual={}
    for name in names:
     path=name+'.test.mjs';z=sku(r,'status','--wait','16000','--json',path)
     try:s=json.loads(z.stdout).get('selection',{})
     except ValueError: print('json error',z.stdout[:180],z.stderr[:230]);raise
     print('named',phase,r.name,name,z.returncode,s.get('reason'),s.get('verdict',{}).get('revision'),s.get('asked'),s.get('testFiles'),s.get('setups'),z.stderr[-130:]); actual[path]=z.returncode
     if z.returncode not in [0,1] or s.get('code')!=z.returncode:missing.append((phase,r.name,path,z.returncode))
    v=run(r,['node',vitest,'run','--reporter=json']);
    try:out=json.loads(v.stdout);oracle={Path(e['name']).name:int(e['status']=='failed') for e in out['testResults']}
    except (ValueError,KeyError):print('plain error',v.stdout[:200],v.stderr[-500:]);raise
    if setup and r==b and phase=='head' and v.returncode==1 and not oracle:
     print('setup failed',str(out)[-350:],v.stderr[-450:]);oracle={'control.test.mjs':1}
    assert set(oracle)==set(actual),(oracle,actual,v.stderr)
    print('COMPARE',phase,r.name,actual,oracle)
    for path in actual:
     if actual[path] in [0,1] and actual[path]!=oracle[path]:bad.append((phase,r.name,path,actual[path],oracle[path]))
   print('state',phase,sql('select path,count(distinct key) from test_file_keys group by path'),sql('select count(*) from runs'),sql("select count(*) from meta where key like 'dev.results.%'"),sql("select c.test_path,s.outcome,s.validity,count(*) from known_states s join checks c on s.check_id=c.id where c.kind in ('test','setup') group by 1,2,3"))
  finally:
   for r in reversed(roots):assert sku(r,'stop').returncode==0
  time.sleep(1)
 print('WRONG',bad,'UNDECIDED',missing);return bad,missing
errors=0
for setup in [False,True]:
 try:
  bad,missing=exercise(setup);errors+=len(bad)+len(missing)
 except Exception:traceback.print_exc();errors+=1
assert errors==0,errors

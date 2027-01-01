import os,sys,contextlib,json,subprocess as sp,sqlite3,tempfile,time,shutil,traceback,re
from pathlib import Path as P
T=P(os.environ['TMPDIR']); W=P.cwd(); sys.path.insert(0,str(W/'bench/beta-check/load'))
from project import Project
j=json.dumps
class Rig:
 def __init__(s,v,side,remote):
  s.version=v; s.side=side;s.remote=remote; s.tag=f'{side}{v}{"R" if remote else "L"}'; s.b=b=P(tempfile.mkdtemp(dir=T));s.log=b/'seen';s.log.touch();s.out=b/'out';s.out.mkdir();s.vit=(W/'node_modules'/('vitest' if v=='5' else 'vitest-4.1')).resolve();s.names=[]
  s.p=p=Project(b,[T/'bin'/side] if side!='S' else ['node','--disable-warning=ExperimentalWarning',T/'S/dist/cli/squeal.mjs'],str(P(shutil.which('node')).parent))
  s.r=r=p.donor;r.mkdir();s.db=r/'.git/squeal/store.sqlite';s.env=p.env
  if side!='S':s.env['SQUEAL_RUNNER_HOST']=str(T/side/'dist/cli/squeal.mjs')
  for root in [r,p.home/'there']:
   (root/'node_modules').mkdir();(root/'node_modules/vitest').symlink_to(s.vit)
  if remote:(p.home/'.config/squeal/pools.json').write_text(j(dict(repositories={str(r):dict(target='fake',runners=['vitest'],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))})))
  s.put('package.json',j(dict(type='module',name='sample',private=True)))
  s.put('squeal.config.json',j(dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False))))
  s.put('.gitignore','node_modules/\n');s.put('vitest.config.mjs',"export default {resolve:{alias:{'~lib':import.meta.dirname+'/lib'}},test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};")
  s.put(s.out/'bad.mjs','export default (;')
 def put(s,name,body):
  f=s.r/name;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(body);return f
 def spec(s,file,cases,pre=''):
  head=f'''import {{it}} from 'vitest'; import fs from 'node:fs'; {pre}
const log=(k,v)=>{{if(!process.env.ORACLE1337)fs.appendFileSync('{s.log}',k+':'+String(v)+':'+(process.cwd()==='{s.r}'?'L':'R')+'\\n')}};
'''
  for name,body in cases:
   s.names.append(name);head+=f"it('{name}',async()=>{{{body};log('{name}',value);if(value!==0)throw Error('found '+value)}},20000);\n"
  return s.put(file,head)
 def sql(s,q,*args):
  try:
   with contextlib.closing(sqlite3.connect(f'file:{s.db}?mode=ro',uri=True,timeout=1)) as db:return db.execute(q,args).fetchall()
  except sqlite3.OperationalError:return []
 def now(s):
  return {n.split()[-1]:(o,k[:8]) for n,o,k in s.sql("select c.full_name,s.outcome,k.key from known_states s join checks c on s.check_id=c.id join test_file_keys k on k.path=c.test_path and k.project=c.project and k.worktree_id=s.worktree_id where s.validity='current' and k.pending is null and k.key is not null and c.kind='test' and not exists(select 1 from meta where key='dev.withdrawn.'||s.worktree_id)")}
 def sq(s,*args):return s.p.sq(s.r,*args,ok=False,wait=25)
 def wait(s,what,timeout):
  end=time.monotonic()+timeout
  while time.monotonic()<end:
   if what():return True
   time.sleep(.09)
  return False
 def seen(s):return s.log.read_text().splitlines()
 def start(s,timeout=24):
  for args in [('init','-q'),('add','.'),('commit','-qm','initial')]:s.p.git(s.r,*args)
  print('START',s.tag,s.sq('--version')[:100],s.vit.name,json.loads((s.vit/'package.json').read_text())['version'],s.sq('start')[:170]);
  ready=s.wait(lambda:set(s.names)<=s.now().keys(),timeout);time.sleep(.45)
  print('INIT',s.tag,len(s.names),s.now(),s.seen()[:25],len(s.seen()))
  if not ready: print('DIAG',s.tag,s.sq('status','--full')[:1600],s.sql('select kind,full_name,outcome,validity,summary from checks c join known_states s on c.id=s.check_id limit 3'));return False
  assert s.seen() and all(x.endswith(s.tag[-1]) for x in s.seen()),s.seen()
  return True
 def fresh(s,file):
  report=s.b/(str(time.monotonic_ns())+'.json')
  p=sp.run(['node',s.vit/'vitest.mjs','run',file,'--reporter=json','--outputFile='+str(report)],env=dict(s.env,ORACLE1337='yes'),cwd=s.r,capture_output=True,text=True,timeout=35)
  try:
   a=json.loads(report.read_text() if report.exists() else p.stdout);d={x['title']:dict(passed='pass',failed='fail')[x['status']] for f in a['testResults'] for x in f['assertionResults']};assert bool(d) and p.returncode==int('fail' in d.values());return d
  except Exception:print('ORACLE-ERROR',p.returncode,p.stdout[-650:],p.stderr[-450:]);raise
 def edit(s,name,file,path,body='export default 2;',limit=2):
  old=s.now().get(name);pos=len(s.seen());s.put(path,body);fresh=s.fresh(file);want=fresh[name]
  def seen():return [x for x in s.seen()[pos:] if x.startswith(name+':')]
  s.wait(lambda:seen() and name in s.now() and s.now().get(name)!=old,limit);time.sleep(.15)
  now=s.now();got=now.get(name,('none','-'));log=seen();other=[n for n in fresh if now.get(n,('none',))[0]!=fresh[n]]
  print('EDIT',s.tag,name,old,'->',got,'fresh',want,'executions',','.join(log) or '-','diff',','.join(other) or '-')
  return got[0]==want and bool(log)
 def stop(s):print('STOP',s.tag,s.sq('stop')[:90])
load="export const load=p=>import(/* @vite-ignore */ p).then(m=>m.default,()=>0);"
def first(s):
 bad=j(str(s.out/'bad.mjs'));edits=[]
 for place in ['same','near','chain']:
  loader=place+'.mjs';s.put(loader,load+f'export async function nested(p){{await load({bad});return load(p)}}')
  pre="import {load,nested} from './"+loader+"';";file=place+'.test.mjs';cases=[]
  if place=='near':s.spec('source.test.mjs',[('source',f'const value=await load({bad})')],pre)
  for kind,start in [('rel',"'.','lib'"),('abs',"import.meta.dirname,'lib'"),('alias',"'~lib'")]:
   for ext in ['.mjs','']:
    name=place+'_'+kind+('_full' if ext else '_short');path='lib/'+name+'.mjs';edits.append((name,file,path));spec=f"[{start},'{name+ext}'].join('/')"
    code={'same':f'await load({bad});const value=await load({spec})','near':f'const value=await load({spec})','chain':f'const value=await nested({spec})'}[place]
    cases.append((name,code))
  s.spec(file,cases,pre)
 if not s.start():return
 assert all(o=='pass' for o,k in s.now().values());
 for edit in edits:s.edit(*edit,limit=.75 if s.side=='S' else 1.7)
def run(fn):
 for side in sys.argv[2:]:
  for lane in [True,False]:
   s=Rig(sys.argv[1],side,lane)
   try:fn(s)
   except Exception:traceback.print_exc();print('ERROR',s.tag,s.sq('status','--full')[:650]);
   finally:s.stop()
if __name__=='__main__':run(first)

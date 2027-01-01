import os,sys,time,json,subprocess as sp,sqlite3,contextlib,tempfile,shutil,traceback,re,statistics
from pathlib import Path as P
T=P(os.environ['TMPDIR']); W=P.cwd(); sleep=time.sleep; ms=lambda:round(time.time()*1000)
head='61ccadc73dd67099d352bfb99af3372082249d3d'; base='434b918571465c83bfeabbea58715f0c6dc6a134'
V=(W/'node_modules/vitest').resolve(); binpath=W/'rust/target/debug/squeal'; stable=T/'stable/plugins/claude-code/bin/squeal'
def alive(pid):
 try:return P(f'/proc/{pid}/stat').read_text().split(') ')[1][0]!='Z'
 except:return False
def wait(f,seconds=25):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  x=f()
  if x:return x
  sleep(.04)
 raise TimeoutError(str(f))
def put(p,text):
 q=p.parent.parent/('put'+p.parent.name);q.write_text(text);q.replace(p)
def log(*x):print(*x,flush=True)
class Trial:
 def __init__(s,ver,kind,machine,phase,delay,extra={}):
  s.ver=ver;s.machine=machine;s.kind=kind;s.d=P(tempfile.mkdtemp(prefix='r'));s.a=s.d/'a';s.a.mkdir();s.trace=s.d/'trace';s.trace.touch();s.db=s.a/'.git/squeal/store.sqlite';s.roots=[s.a];s.bin=stable if ver=='stable' else binpath
  s.env=dict(PATH=str(s.d)+':'+os.environ['PATH'],HOME=str(s.d),TMPDIR=str(s.d),XDG_RUNTIME_DIR=str(s.d),GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8')
  if machine:
   ssh=s.d/'ssh';ssh.write_text('''#!/bin/sh
set -eu
HOME="${0%/*}/guest"
export HOME
mkdir -p "$HOME"
cd "$HOME"
for cmd; do :; done
case "$cmd" in *" runner-host "*) echo start >> "$HOME/../starts";; esac
exec sh -c "$cmd"
''');ssh.chmod(0o755)
   cfg=s.d/'.config/squeal';cfg.mkdir(parents=True)
   pool=dict(target='fake',start='eager',runners=['vitest'],lanes='all',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))
   (cfg/'pools.json').write_text(json.dumps(dict(repositories={str(s.a):pool})))
  cfg=dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),complexity=dict(enabled=False))
  if machine:cfg['remote']=dict(alwaysLocal=['*.test.mjs'])
  if kind in ('named','low'):cfg['checks']=[dict(name='suite',runner='vitest',at='edit',limits={'priority':'low' if kind=='low' else 'normal'})]
  if kind=='slow':cfg['slow']=dict(include=['*.test.mjs'],quietMs=50,maxDeferMs=200)
  cfg.update(extra);s.phase=phase;s.delay=delay
  s.common="import fs from 'node:fs'; const mark=x=>fs.appendFileSync('"+str(s.trace)+"',Date.now()+' '+process.pid+' '+x+'\\n');const nap=ms=>new Promise(r=>setTimeout(r,ms));\n"
  s.files={'.gitignore':'node_modules/\n','package.json':'{"type":"module"}','vitest.config.mjs':"export default {test:{cache:false,include:['*.test.mjs'],testTimeout:30000,hookTimeout:30000,globalSetup:['./setup.mjs']}};",'squeal.config.json':json.dumps(cfg),'setup.mjs':s.common+"export default async()=>{mark('open');await nap("+str(delay if phase=='setup' else 0)+");mark('ready');return async()=>{mark('last');await nap("+str(delay if phase=='last' else 0)+");mark('close')}};",'b.test.mjs':s.body('init')}
  for p,t in s.files.items():(s.a/p).write_text(t)
  s.git('init','-qb','main');s.commit();s.deps(s.a);s.deps(s.d)
 def body(s,name,bad=False,delay=None):
  n=s.delay if delay==None else delay
  return s.common+f"import {{it,afterAll}} from 'vitest';it('answer',async()=>{{mark('body:{name}');await nap({n if s.phase=='test' else 0});mark('end:{name}');if({json.dumps(bad)})throw Error('wrong-value')}});afterAll(async()=>{{mark('down:{name}');await nap({n if s.phase=='down' else 0});mark('done:{name}')}});"
 def deps(s,a):
  (a/'node_modules').mkdir();(a/'node_modules/vitest').symlink_to(V)
 def git(s,*args):sp.run(['git','-c','user.name=probe','-c','user.email=probe@example.org',*args],cwd=s.a,env=s.env,check=True,capture_output=True)
 def commit(s):s.git('add','-A');s.git('commit','--allow-empty','-qm','edit')
 def cli(s,*args,root=None,inp=''):
  r=sp.run([s.bin,*args],cwd=root or s.a,env=s.env,text=True,capture_output=True,input=inp,timeout=30);return r.returncode,(r.stdout+r.stderr).strip()
 def rows(s,q,*args):
  if not s.db.is_file():return []
  with contextlib.closing(sqlite3.connect(s.db.as_uri()+'?mode=ro',uri=True,timeout=2)) as c:
   try:return c.execute(q,args).fetchall()
   except sqlite3.OperationalError as e:
    if 'no such table' not in str(e):raise
    return []
 def events(s):return [(int(t),int(p),x) for t,p,x in [l.split() for l in s.trace.read_text().splitlines() if len(l.split())==3]]
 def find(s,x):return [t for t,p,k in s.events() if k==x]
 def state(s,root=None):return s.rows('''select c.test_path,k.outcome,k.validity,n.pending,r.outcome,substr(n.key,1,7),r.recorded_at from known_states k join worktrees w on w.id=k.worktree_id join checks c on c.id=k.check_id join test_file_keys n on n.worktree_id=w.id and n.project=c.project and n.path=c.test_path left join results r on r.check_id=c.id and n.key=r.key where w.root=? and c.kind='test' order by 1''',str(root or s.a))
 def runs(s):return s.rows('select revision,end_state,ended_at-started_at,test_files from runs order by started_at')
 def dump(s):
  log('status',s.cli('status')[1][:1350],s.rows("select substr(value,1,460) from meta where key like 'remote-summary:%'"));log('dump',s.events()[-32:],s.runs()[-6:],s.state())
 def stop(s):
  for w in s.roots:s.cli('stop',root=w)
 def start(s):
  rc,msg=s.cli('start');log('start',s.ver,s.kind,s.machine,rc,msg[:270]);assert rc==0
 def live(s):return {p for _,p,_ in s.events() if alive(p)}
 def current(s,after=0):return [x for x in s.state() if x[0]=='b.test.mjs' and x[2]=='current' and not x[3] and x[1]==x[4] and x[-1]>=after]
def first(ver,machine):
 x=Trial(ver,'ordinary' if machine else 'named',machine,'setup' if machine else 'down',8000)
 try:
  x.start();wait(lambda:x.find('open' if machine else 'down:init'));sleep(.5);at=ms();put(x.a/'b.test.mjs',x.body('edited',True,0));wait(lambda:x.find('body:edited'),35);wait(lambda:x.current(at),30);sleep(.65)
  log('CASE',ver,machine,'edit to new body',x.find('body:edited')[0]-at,'ms','events',[(t-at,p,k) for t,p,k in x.events()],'still live',x.live(),'runs',x.runs(),'current',x.state(),'all',x.rows('select outcome,revision,substr(key,1,7) from results'),'guest starts',(x.d/'starts').exists());log('remote',x.rows("select substr(value,1,500) from meta where key like 'remote-summary:%'"));return True
 except Exception:traceback.print_exc();x.dump();return False
 finally:
  x.stop();sleep(.7);log('after stop live',x.live())
if __name__=='__main__':
 ok=[first(sys.argv[1],m) for m in [False,True]];assert all(ok)

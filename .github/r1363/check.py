import os,sys,time,json,subprocess as sp,sqlite3,contextlib,tempfile,shutil,traceback,re,statistics
from pathlib import Path as P
T=P(os.environ['TMPDIR']); W=P.cwd(); sleep=time.sleep; ms=lambda:round(time.time()*1000)
binpath=P(os.environ['CARGO_TARGET_DIR'])/'debug/squeal'; stable=T/'stable/plugins/claude-code/bin/squeal'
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
 def __init__(s,ver,setup=False):
  s.ver=ver;s.d=d=P(tempfile.mkdtemp(prefix='r'));s.a=d/'a';s.a.mkdir();s.trace=d/'trace';s.trace.touch();s.db=s.a/'.git/squeal/store.sqlite';s.roots=[s.a];s.bin=stable if ver=='stable' else binpath
  s.env=dict(PATH=str(d)+':'+os.environ['PATH'],HOME=str(d),TMPDIR=str(d),XDG_RUNTIME_DIR=str(d),GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8',SQUEAL_RUNNER_HOST=str(W/'plugins/claude-code/dist/cli/squeal.mjs'))
  ssh=d/'ssh';ssh.write_text(f'''#!/bin/sh
set -eu
export HOME={d}/guest
mkdir -p "$HOME"
cd "$HOME"
for cmd; do :; done
case "$cmd" in *" runner-host "*) exec /usr/bin/python3 {T}/r1363/wire.py {d} "$cmd";; esac
exec sh -c "$cmd"
''');ssh.chmod(0o755)
  cfg=d/'.config/squeal';cfg.mkdir(parents=True)
  pool=dict(target='fake',start='eager',runners='all',lanes='all',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))
  (cfg/'pools.json').write_text(json.dumps(dict(repositories={str(s.a):pool})))
  config=dict(nodeTest=[dict(name='app',include=['**/*.test.mjs'])],baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),complexity=dict(enabled=False))
  if setup:config['remote']=dict(setup='setup.sh')
  s.common="import fs from 'node:fs'; const mark=x=>fs.appendFileSync('"+str(s.trace)+"',Date.now()+' '+process.pid+' '+x+'\\n');\n"
  s.files={'.gitignore':'node_modules/\n','package.json':json.dumps(dict(name='fixture',version='1.0.0',scripts=dict(postinstall='node post.mjs'))),'package-lock.json':json.dumps(dict(name='fixture',version='1.0.0',lockfileVersion=3,packages={'':dict(name='fixture',version='1.0.0',hasInstallScript=True)})),'squeal.config.json':json.dumps(config),'setup.sh':'#!/bin/sh\nexit 0\n','post.mjs':s.common+f"mark('install'); if(fs.existsSync('{d}/slow-install'))await new Promise(r=>setTimeout(r,40000));mark('done');",'b.test.mjs':s.body('init')}
  for p,t in s.files.items():(s.a/p).write_text(t)
  (s.a/'setup.sh').chmod(0o755)
  s.git('init','-qb','main');s.commit()
 def body(s,name,bad=False):return s.common+f"import test from 'node:test';test('answer',()=>{{mark('body:{name}');if({json.dumps(bad)})throw Error('wrong-{name}')}})"
 def wire(s):return [l.split()[-1] for l in (s.d/'wire').read_text().splitlines()] if (s.d/'wire').exists() else []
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
  rc,msg=s.cli('start');log('start',s.ver,rc,msg[:270]);assert rc==0
 def live(s):return {p for _,p,_ in s.events() if alive(p)}
 def current(s,after=0):return [x for x in s.state() if x[0]=='b.test.mjs' and x[2]=='current' and not x[3] and x[1]==x[4] and x[-1]>=after]
 def transitions(s):return s.rows('select kind,from_outcome,to_outcome,revision from transitions order by id')
 def summary(s):return s.rows("select substr(value,1,400) from meta where key like 'remote-summary:%'")
 def warm(s):
  s.start();wait(lambda:s.current(),35);sleep(.4);log('baseline',s.current(),s.events(),s.wire(),s.summary());assert s.wire().count('open')==1
 def slow(s,k):
  (s.d/('slow-'+k)).touch()
  if k=='install':put(s.a/'package-lock.json',s.files['package-lock.json']+'  \n')
  else:
   for i in range(4):put(s.a/f'bundle{i}.mjs','//'+('0'*(5<<20)))
 def started(s,k):return len(s.find('install'))>=2 if k=='install' else 'delayed' in s.wire()
 def processes(s):
  return [(p.parent.name,p.read_text().split(') ')[0][:80]) for p in P('/proc').glob('[0-9]*/stat') if alive(p.parent.name) and owns(p,s.d)]
def owns(p,d):
 try:return (f'HOME={d}\0'.encode() in (p.parent/'environ').read_bytes() or f'HOME={d}/guest\0'.encode() in (p.parent/'environ').read_bytes())
 except OSError:return False
def first(ver,k):
 x=Trial(ver);log('CASE',ver,k)
 try:
  x.warm();t=ms();x.slow(k);wait(lambda:x.started(k),14);seen=None;at=0;lost=False;status=''; deadline=ms()+100000
  while ms()<deadline:
   if not at and ms()-t>19000:at=ms();put(x.a/'b.test.mjs',x.body('last',True)); log('BREAK',at-t)
   count=x.rows('select count(*) from test_file_keys')[0][0]; summary=x.summary();z=(count,summary,x.state())
   if z!=seen:log('SAMPLE',ms()-t,z);seen=z
   if not count:lost=True
   if not status and ms()-t>32000:status=x.cli('status','--full')[1];log('STATUS',status[:1200])
   if at and x.current(at):break
   sleep(.16)
  sleep(.6);log('END',ms()-t,'lost',lost,'events',[(a-t,c) for a,b,c in x.events()],'wire',x.wire(),'states',x.state(),'transitions',x.transitions(),'status',x.cli('status','--wait','2000','b.test.mjs')[1][:650]);log('notes',[l[:220] for f in x.a.glob('.git/squeal/logs/daemon*.log') for l in f.read_text().splitlines() if 'timed out' in l or 'could not list' in l][-6:]);assert at and x.current(at)[0][1]=='fail' and x.find('body:last')
  if ver=='head':assert not lost and x.wire().count('open')==1 and len(x.find('install'))==1+(k=='install') and [v[2] for v in x.transitions() if v[2]=='fail']==['fail']
  return True
 except Exception:traceback.print_exc();x.dump();log(x.wire()[-42:]);return False
 finally:
  t=ms();x.stop();sleep(.6);log('STOP ms',ms()-t-600,'left',x.processes())
if __name__=='__main__':assert all([first(sys.argv[1],k) for k in ['install','send']])

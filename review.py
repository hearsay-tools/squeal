import os,sys,subprocess as sp,sqlite3,json,random,time,traceback,shutil,tempfile,concurrent.futures as cf,collections,contextlib
from pathlib import Path
T=Path(os.environ['TMPDIR']); src=Path.cwd(); seed=13570101
script='''#!/bin/sh
D="${0%/*}"
verb=$1
[ "$verb" != --git-dir=.git ] || verb=$2
case "$verb" in
status|ls-files|config|rev-parse|check-ignore)
  echo "$*" >> "$D/trace"
  if test -f "$D/freeze" && test -f "$D/$verb.raw"; then cat "$D/$verb.raw"; exit 0; fi
  if test -f "$D/$verb.arm" && mv "$D/$verb.arm" "$D/armed" 2>/dev/null; then
    . "$D/armed"
  fi;;
esac
exec /usr/bin/git "$@"
'''
baseignore='node_modules/\nhidden.dat\nout/\n'
body='''import {it} from 'vitest';import {execFileSync} from 'node:child_process';
it('inputs',()=>{if(execFileSync('/usr/bin/find',['data','-name','*.flag','-type','f','-exec','/bin/cat','{}','+'],{encoding:'utf8'}).includes('BAD')) throw new Error('red')})'''
class Case:
 def __init__(s,i,arm):
  s.i=i; s.arm=arm; d=s.d=Path(tempfile.mkdtemp(prefix='r',dir=T)); s.root=r=d/'r'; r.mkdir(); s.main=r
  s.env=dict(PATH=str(d)+':'+os.path.dirname(shutil.which('node'))+':/usr/bin:/bin',HOME=str(d),TMPDIR=str(d),XDG_RUNTIME_DIR=str(d),LANG='C.UTF-8',GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(src/'plugins/claude-code/dist/cli/squeal.mjs'),GIT_AUTHOR_NAME='test',GIT_AUTHOR_EMAIL='t@example.org',GIT_COMMITTER_NAME='test',GIT_COMMITTER_EMAIL='t@example.org')
  s.bin=str(T/arm); (d/'git').write_text(script); (d/'git').chmod(0o755); s.p=None
  s.git('init','-qb','main'); s.put('.gitignore',baseignore); s.put('package.json','{"type":"module"}'); s.put('vitest.config.mjs',"export default {test:{cache:false,include:['*.test.mjs'],isolate:false,maxWorkers:1}};")
  s.put('squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'inputs':['data/**/*.flag']}));s.put('a.test.mjs',body);s.put('data/a.flag','yes');s.put('data/sub/a.flag','yes');s.put('toggle','a');s.put('else/file','1');s.git('add','-A');s.git('commit','-qm','first')
  if (i%32)==16:
   s.git('switch','-qc','other');s.put('data/branch.flag','BAD');s.git('add','-A');s.git('commit','-qm','other');s.git('switch','-q','main')
  if i%5==1:
   s.git('worktree','add','-qb','linked',str(d/'other'));s.root=d/'other'
  (s.root/'node_modules').mkdir(); (s.root/'node_modules/vitest').symlink_to(src/'node_modules/vitest');s.put('hidden.dat','hidden');s.put('out/build','yes');s.put('data/u.flag','yes');s.store=s.main/'.git/squeal';s.db=s.store/'store.sqlite'
 def git(s,*a):
  return sp.run(['/usr/bin/git',*a],cwd=s.root,env=s.env,check=True,capture_output=True,timeout=10).stdout
 def put(s,n,x):
  p=s.root/n;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(x)
 def wait(s):
  a=sp.run([s.bin,'status','--wait','30000','--json',*sorted(x.name for x in s.root.glob('*.test.mjs'))],cwd=s.root,env=s.env,capture_output=True,text=True,timeout=40)
  try:
   sel=json.loads(a.stdout)['selection'];return (a.returncode,sel['result'],sel.get('reason'),[(f['path'],f['state'],f.get('verdict')) for f in sel['testFiles']])
  except Exception:raise RuntimeError(('wait',a.returncode,a.stdout[-500:],a.stderr[-500:]))
 def dbread(s):
  with contextlib.closing(sqlite3.connect(f'file:{s.db}?mode=ro',uri=True,timeout=2)) as c:
   c.execute('begin');return (dict(c.execute('select path,hash from file_hashes')),list(c.execute('select project,path,key,pending from test_file_keys order by 1,2')),list(c.execute("select c.test_path,r.key,case when sum(r.outcome='fail')>0 then 'fail' when min(r.outcome)='pass' then 'pass' else min(r.outcome) end,max(r.recorded_at) from results r join checks c on c.id=r.check_id group by 1,2 order by 1,2")))
 def start(s):
  with open(s.d/'log','a') as log:s.p=sp.Popen([s.bin,'daemon',str(s.root)],cwd=s.root,env=s.env,stdout=log,stderr=log)
  for n in range(600):
   if s.p.poll()!=None:raise RuntimeError(('daemon exited',s.p.returncode,(s.d/'log').read_text()[-500:]))
   try:
    if s.db.exists() and s.dbread()[2]:return
   except sqlite3.Error:pass
   time.sleep(.025)
  raise RuntimeError(('no results',(s.d/'log').read_text()[-500:],s.wait()))
 def stop(s):
  if s.p and s.p.poll()==None:
   sp.run([s.bin,'stop'],cwd=s.root,env=s.env,timeout=10,capture_output=True)
   if s.p.poll()==None:s.p.terminate()
   s.p.wait(timeout=10)
 def arm_git(s,verb,how):
  (s.d/(verb+'.arm')).write_text(how+'\n')
 def change(s,action):
  r=s.root; m=s.main; git=s.git; p=s.put; d=s.d
  if action=='edit':p('data/a.flag','BAD')
  elif action=='new':p('data/new.flag','BAD')
  elif action=='delete':(r/'data/u.flag').rename(d/'gone')
  elif action=='replace':p('save.tmp','BAD');(r/'save.tmp').replace(r/'data/a.flag')
  elif action=='move':(r/'data/sub').rename(r/'data/next');p('data/next/new.flag','BAD')
  elif action=='link':os.link(r/'data/a.flag',d/'alias');(d/'alias').write_text('BAD')
  elif action=='symlink':(r/'data/link.flag').symlink_to('a.flag')
  elif action=='time':
   a=(r/'data/a.flag').stat();p('data/a.flag','BAD');os.utime(r/'data/a.flag',ns=(a.st_atime_ns,a.st_mtime_ns))
  elif action=='hide':p('.gitignore',baseignore+'data/u.flag\n')
  elif action=='free':p('.gitignore','node_modules/\n')
  elif action=='exclude':(m/'.git/info/exclude').write_text('data/u.flag\n')
  elif action=='external':(d/'rules').write_text('data/u.flag\n');git('config','core.excludesFile',str(d/'rules'))
  elif action=='include':(d/'rules').write_text('data/u.flag\n');(d/'config').write_text('[core]\nexcludesFile = ~/rules\n');git('config','include.path',str(d/'config'))
  elif action=='case':git('config','core.ignoreCase','true')
  elif action=='split':git('update-index','--split-index')
  elif action=='stage':git('add','-f','hidden.dat')
  elif action=='unstage':git('add','-f','hidden.dat');git('restore','--staged','hidden.dat')
  elif action=='reset':git('add','-f','hidden.dat');git('reset','-q','HEAD','--','hidden.dat')
  elif action=='untrack':git('rm','--cached','-q','data/sub/a.flag')
  elif action=='assume':git('update-index','--assume-unchanged','data/a.flag')
  elif action=='skip':git('update-index','--skip-worktree','data/a.flag')
  elif action=='commit':git('add','toggle');git('commit','--allow-empty','-qm','toggle')
  elif action=='amend':git('commit','--amend','-qm','amend')
  elif action=='switch':git('switch','-q','other');git('switch','-q','-')
  elif action=='stash':git('stash','push','-qm','save');git('stash','pop','-q')
  elif action=='nested':git('init','-q','nested');p('nested/f','yes')
  elif action=='subdir':p('data/n/deep/later.flag','BAD')
  elif action=='rename':(r/'data/u.flag').rename(r/'data/v.flag')
  elif action=='sparse':git('sparse-checkout','set','--cone','data')
  elif action=='over':(r/'data/u.flag').replace(r/'data/a.flag')
  elif action=='deepignore':p('data/.gitignore','u.flag\n')
  elif action=='fresh':p('more.test.mjs',body)
  elif action=='extra':p('data/ok.flag','yes')
  elif action=='burst':
   for k in range(5000):p('burst/'+str(k),'')
  elif action=='tick':p('toggle','b')
  elif action=='inject':p('data/u.flag','BAD')
  elif action=='ignore2':p('.gitignore',baseignore+'data/c.flag\n')
  elif action=='add-u':git('add','-f','data/u.flag')
  elif action=='plain':p('other','1')
  elif action=='nice':p('data/sub/good.flag','yes')
  else:raise ValueError(action)
 def signal(s,fn):
  for j in range(1000):
   if (s.d/fn).exists():return
   time.sleep(.005)
  raise RuntimeError(('missed',fn,(s.d/'trace').read_text()[-450:]))
 def act(s):
  i=s.i;g=random.Random(seed+i);k=i%32
  names='edit new delete replace move link symlink time hide free exclude external include case split stage switch unstage reset untrack assume skip commit amend stash nested subdir rename sparse over deepignore fresh'.split()
  plan=['tick',names[k]]
  if i in (0,1):plan=['tick','new' if i==0 else 'stage']
  elif i==2:plan=['tick','burst']
  else:plan+=g.sample(['plain','extra','ignore2','nice','inject' if k not in [2,27,29] else 'new' if k!=1 else 'link'],g.randint(0,4))
  s.plan=plan
  if i%2==0:
   verb='ls-files' if i%4==0 else 'status'
   s.arm_git(verb,'''/usr/bin/git "$@" > "$D/snap" || exit 128
: > "$D/started"
for n in $(seq 1 800);do test ! -f "$D/release" || break; sleep .01;done
cat "$D/snap";exit 0''')
  for n,a in enumerate(plan):
   if n==1 and i%2==0:s.signal('started')
   s.change(a)
   if n==1 and i%2==0:(s.d/'release').touch()
   if i%2==1 and i%10==9 and n+1<len(plan):time.sleep(.145)
 def test(s,control=False):
  s.start(); first=s.wait(); assert first[1]=='pass',first
  if control:
   (s.d/'status.raw').write_bytes(s.git('status','--porcelain=v2','--branch','--no-ahead-behind','-z','--untracked-files=all','--ignored=matching','--no-renames','--ignore-submodules=all'))
   (s.d/'ls-files.raw').write_bytes(s.git('ls-files','-z','--cached','--others','--exclude-standard'));(s.d/'freeze').touch();s.plan=['new' if s.i==0 else 'stage'];s.change(s.plan[0])
  else:s.act()
  end=int(time.time()*1000)+1
  time.sleep(.4); before=s.dbread();warm=s.wait(); old=s.dbread(); s.stop();s.store.rename(s.d/'prior')
  if control:(s.d/'freeze').rename(s.d/'past')
  s.start(); cold=s.wait();new=s.dbread();s.stop()
  # The cold store ran Vitest anew. Confirm with the standalone runner too.
  v=sp.run(['node',str(src/'node_modules/vitest/vitest.mjs'),'run','--reporter=json','--outputFile='+str(s.d/'v.json')],cwd=s.root,env=s.env,capture_output=True,text=True,timeout=40)
  if not (s.d/'v.json').exists():raise RuntimeError(('vitest',v.returncode,v.stderr[-800:],v.stdout[-300:]))
  tests={Path(f['name']).name:('pass' if f['status']=='passed' else 'fail') for f in json.loads((s.d/'v.json').read_text())['testResults']}
  def current(db):return {p:o for p,k,o,t in db[2] if any(k==key and p==path for _,path,key,_ in db[1])}
  def files(db):return sorted((p,k) for _,p,k,_ in db[1])
  def diff(a,b):return sorted(k for k in set(a)|set(b) if a.get(k)!=b.get(k))[:10]
  errors={}
  if any(k[3] for k in old[1]+new[1]):errors['stillpending']=(old[1],new[1])
  if warm!=cold or not all(f[2]==tests.get(f[0]) for f in warm[3]):errors['shown']=(warm,cold)
  if old[0]!=new[0]:errors['ledger']=diff(old[0],new[0])
  if files(old)!=files(new):errors['keys']=[files(old),files(new)]
  if current(old)!=tests or current(new)!=tests or tests.get('a.test.mjs')!=warm[1]:errors['oracle']=[current(old),current(new),tests,warm,cold]
  saved=[(p,k,o) for p,k,o,t in old[2] if t>=end and o=='pass' and (p,k) not in files(new)]
  if saved:errors['latePass']=saved
  if files(before)!=files(new) or current(before)!=tests:errors['prewait']=[files(before),current(before),files(new),tests]
  return dict(i=s.i,arm=s.arm,plan=s.plan,ctrl=control,verdict=warm[1],keys=files(old),ledgerCount=len(old[0]),controlled=(s.d/'started').exists(),errors=errors)
def one(args):
 i,arm,control=args
 try:
  s=Case(i,arm)
  try:answer=s.test(control)
  finally:s.stop()
 except Exception:
  answer=dict(i=i,arm=arm,ctrl=control,fault=traceback.format_exc()[-1200:])
 print('ROW '+json.dumps(answer),flush=True);return answer
if __name__=='__main__':
 start,end,step,workers=map(int,sys.argv[1:]); jobs=[(i,a,False) for i in range(start,end,step) for a in ('head','base')]
 if not start:jobs=[(i,'head',True) for i in [0,1]]+jobs
 with cf.ThreadPoolExecutor(workers) as pool:
  data=list(pool.map(one,jobs))
 print('RESULTS',len(data),collections.Counter(x.get('verdict','fault') for x in data),collections.Counter(k for x in data for k in x.get('errors',{})))
 assert not any('fault' in x for x in data)
 assert all(x['errors'] for x in data if x['ctrl'])

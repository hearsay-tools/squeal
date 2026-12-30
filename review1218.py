import os, signal, sqlite3, subprocess as sp, json, time, uuid, tempfile, contextlib, collections
from pathlib import Path as P
T=P(os.environ['TMPDIR']); W=P.cwd(); stable=T/'plugins/claude-code'; bundle=W/'plugins/claude-code/dist/cli/squeal.mjs'
now=time.monotonic
low='export function subject(x){return x;}\n'
high='export function subject(x){if(x) return 1; if(!x) return 2; return 3;}\n'
class Case:
 def __init__(self,version):
  self.v=version; t=P(tempfile.mkdtemp(dir=T)); self.root=r=t/'r'; self.db=r/'.git/squeal/code.sqlite'
  for d in ['r','h','t','x']: (t/d).mkdir(mode=0o700)
  self.env=dict(PATH=os.environ['PATH'],HOME=str(t/'h'),TMPDIR=str(t/'t'),XDG_RUNTIME_DIR=str(t/'x'),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',CLAUDE_PROJECT_DIR=str(r),CLAUDE_PLUGIN_ROOT=str(stable if version=='stable' else bundle.parents[2]))
  if version!='stable': self.env['SQUEAL_RUNNER_HOST']=str(bundle)
  self.cli=['node','--disable-warning=ExperimentalWarning',str(stable/'dist/cli/squeal.mjs')] if version=='stable' else [str(T/version)]
  self.env.update(GIT_AUTHOR_DATE='2026-12-01T10:00:00Z',GIT_COMMITTER_DATE='2026-12-01T10:00:00Z'); self.git('init','-qb','main'); self.git('config','user.name','probe'); self.git('config','user.email','probe@invalid')
  (r/'node_modules').mkdir(); (r/'.gitignore').write_text('node_modules/\n')
  (r/'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='app',include=['**/*.test.mjs'])],baseline=dict(onStart='lookup-only'),coverage=dict(enabled=False),complexity=dict(enabled=True,threshold=2,blocking=True,include=['src/**/*.js']))))
  (r/'package.json').write_text('{"type":"module"}'); (r/'x.test.mjs').write_text("import test from 'node:test';test('works',()=>{});")
  self.src=r/'src'; self.src.mkdir(); self.file=self.src/'edit.js'; self.file.write_text(low)
  for n in ('stay','del','move'): (self.src/(n+'.js')).write_text('export function '+n+'(){return 1;}\n')
  self.commit('initial'); self.start(); self.wait(4); time.sleep(.25)
 def run(self,args,inp='',check=True):
  z=sp.run(args,cwd=self.root,env=self.env,text=True,capture_output=True,input=inp,timeout=40)
  if check and z.returncode: raise Exception((args,z.returncode,z.stdout,z.stderr))
  return z
 def git(self,*a): return self.run(['git',*a]).stdout.strip()
 def commit(self,name): self.git('add','-A'); self.git('commit','-qm',name)
 def start(self): print(self.v,'start',self.run(self.cli+['start']).stdout.strip()[:360])
 def pids(self):
  found=[]
  for f in P('/proc').glob('[0-9]*/cmdline'):
   try: cmd=f.read_bytes().split(b'\0')
   except OSError: continue
   if (b'--serve-live-inherited' in cmd and os.fsencode(self.root/'.git') in cmd) or (b'daemon' in cmd and os.fsencode(self.root) in cmd): found.append(int(f.parent.name))
  return found
 def kill(self):
  ids=self.pids(); assert len(ids)==1,ids
  os.kill(ids[0],signal.SIGKILL)
  for _ in range(100):
   if not self.pids(): return
   time.sleep(.01)
  raise Exception('still running')
 def sql(self,q):
  with contextlib.closing(sqlite3.connect(self.db.as_uri()+'?mode=ro',uri=True,timeout=1)) as db: return db.execute(q).fetchall()
 def wait(self,n,score=1):
  end=now()+22; rows=[]
  while now()<end:
   try:
    rows=self.sql("select c.path,s.value,s.outcome,s.counted_at,f.revision,s.blob=f.blob from states s join checks c on s.check_id=c.id join files f on f.worktree_id=s.worktree_id and f.path=c.path where s.measure='complexity' and s.worktree_id not like '% recount' order by c.path")
    if len(rows)==n and any(p=='src/edit.js' and v==score for p,v,*_ in rows) and all(x[-1] for x in rows): return
   except sqlite3.OperationalError: pass
   time.sleep(.04)
  print('wait expired',len(rows),rows[:6],self.run(self.cli+['status'],check=False).stdout[:1200]); raise Exception('did not settle')
 def dump(self):
  time.sleep(.24); out={}; wt=self.sql('select worktree_id from files limit 1')[0][0]
  for (table,) in self.sql("select name from sqlite_master where type='table' order by name"):
   cols=[x[1] for x in self.sql('pragma table_info('+table+')')]; data=[]
   for row in self.sql('select * from '+table):
    line=[]
    for col,val in zip(cols,row):
     if val is not None and (col in ('at','edited_at','told_at','recorded_at','used_at') or (col=='counted_at' and table=='counts')): val='<clock>'
     if isinstance(val,str): val=val.replace(wt,'WT')
     if table=='meta' and col=='value' and row[0].startswith('recount:'):
      obj=json.loads(val); obj['at']='<clock>'; val=json.dumps(obj)
     line.append(val)
    data.append(str(line))
   out[table]=sorted(data)
  for args in [['code','--json'],['code','src/stay.js','src/edit.js','--json'],['code','--base','HEAD~1','--json']]:
   if '--base' in args and self.git('rev-list','--count','HEAD')=='1': continue
   self.env['SQUEAL_TEST_NOW_MS']='1798632000000'; x=self.run(self.cli+args,check=False); key=' '.join(args); out[key]=[str(x.returncode),x.stdout]
   print(key,x.returncode,len(x.stdout),x.stdout[:420] if len(rows:=out['states'])<10 else '',x.stderr[:130]); json.loads(x.stdout)
  print(self.v,{k:len(v) for k,v in out.items()},out['meta'][:4],out['states'][:4]); return out
 def hook(self,sid,start=False):
  name='session-start' if start else 'post-tool-batch'
  args=self.cli+['hook','claude-code',name] if self.v!='stable' else ['node','--disable-warning=ExperimentalWarning',str(stable/'dist'/(name+'.mjs'))]
  data=dict(cwd=str(self.root),session_id=sid,transcript_path=str(self.root.parent/'log.jsonl'),permission_mode='default')
  if start: data.update(hook_event_name='SessionStart',source='startup')
  else: data.update(hook_event_name='PostToolBatch',tool_calls=[dict(tool_name='Read',tool_input=dict(file_path=str(self.file)),tool_use_id=str(uuid.uuid4()),tool_output='ok',tool_output_error=False)])
  x=self.run(args,json.dumps(data)); print(self.v,name,x.stdout.strip().replace('\\n',' '),x.stderr.strip()[:250]); return x.stdout
 def stop(self): self.run(self.cli+['stop'],check=False)
def compare(label,a,b):
 for k in sorted(a.keys()|b.keys()):
  if a.get(k)==b.get(k): print(label,k,'equal'); continue
  print(label,k,'DIFF')
  for left,right in [(a,b),(b,a)]:
   diff=collections.Counter(left.get(k,[]))-collections.Counter(right.get(k,[])); print(len(diff),str(list(diff)[:4])[:850])
def mixed(version,restart):
 x=Case(version)
 if restart: x.kill()
 peer=x.root.parent/'peer'; x.git('clone','-q','.',str(peer)); src=peer/'src'
 (src/'edit.js').write_text(high); (src/'del.js').unlink(); (src/'move.js').rename(src/'renamed.js')
 x.git('-C',str(peer),'add','-A'); x.git('-C',str(peer),'-c','user.name=probe','-c','user.email=probe@invalid','commit','-qm','mixed'); x.git('fetch','-q',str(peer),'main:other')
 x.git('commit','--allow-empty','-qm','other history'); a=x.git('rev-parse','HEAD'); x.git('checkout','-q','other'); assert x.git('rev-parse','HEAD')!=a
 if restart: assert not x.pids(); x.start()
 x.wait(3,3); data=x.dump(); x.stop(); return data
def messages(version,kind):
 x=Case(version); x.kill(); print('offline',kind,version)
 if kind=='pull':
  peer=x.root.parent/'peer'; x.git('clone','-q','.',str(peer)); (peer/'src/edit.js').write_text(high)
  x.git('-C',str(peer),'-c','user.name=probe','-c','user.email=probe@invalid','commit','-qam','brought'); x.git('pull','--ff-only',str(peer),'main')
 else: x.file.write_text(high)
 assert not x.pids(); sid=str(uuid.uuid4()); x.hook(sid,True); x.wait(4,3); time.sleep(.32)
 for i in range(3): x.hook(sid); time.sleep(.16)
 print('result',x.sql('select kind,revision,from_value,to_value from transitions'),x.sql('select outcome,told from views'),x.sql("select * from meta where key like 'pulled:%'"))
 x.file.write_text(low); x.wait(4); time.sleep(.22); x.hook(sid); x.hook(sid)
 x.file.write_text(high); x.wait(4,3); time.sleep(.22); x.hook(sid); x.hook(sid)
 print('after live recovery and new problem',x.sql('select kind,revision from transitions'),x.sql('select outcome,told from views')); x.stop()
def interrupted(crash):
 x=Case('head'); x.kill(); n=1800
 for i in range(n): (x.src/f'p{i:04}.js').write_text('export function p%d(){return %d;}\n'%(i,i))
 x.file.write_text(high)
 if crash:
  child=sp.Popen(x.cli+['start'],cwd=x.root,env=x.env,stdout=sp.PIPE,stderr=sp.STDOUT); end=now()+40; count=0
  while now()<end:
   count=x.sql("select count(*) from files where worktree_id like '% recount'")[0][0]
   if count: break
   time.sleep(.002)
  assert count>0,('no stage',child.poll()); x.kill(); print('SIGKILL',count,child.communicate(timeout=25)[0][:200],x.sql('select worktree_id,count(*) from files group by 1'))
  assert x.sql("select count(*) from files where worktree_id not like '% recount'")==[(4,)]
 x.start(); x.wait(n+4,3); data=x.dump(); x.stop(); return data
def retained(v):
 x=Case(v); peer=x.root.parent/'peer'; x.git('clone','-q','.',str(peer))
 def pull(text,n):
  (peer/'src/edit.js').write_text(text)
  x.git('-C',str(peer),'-c','user.name=probe','-c','user.email=probe@invalid','commit','-qam','brought'); x.git('pull','--ff-only',str(peer),'main')
  x.wait(4,n); time.sleep(.28)
 def status(where): print(v,where,x.sql("select value from meta where key like 'pulled:%'"),x.sql('select kind,revision from transitions'),x.sql('select outcome,told from views'))
 def restart():
  x.kill(); (x.src/'stay.js').write_text('export function stay(){return 2;}\n'); x.start(); time.sleep(.65)
 def hear(label):
  replies=[x.hook(sid) for _ in range(3)]; print(v,label,'FAIL',sum(s.count('FAIL complexity') for s in replies),'PASS',sum(s.count('PASS complexity') for s in replies)); status(label)
 pull(high,3); sid=str(uuid.uuid4()); x.hook(sid,True); status('seed')
 pull(low,1); status('owed?'); restart(); status('after unrelated restart'); hear('recovery')
 pull(high,3); hear('new Git failure'); pull(low,1); hear('full recovery')
 x.file.write_text(high); x.wait(4,3); time.sleep(.25); hear('new local failure'); x.stop()
for what in os.environ['CASES'].split(','):
 print('BEGIN',what)
 if what=='a':
  for version in ('head','base'): compare('live vs restart '+version,mixed(version,False),mixed(version,True))
 if what=='retained':
  for v in ['base','head','stable']: retained(v)

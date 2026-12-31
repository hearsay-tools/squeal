from pathlib import Path as P
import os,hashlib,json,random,time,subprocess as sp,sqlite3,shutil,signal,tempfile,traceback,contextlib,sys
T=P(os.environ['TMPDIR']);os.umask(0o077)
SCHEMA=P('test/contracts/store/schema.sql').read_text().split('-- database: code.sqlite')[1].split('-- database: lint.sqlite')[0]
now=time.monotonic
sleep=time.sleep
bad=[];paired={}
def test(label,x):
 print('CHECK',label,bool(x));
 if not x: bad.append(label)
def sha(b): return hashlib.sha1(f'blob {len(b)}\0'.encode()+b).hexdigest()
def sig(x): return hashlib.sha256(repr(x).encode()).hexdigest()[:14]
def wid(w): return hashlib.sha256(str(w).encode()).hexdigest()[:16]
def config(w,k=2,cov=False):
 (w/'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='app',include=['**/*.test.mjs'])],baseline=dict(onStart='lookup-only'),complexity=dict(enabled=True,threshold=k,include=['**/*.ts']),coverage=dict(enabled=cov))))
def src(i,n=12,d=0): return ''.join(f'export function m{j}(x){{return x+{i*1000+j+d}}}\n' for j in range(n))
def branchy(name): return f'export function {name}(x){{return x && x.y && x.z && x.w && x.a}}\n'
def fn(w,i): return w/f'src/p{i:04}.ts'
def files(w):return {str(p.relative_to(w)):sha(p.read_bytes()) for p in (w/'src').glob('*.ts')}
def git(w,*args):sp.run(['git',*args],cwd=w,check=True,stdout=sp.DEVNULL)
def commit(w):
 git(w,'add','-A');git(w,'-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','seed')
def sql(db,q,*args):
 with contextlib.closing(sqlite3.connect(db.as_uri()+'?mode=ro',uri=True,timeout=1)) as c:return c.execute(q,args).fetchall()
def normalize(x):
 if isinstance(x,list):return [normalize(v) for v in x]
 if isinstance(x,dict):return {k:normalize(v) for k,v in x.items() if k!='changedAt'}
 return x
class Repo:
 def __init__(s,v,n=440,m=15,cov=False,copy=None,meter=False):
  s.v=v;s.h=P(tempfile.mkdtemp(dir=T,prefix='w'));s.w=s.h/'a';w=s.w;s.child=None;s.peers=[]
  w.mkdir();git(w,'init','-qb','main');(w/'node_modules').mkdir();s.db=w/'.git/squeal/code.sqlite';s.log=s.h/'log';s.log.touch()
  if copy:
   shutil.copytree(copy/'src',w/'src');shutil.copy(copy/'squeal.config.json',w);shutil.copy(copy/'x.test.mjs',w)
  else:
   (w/'src').mkdir();config(w,2,cov);(w/'x.test.mjs').write_text("import test from 'node:test'; test('p',()=>{});")
   for i in range(n):fn(w,i).write_text(src(i,m))
   (w/'src/old.ts').write_text(branchy('ALREADY'))
  commit(w)
  if meter:
   s.db.parent.mkdir();
   with contextlib.closing(sqlite3.connect(s.db)) as c:
    c.executescript(SCHEMA+'''
    PRAGMA journal_mode=WAL;
    CREATE TABLE meter(k text, w text, r integer);
    CREATE TRIGGER begin_copy AFTER INSERT ON states WHEN NEW.worktree_id LIKE '% recount' AND NEW.check_id=1 AND NEW.measure='complexity' BEGIN INSERT INTO meter VALUES('copy', NEW.worktree_id,NEW.counted_at); END;
    CREATE TRIGGER published AFTER INSERT ON meta WHEN NEW.key LIKE 'pass:%' BEGIN INSERT INTO meter VALUES('publish',NEW.key,NEW.value);END;
    CREATE TRIGGER republished AFTER UPDATE ON meta WHEN NEW.key LIKE 'pass:%' BEGIN INSERT INTO meter VALUES('publish',NEW.key,NEW.value);END;''')
 def peer(s):
  w=s.h/f'p{len(s.peers)}';git(s.w,'worktree','add','-q','--detach',w,'main');(w/'node_modules').mkdir();s.peers.append(w);return w
 def cli(s,*args,w=None,payload=None,bg=False):
  h=str(s.h);env=dict(PATH=os.environ['PATH'],HOME=h,TMPDIR=h,XDG_RUNTIME_DIR=h,GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(T/s.v/'dist/cli/squeal.mjs'),SQUEAL_HOOK_DEBUG='1')
  cmd=[T/s.v/'squeal',*args];kw=dict(cwd=w or s.w,env=env)
  if bg:
   with s.log.open('ab') as log:return sp.Popen(cmd,**kw,stdout=log,stderr=log)
  r=sp.run(cmd,**kw,input=payload,text=True,capture_output=True,timeout=24)
  if r.returncode or r.stderr:print('CLI',args,r.returncode,r.stdout[:170],r.stderr[:300]);
  if r.returncode and args[0] not in ('status','code'):raise RuntimeError(args)
  return r.stdout
 def start(s):s.child=s.cli('daemon','.',bg=True)
 def end(s,kill=False):
  if s.child is not None:
   if s.child.poll() is None:
    if kill:s.child.kill()
    else:s.child.terminate()
   try:s.child.wait(5)
   except sp.TimeoutExpired:s.child.kill();s.child.wait()
   if kill:assert s.child.returncode==-9
   s.child=None
 def hook(s,e='post-tool-use'):
  event={'session-start':'SessionStart','post-tool-use':'PostToolUse','user-prompt-submit':'UserPromptSubmit'}[e]
  return s.cli('hook','codex',e,payload=json.dumps(dict(session_id='s1',cwd=str(s.w),source='startup',hook_event_name=event,tool_name='Read',tool_input=dict(file_path=str(fn(s.w,7))))))
 def rows(s,q,*args):return sql(s.db,q,*args)
 def cursor(s,w=None):return json.loads(s.rows('select value from meta where key=?','pass:'+wid(w or s.w))[0][0])
 def progress(s,when='staged',w=None):
  key=wid(w or s.w);until=now()+24
  while now()<until:
   try:
    if when=='gap':
     if s.rows('select 1 from meta where key=?','pass:'+key):return
    else:
     a=s.rows("select 1 from states where worktree_id=? and measure='complexity' limit 1",key+' recount')
     if a:return
   except sqlite3.OperationalError:pass
   sleep(.003)
  raise Exception(('missed',when,s.info()))
 def info(s):
  try:return s.rows('select worktree_id,measure,count(*) from states group by 1,2'),s.rows("select key,substr(value,1,80) from meta where key like 'pass:%'"),s.log.read_text()[-500:]
  except Exception:return s.log.read_text()[-700:]
 def rest(s,w=None,coverage=False):
  w=w or s.w;key=wid(w);expected=files(w);threshold=json.loads((w/'squeal.config.json').read_text())['complexity']['threshold'];until=now()+30;seen={}
  while now()<until:
   try:
    seen=dict(s.rows('select path,blob from files where worktree_id=?',key));cur=s.cursor(w)
    if expected==seen and cur['threshold']==threshold and not s.rows('select 1 from states where worktree_id=? limit 1',key+' recount') and (not coverage or s.rows('select 1 from meta where key=?','coverage:'+key)):
     sleep(.22)
     return
   except (sqlite3.OperationalError,IndexError):pass
   sleep(.06)
  raise Exception(('rest deadline',len(expected),len(seen),list(set(expected.items())^set(seen.items()))[:4],s.info()))
 def read(s,w=None):
  w=w or s.w;k=wid(w);q=s.rows
  fs=q('select path,blob,language,counter_version,size,too_big from files where worktree_id=? order by path',k)
  counts=q('select f.path,c.blob,c.language,c.counter_version,c.functions,c.errors from files f join counts c using(blob,language,counter_version) where worktree_id=? order by path',k)
  states=q('select path,qualified_name,occurrence,measure,outcome,value,threshold,blob from states join checks on check_id=id where worktree_id=? order by 1,2,3,4',k)
  cur=s.cursor(w);rev=cur.pop('revision');hist=q('select path,qualified_name,kind,from_outcome,to_outcome,revision from transitions t join checks c on check_id=c.id where worktree_id=? order by t.id',k)
  badrev=q('select count(*) from states where worktree_id=? and (changed_at>counted_at or counted_at>? or edited_revision>?)',k,rev,rev)[0][0]
  leftovers=[q(f'select count(*) from {t} where worktree_id=?',k+' recount')[0][0] for t in ('states','files','transitions')]
  code=json.loads(s.cli('code','--json',w=w));status=json.loads(s.cli('status','--json',w=w))['code'];print('READ',s.v,w.name,'rev',rev,len(fs),len(states),'code',len(code.get('functions',[])),str(status)[:220],'transitions',len(hist),hist[:3],'left',leftovers)
  test('integrity '+s.v,not badrev and not any(leftovers) and len(counts)==len(fs) and len(states)>0 and q('pragma quick_check')==[('ok',)] and code.get('available') and not status['pending'] and status['over']==sum(a[3:5]==('complexity','fail') for a in states))
  return dict(files=fs,counts=counts,states=states,cursor=cur,code=normalize(code),status={a:b for a,b in status.items() if a not in ['since','sinceRegistration']})
 def compare(s,label,w=None,coverage=False):
  w=w or s.w;s.rest(w,coverage);data=s.read(w);fresh=Repo(s.v,copy=w)
  try:
   fresh.start();fresh.rest(coverage=coverage);ref=fresh.read()
   match(label+' fresh '+s.v,data,ref)
   if label=='random-first':
    with contextlib.closing(sqlite3.connect(':memory:')) as c,contextlib.closing(sqlite3.connect(fresh.db.as_uri()+'?mode=ro',uri=True)) as srcdb:
     srcdb.backup(c);c.execute("update states set value=99 where check_id=(select min(id) from checks) and measure='complexity'")
     planted=c.execute('select path,qualified_name,occurrence,measure,outcome,value,threshold,blob from states join checks on check_id=id where worktree_id=? order by 1,2,3,4',(wid(fresh.w),)).fetchall()
     test('planted fault '+s.v,len(planted)==len(ref['states']) and sum(a!=b for a,b in zip(planted,ref['states']))==1 and diff(dict(ref,states=planted),ref)==['states'])
  finally:fresh.end()
  if label in paired:match(label+' base-head',data,paired.pop(label))
  else:paired[label]=data

def diff(a,b):return [k for k in a if a[k]!=b[k]]
def match(label,a,b):
 print('COMPARE',label,sig(a),sig(b),diff(a,b));test(label,not diff(a,b))
 for k in diff(a,b):
  if isinstance(a[k],list):print(k,len(a[k]),len(b[k]),str(next(((x,y) for x,y in zip(a[k],b[k]) if x!=y),None))[:300])
  else:print(k,str(a[k])[:400],str(b[k])[:400])
def changes(w,rng,j):
 a,b,c,d,e,f=rng.sample(range(220+j*45,265+j*45),6)
 fn(w,a).write_text(src(a,d=31)+branchy(f'new{j}'))
 fn(w,b).unlink();fn(w,c).rename(w/f'src/name{j}.ts')
 mid=w/f'src/moving{j}.ts';fn(w,d).rename(mid);mid.rename(w/f'src/moved{j}.ts')
 fn(w,e).write_text(src(e,d=5));fn(w,e).write_text(src(e,d=12))
 (w/f'src/add{j}.ts').write_text(src(f,3,d=41))
 print('random',j,a,b,c,d,e,f)
def bulk(w,rng,j):
 for i in rng.sample(range(200),180):fn(w,i).write_text(src(i,18,d=80*j))
def random_case(s):
 rng=random.Random(1261);w=s.w;peer=s.peer()
 git(w,'switch','-qc','other');fn(w,420).write_text(branchy('fromOther'));commit(w);git(w,'switch','-q','main')
 s.start();s.progress();changes(w,rng,0);print('during1',s.info());p=s.cli('start',w=peer,bg=True)
 s.compare('random-first');print('peer rc',p.wait(10));s.compare('peer',peer)
 for j in [1,2]:
  bulk(w,rng,j);s.progress();changes(w,rng,j)
  if j==1:git(w,'switch','-q','other')
  if j==2:config(w,3)
  print('during',j,s.info());s.compare('later'+str(j))
def session(s):
 w=s.w;messages=[s.hook('session-start')];print('registered',messages[0][:280]);s.progress();(w/'src/new.ts').write_text(branchy('INTRODUCED'));print('session phase',s.info());s.rest()
 def drain():
  for h in ['post-tool-use','user-prompt-submit','post-tool-use','post-tool-use']:
   sleep(.26);messages.append(s.hook(h));print('news',messages[-1][:650])
 drain();s.read();bulk(w,random.Random(655),2);s.progress();(w/'src/late.ts').write_text(branchy('LATER'));print('later phase',s.info());s.rest();drain();s.read();
 print('views',s.rows('select path,qualified_name,told from views join checks on check_id=id limit 12'))
 print('session totals',s.v,{n:sum(n in x for x in messages) for n in ('ALREADY','INTRODUCED','LATER')})
 for n,expected in [('ALREADY',0),('INTRODUCED',1),('LATER',1)]:test(s.v+' '+n,sum(x.count(n) for x in messages)==expected)
 s.cli('stop','--until-start')
def crash(s,phase):
 s.start();s.progress(phase);s.end(True);k=wid(s.w);print('kill',phase,s.info());live=s.rows('select count(*) from states where worktree_id=?',k)[0][0];stage=s.rows('select count(*) from states where worktree_id=?',k+' recount')[0][0];cursor=bool(s.rows('select 1 from meta where key=?','pass:'+k));cov=bool(s.rows('select 1 from meta where key=?','coverage:'+k));print('KILL',phase,live,stage,cursor,cov)
 test('cut '+phase+' '+s.v,(not cov and (live>0 and cursor if phase=='gap' else not live and not cursor and stage>0)))
 print('stopped cli',s.cli('code','--json')[:310]);fn(s.w,45).write_text(branchy('afterRestart'));s.start();s.compare('kill-'+phase,coverage=True)
def mixed(s):
 for i,v in enumerate(['stamp','head','stamp','head']):
  s.v=v;fn(s.w,11).write_text(src(11,d=i*10)+(branchy('mixed') if i%2 else ''));s.start();s.compare('mixed'+str(i));s.end()
def perf(s):
 roots=[s.w,s.peer(),s.peer()];s.start();s.progress();start=now();others=[s.cli('start',w=w,bg=True) for w in roots[1:]]
 for j in range(3):
  for w in roots:fn(w,300+j).write_text(src(300+j,20,d=73))
  sleep(.13)
 print('other starts',[x.wait(20) for x in others]);
 for w in roots:s.rest(w)
 io=dict(line.split(': ') for line in P('/proc',str(s.child.pid),'io').read_text().splitlines());print('METER',s.v,'elapsed from stage',round(now()-start,2),'daemon io',io,'starts and publishes',s.rows('select k,w,count(*) from meter group by 1,2'),'cursor',s.rows("select w,json_extract(r,'$.revision') from meter where k='publish'"))
 for w in roots:
  x=s.read(w);test('perf '+s.v+w.name,len(x['files'])==1101 and len(x['states'])==22001)
def serial(s):
 def snapshot(x,race):
  x.start()
  if race:x.progress()
  else:x.rest()
  changes(x.w,random.Random(1261),0);x.rest();out=x.read();key=wid(x.w)
  for table in ['files','states','counts','checks','transitions','meta','views','coverage','coverage_parts']:
   data=[]
   for row in x.rows('select * from '+table):
    if table=='meta':
     k,v=row
     if k.startswith('recount:'):
      obj=json.loads(v);obj.pop('at',None);v=json.dumps(obj,sort_keys=True)
     row=(k.replace(key,'wt'),v)
    if table=='counts':row=row[:-1]
    if table=='states':row=row[:-1]+(row[-1]!=None,)
    if table=='transitions':row=row[:-1]
    data.append(tuple('wt' if a==key else a for a in row))
   out['all '+table]=sorted(data,key=repr)
  print('full',x.v,race,[(k,len(v),sig(v)) for k,v in out.items() if k.startswith('all ')])
  return out
 a=snapshot(s,True);ref=Repo(s.v)
 try:b=snapshot(ref,False)
 finally:ref.end()
 match('all tables overlap-serial '+s.v,a,b)
for name,op,options in [('serial',serial,{}),('session',session,dict(n=600,m=24)),('edits',random_case,dict()),('middle',lambda s:crash(s,'staged'),dict(cov=True)),('between',lambda s:crash(s,'gap'),dict(cov=True)),('perf',perf,dict(n=1100,m=20,meter=True)),('versions',mixed,dict(n=95))]:
 for v in (['stamp'] if name=='versions' else ['base','head']):
  print('BEGIN',name,v);s=Repo(v,**options)
  try:op(s)
  except Exception:
   traceback.print_exc();bad.append(name+' '+v);print(s.info()) 
  finally:s.end()
print('review recorded',bad)
sys.exit(bool(bad))

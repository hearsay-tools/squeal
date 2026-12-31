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
  return s.cli('hook','codex',e,payload=json.dumps(dict(session_id=getattr(s,'sid','s1'),cwd=str(s.w),source='startup',hook_event_name=event,tool_name='Read',tool_input=dict(file_path=str(fn(s.w,7))))))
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
  names=[(x['path'],x['qualifiedName'],x['changedAt']) for x in code['functions']];print('ordered',names[:16])
  test('order and provenance '+s.v,names==sorted(names,key=lambda x:(-x[2],x[0])) and sorted(names)==q("select path,qualified_name,changed_at from states join checks on check_id=id where worktree_id=? and measure='complexity' and outcome='fail' order by 1,2,3",k))
  code['functions'].sort(key=lambda x:(x['path'],x['qualifiedName']))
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
 rng=random.Random(3101261);w=s.w;peer=s.peer()
 git(w,'switch','-qc','other');fn(w,420).write_text(branchy('fromOther'));commit(w);git(w,'switch','-q','main')
 s.start();s.progress();changes(w,rng,0);print('during1',s.info());p=s.cli('start',w=peer,bg=True)
 s.compare('random-first');print('peer rc',p.wait(10));s.compare('peer',peer)
 for j in [1,2]:
  bulk(w,rng,j);s.progress();changes(w,rng,j)
  if j==1:git(w,'switch','-q','other')
  if j==2:config(w,3)
  print('during',j,s.info());s.compare('later'+str(j))
def serial(s):
 def snapshot(x,race):
  x.start()
  if race:x.progress()
  else:x.rest()
  changes(x.w,random.Random(3012261),0);x.rest();out=x.read();key=wid(x.w)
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
 if s.v=="base":print("base overlap vs serial (known different history)",diff(a,b));return
 match('all tables overlap-serial '+s.v,a,b)
PASS='export function TRANSIENT(x){return x}\n'
FAIL=branchy('TRANSIENT')
def wait_for(label,read,seconds=28):
 until=now()+seconds
 while now()<until:
  try:
   x=read()
   if x:return x
  except (sqlite3.OperationalError,IndexError):pass
  sleep(.004)
 raise RuntimeError('missed '+str(label))
def main(s):return s.db.with_name('store.sqlite')
def ledger(s):
 return [(r,len(json.loads(c)),[(i['path'],str(i['oldHash'])[:8],str(i['newHash'])[:8]) for i in json.loads(c) if i['path'] in ['squeal.config.json','src/A.ts']]) for r,c in sql(main(s),'select number,changes from revisions where worktree_id=? order by number',wid(s.w))]
def rev(s):
 return sql(main(s),'select coalesce(max(number),0) from revisions where worktree_id=?',wid(s.w))[0][0]
def broad(w,j):
 for i in range(160):fn(w,i).write_text(src(i,80,d=11*j))
def stage(s):
 return s.rows("select counted_at,outcome,value,substr(blob,1,8) from states join checks on check_id=id where worktree_id=? and qualified_name='TRANSIENT' and measure='complexity'",wid(s.w)+' recount')
def cursor(s):
 try:return s.cursor()['revision']
 except IndexError:return -1
def view(s):return s.rows("select qualified_name,told from views join checks on check_id=id where worktree_id=?",wid(s.w))
def reg(s):
 print('registered',s.hook('session-start')[:600]);wait_for('consumer',lambda:sql(main(s),'select registered_at from consumers where worktree_id=? and session_id like ?',wid(s.w),'%'+getattr(s,'sid','s1')+'%'),5)
def sample(s,from_rev,mode,survive=False):
 wait_for('cursor',lambda:cursor(s)>from_rev);first=cursor(s);history=ledger(s);h1=s.hook();v1=view(s)
 print('FIRST',s.v,mode,'cursor',first,'ledger',history,'hook',repr(h1[:1150]),'views',v1)
 code=json.loads(s.cli('code','--json'));status=json.loads(s.cli('status','--json'))['code'];print('interim',s.v,mode,[(f['qualifiedName'],f['changedAt']) for f in code['functions']],status)
 s.rest();h2=s.hook();sleep(.22);h3=s.hook('user-prompt-submit');h4=s.hook();msgs=[h1,h2,h3,h4]
 print('AFTER',s.v,mode,'hook2',repr(h2[:1050]),'drain',repr(h3[:500]),repr(h4[:500]),'views',view(s))
 print('ledger final',ledger(s));data=s.read();label=s.v+' '+mode+' '
 test(label+'final states',len(data['code']['functions'])==1+survive and any(row[1]=='TRANSIENT' and row[4]==('fail' if survive else 'pass') and row[5]==(5 if survive else 1) for row in data['states']))
 test(label+'repair already recorded',survive or any(h==sha(PASS.encode())[:8] and o==sha(FAIL.encode())[:8] for _,_,ed in history for _,o,h in ed))
 if survive:
  test(label+'once',sum(h.count('FAIL complexity: TRANSIENT') for h in msgs)==1 and sum(h.count('TRANSIENT') for h in msgs)==1 and 'PASS complexity:' not in ''.join(msgs))
 else:
  for i,h in enumerate(msgs):test(label+'honest hook '+str(i+1),'TRANSIENT' not in h and '2 functions over 2' not in h and 'FAIL complexity:' not in h and 'PASS complexity:' not in h)
 test(label+'current CLI',sorted(f['qualifiedName'] for f in code['functions'])==(['ALREADY','TRANSIENT'] if survive else ['ALREADY']) and status['over']==1+survive)
 if mode in ['B1','three','survive']:
  test(label+'broad',len([1 for _,n,_ in history if n>=160])>=(3 if mode=='three' else 2) and first==history[-1][0])
  test(label+'first ledger failure',any(h==sha(FAIL.encode())[:8] for _,_,ed in history for _,_,h in ed))
def stale(s,mode='B1'):
 w=s.w;reg(s);s.rest();print('seed',s.hook()[:500]);sleep(.1);before=s.hook();print('baseline',before[:250]);start=now()
 test(s.v+' '+mode+' quiet baseline','complexity' not in before.lower())
 target=w/'src/A.ts';target.write_text(FAIL);broad(w,1)
 s.progress();print('A staging',now()-start,s.info(),stage(s))
 if mode=='three':
  broad(w,2);wait_for('second broad staging',lambda:s.rows('select 1 from states where worktree_id=? and counted_at=2 limit 1',wid(w)+' recount'));print('B staging',now()-start,s.info(),stage(s))
 if mode!='survive':target.write_text(PASS)
 broad(w,3 if mode=='three' else 2)
 sample(s,0,mode,mode=='survive')
def toggle(s,enabled):
 c=s.w/'squeal.config.json';data=json.loads(c.read_text());data['complexity']['enabled']=enabled;old=rev(s);c.write_text(json.dumps(data));wait_for('policy rev',lambda:rev(s)>old);print('policy',enabled,ledger(s));
 if not enabled:sleep(.7);print('disabled',s.cli('code','--json')[:220])
def fill(s,mode):
 root=s.w;target=root/'src/A.ts';target.write_text(PASS);commit(root)
 if mode=='recreate':s.w=s.peer();target=s.w/'src/A.ts'
 if mode=='entry':target.write_text(FAIL)
 if mode=='kill':
  s.start();s.progress();reg(s)
 else:reg(s)
 if mode=='early':
  sleep(.42);print('early point',cursor(s),s.info());target.write_text(FAIL)
 else:s.progress()
 print('initial phase',s.v,mode,s.info(),'cursor',cursor(s),'staged',stage(s));test(s.v+' '+mode+' before fill',cursor(s)<0)
 if mode=='both':
  old=rev(s);target.write_text(FAIL);wait_for('bad revision',lambda:rev(s)>old);print('bad recorded',ledger(s),'cursor',cursor(s),'stage',stage(s))
 elif mode=='kill':
  s.end(True);print('killed',s.info());test('no cursor at kill '+s.v,cursor(s)<0);target.write_text(FAIL);s.start()
 elif mode in ['toggle','retained']:
  if mode=='retained':s.rest();print('seed',s.hook()[:500]);print('quiet',s.hook()[:300])
  toggle(s,False);old=rev(s);target.write_text(FAIL);wait_for('edit while off',lambda:rev(s)>old);toggle(s,True)
 elif mode=='recreate':
  s.cli('stop');git(root,'worktree','remove','--force',s.w);git(root,'worktree','add','-q','--detach',s.w,'main');(s.w/'node_modules').mkdir();s.sid='s2';reg(s);sleep(.4);target.write_text(FAIL)
 if mode!='both':wait_for('first fill of over-limit version',lambda:any(r[1]=='fail' for r in stage(s)))
 old=cursor(s);print('repair point',s.v,mode,'cursor',old,'stage',stage(s),'ledger',ledger(s),'views',view(s));test(s.v+' '+mode+' expected prior pass',(old>=0)==(mode=='retained'))
 target.write_text(PASS);broad(s.w,7);sample(s,old,mode)
for name in ['B1','three','survive','both','early','entry','toggle','retained','recreate','kill','serial','random']:
 for v in ['base','head']:
  print('BEGIN',name,v,now());cold=name not in ['B1','three','survive','serial','random'];s=Repo(v,**(dict(n=650,m=44) if cold else {}))
  try:
   if name=='serial':serial(s)
   elif name=='random':random_case(s)
   elif cold:fill(s,name)
   else:stale(s,name)
  except Exception:
   traceback.print_exc();bad.append(name+' '+v);print(s.info())
  finally:
   if name not in ['serial','random']:
    try:s.cli('stop','--until-start')
    except Exception:traceback.print_exc()
   s.end()
print('review recorded',bad)
sys.exit(bool(bad))

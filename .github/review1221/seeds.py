import read as r,json,sys,random,subprocess as sp,sqlite3,contextlib,shutil,hashlib,time
from read import put,git,body,modules
T='t.test.mjs'; U='u.test.mjs'; V='v.test.mjs'; sources=['left','right','other']; fixed=[x+'.mjs' for x in sources]+['signal.txt']; planted=False
def cli(t,*args):
 p=sp.run([*r.cmd,*args],cwd=t,env=r.env,capture_output=True,text=True,timeout=40)
 if p.returncode not in [0,1,3]:print('ERROR',t.name,args,p.returncode,p.stdout[:140],p.stderr[:220]);raise ValueError(args)
 if '--json' in args:return p.returncode,json.loads(p.stdout)
 print('CALL',t.name,args,p.returncode,p.stdout[:120]);return p.returncode
def rows(t,root,label):
 with contextlib.closing(sqlite3.connect(f'file:{root}/.git/squeal/store.sqlite?mode=ro',uri=True)) as db:
  rows=db.execute('''select k.path,substr(w.root,-1),t.updated_at,length(t.closure_paths),substr(k.key,1,8),substr(p.key,1,8),k.revision,substr(t.closure_paths,-72) from test_file_keys k join worktrees a on a.id=k.worktree_id left join test_files t using(project,path) left join worktrees w on w.id=t.updated_by left join test_file_keys p on p.worktree_id=t.updated_by and p.project=k.project and p.path=k.path where a.root=? order by 1''',(str(t),)).fetchall()
 size=sum(x[3] or 0 for x in rows);print('ROWS',*label,t.name,size,rows);assert size>4<<20
 return int(any(x[1]!=t.name and x[4]!=x[5] for x in rows))
def verdict(t,name,w):
 code,j=cli(t,'status',*(['--wait=10000'] if w else []),name,'--json');s=j['selection']
 return code,s['complete'],s.get('reason'),sorted((x['project'],x['path'],x['state'],x.get('verdict')) for x in s['testFiles'])
def read(t,names,label):
 d={}
 for f in names+[T,U,V]:
  d['s:'+f]=verdict(t,f,False);d['w:'+f]=verdict(t,f,True)
 code,j=cli(t,'impact',*names,'--json');d['i']=code,j.get('stale') is not None,sorted((x['path'],sorted((y['project'],y['path'],sorted(y['mechanisms'])) for y in x['tests'])) for x in j.get('named',[]))
 for name in ['works','u','pad']:
  code,j=cli(t,'why',name,'--json');k=j.get('knownState') or {};d['y:'+name]=code,j.get('check'),k.get('outcome'),k.get('validity')
 print('OUT',*label,t.name,json.dumps(d,separators=(',',':')));return d
def compare(x,y):return {k:(x.get(k),y.get(k)) for k in set(x)|set(y) if x.get(k)!=y.get(k)}
def fresh(t,label):
 f=r.H/('fresh'+str(label[2])+t.name);shutil.copytree(t,f,symlinks=True,ignore=shutil.ignore_patterns('.git','node_modules'));git(f,'init','-qb','main');git(f,'add','.');git(f,'commit','-qm','fresh');modules(f);cli(f,'warmup');return f
def run(seed,side):
 global planted
 r.cmd=[r.D/(side+'-bin')];rng=random.Random(seed);r.make(2,side[0]+str(seed));a,b=r.A,r.B;trees=[a,b];rng.shuffle(sources_local:=sources.copy());result={};left=0
 for t,target in zip(trees,sources_local):
  put(t,T,body(target)+'//'+str(seed));put(t,V,"test('pad',()=>{});//"+t.name);git(t,'add','.');git(t,'commit','-qm','variant');cli(t,'warmup')
 for i in range(5):
  t=rng.choice(trees);target=rng.choice(sources);label=(side,seed,i);print('STEP',*label,t.name,target)
  if i==1:
   target=sources_local[trees.index(t)];put(t,target+'.mjs',"export default '"+('bad' if target=='left' else 'good')+"'; //flip");cli(t,'status','--wait=10000',T,'--json')
  elif i==2:
   put(t,'added.mjs',"export default '"+rng.choice(['good','bad'])+"'");put(t,T,body('added'));git(t,'add','.');git(t,'commit','-qm','add');cli(t,'status','--wait=10000',T,'--json')
  elif i==3:
   t=next(x for x in trees if (x/'added.mjs').exists());put(t,T,body(target));(t/'added.mjs').unlink();cli(t,'status','--wait=10000',T,'--json')
  elif i==4:
   for x in trees:cli(x,'stop')
   for x in reversed(trees):cli(x,'start');cli(x,'status','--wait=10000',T,U,V,'--json')
  for x in trees:
   put(x,U,"test('u',()=>{});//"+x.name+str(i));cli(x,'status','--wait=10000',U,T,V,'--json');left+=rows(x,a,label)
   names=fixed+(['added.mjs'] if (x/'added.mjs').exists() else []);got=read(x,names,label);f=fresh(x,label);rows(f,f,label);want=read(f,names,label);cli(f,'stop');diff=compare(got,want);print('DIFF',*label,x.name,diff);result[i,x.name]=got
   if side=='head' and not planted and not diff:
    fault=dict(got);fault['w:signal.txt']=(3,True,'unmatched',[]);caught=compare(fault,want);print('PLANT',caught);assert list(caught)==['w:signal.txt'];planted=True
 for x in trees:cli(x,'stop')
 print('LEFT',side,seed,left);return result
for seed in range(int(sys.argv[2]),int(sys.argv[2])+2):
 base=run(seed,'base');head=run(seed,'head')
 for k in head:print('BASE',seed,k,compare(head[k],base[k]))
assert planted

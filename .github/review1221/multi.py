import read as r,sys,time,json,subprocess as sp,concurrent.futures as cf
from read import sq,put,sql,wait,git,hook
T='t.test.mjs'; U='u.test.mjs'; names=('left.mjs','right.mjs','signal.txt',T)
def rows(label,t):
 data=sql('''select k.project,k.path,substr(w.root,-1),t.updated_at,length(t.closure_paths),substr(k.key,1,10),substr(p.key,1,10),k.revision,substr(t.closure_paths,-72) from test_file_keys k join worktrees a on a.id=k.worktree_id left join test_files t using(project,path) left join worktrees w on w.id=t.updated_by left join test_file_keys p on p.worktree_id=t.updated_by and p.project=k.project and p.path=k.path where a.root=? and k.path not like 'z%' order by 2,1''',str(t));print('ROW',label,t.name,sum(x[4] or 0 for x in data),data);return data
def ask(t,f,w):
 p=sp.run([*r.cmd,'status',*(['--wait=12000'] if w else []),f,'--json'],cwd=t,env=r.env,capture_output=True,text=True,timeout=25)
 try:j=json.loads(p.stdout)['selection']
 except Exception:return (p.returncode,p.stdout[:150],p.stderr[:150])
 return (p.returncode,j['complete'],j.get('reason',''),[(x['project'],x.get('verdict'),x.get('state')) for x in j['testFiles']])
def check(t,label):
 rows(label,t)
 for f in names:print('PAIR',label,t.name,f,*[ask(t,f,w) for w in (False,True)])
def touch(t,label):put(t,U,"test('u',()=>{});//"+label+t.name);wait(t,U)
def original():
 r.make();a,b=r.A,r.B;sq(a,'warmup');rows('initial',a);wait(a,'left.mjs');hook(a,'session-start');sq(b,'start');wait(b,T);rows('peer',a);put(a,U,"test('u',()=>{});//edited");wait(a,U);check(a,'B1');check(b,'peer-written');touch(b,'own');check(b,'own');check(a,'peer-written')
 for t in (a,b):sq(t,'stop')
def change():
 r.make();a,b=r.A,r.B;both=(a/'vitest.config.mjs').read_text();one=both.replace("'t.test.mjs'","'no.test.mjs'")
 for t in [a,b]:
  put(t,'v.test.mjs',"test('v',()=>{});//"+t.name);put(t,'vitest.config.mjs',one);sq(t,'warmup');wait(t,T)
 for i,stage in enumerate(('before','join','leave')):
  if i:
   for t in [a,b]:put(t,'vitest.config.mjs',both if stage=='join' else one);wait(t,T);rows(stage+'-change',t)
  for t in [a,b]:touch(t,stage);check(t,stage)
 for t in (a,b):sq(t,'stop')
def partial():
 r.make();a,b=r.A,r.B
 for t in (a,b):
  for i in range(1020): (t/f'z{i}.test.mjs').write_text("test('pad',()=>{});")
  git(t,'add','.');git(t,'commit','-qm','long');sq(t,'start');wait(t,T);rows('big',t)
 for t in (a,b):
  f='right.mjs';put(t,f,"export default 'bad'; //only right "+t.name)
  # The first publication updates just right's revision. Read during the cut and once settled.
  time.sleep(.15)
  with cf.ThreadPoolExecutor(8) as pool:
   fut=[(x,w,pool.submit(ask,t,x,w)) for x in names for w in (False,True)]
   for pause in [0,.08,.2,.3,.5]:
    time.sleep(pause);rows('cut',t)
   for x,w,q in fut:print('FIRST',t.name,x,w,q.result())
  wait(t,T);check(t,'whole')
 for t in (a,b):sq(t,'stop')
for fn in [original,change,partial]:
 r.D=r.Path(r.os.environ['TMPDIR'])/fn.__name__[:2];r.D.mkdir();fn()

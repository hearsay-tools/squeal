"""Second reviewer of beta.267: how long a wait by name lasts while a program writes all the time in
an ignored folder that one test lists. Two phases: no edit at all, and an edit every 7 s."""
from w import *
import threading
A='test/target.test.mjs';E='test/scratch.test.mjs';N=1600
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),lint=dict(enabled=False))
files={f'test/wide/t{i}.test.mjs':f"import {{it}} from 'vitest'; it('t{i}',()=>{{}});\n" for i in range(N)}
def target(x):return T+f"it('target',()=>{{if({str(x%2==1).lower()})throw Error('wrong {x}')}});\n"
files[A]=target(0);files[E]=T+"it('scratch',()=>{readdirSync('scratch',{recursive:true})});\n"
files['scratch/keep']='';files['.gitignore']='node_modules\n.tmp\n'
label=sys.argv[1];s=World('waits',files,conf,label=label);(s.trees[0]/'scratch/.tmp').mkdir()
def put(p,t):
 f=s.trees[0]/p;n=s.b/'new';n.write_text(t);n.rename(f)
stop=threading.Event();churn=threading.Event();rows=[];now=dict(x=0,at=0)
def churner():
 k=0
 while not stop.is_set():
  if churn.is_set():
   k+=1;d=s.trees[0]/'scratch/.tmp'/f'p{k%5}'
   if d.exists():shutil.rmtree(d)
   else:d.mkdir();(d/'x.mjs').write_text(str(k))
  stop.wait(.12)
def waiter(until):
 while time.time()<until:
  x=now['x'];t=time.time();c,o,e,took=s.sq('status','--json','--wait=40000',A)
  try:j=json.loads(o).get('selection') or {}
  except ValueError:j={}
  rows.append(dict(x=x,same=x==now['x'],t=t,took=round(took,1),code=c,reason=j.get('reason'),waits=j.get('waitsFor'),outcome=j.get('outcome')))
  if x==now['x'] and c in(0,1):check(c==x%2,'answer',x,c) if c!=x%2 else None
  time.sleep(.1)
def tell(name,got):
 took=sorted(r['took'] for r in got);open_=[r for r in got if r['code']==3]
 log('WAITS',label,name,'n',len(took),'median',took[len(took)//2],'90%',took[len(took)*9//10],'over 5 s',sum(t>5 for t in took),'over 10 s',sum(t>10 for t in took),'longest',took[-5:],'no verdict',len(open_),[{k:r[k] for k in('took','reason','waits','outcome')} for r in open_][:3])
try:
 s.start();assert s.until({A:'pass'},400,every=1) is not None
 t=time.monotonic()
 while time.monotonic()-t<400 and sum(v=='pass' for v in s.store().values())<N+2:time.sleep(1)
 log('SEEDED');time.sleep(5);threading.Thread(target=churner).start();churn.set();time.sleep(2)
 for name,length,edits in (('no edit',45,False),('edits',70,True)):
  rows.clear();end_=time.time()+length;pool=[threading.Thread(target=waiter,args=(end_,)) for _ in range(2)];[p.start() for p in pool]
  seen=[]
  while time.time()<end_:
   if edits:
    now['x']+=1;put(A,target(now['x']));seen.append(s.until({A:'fail' if now['x']%2 else 'pass'},30))
   time.sleep(max(0,min(7,end_-time.time())))
  [p.join() for p in pool];tell(name,list(rows))
  first=sorted(rows,key=lambda r:r['t'])[:2];rest=[r for r in rows if r not in first];log('WAITS',label,name,'first two',[r['took'] for r in first])
  for part,got in (('own file edited meanwhile',[r for r in rest if not r['same']]),('own file not edited',[r for r in rest if r['same']])):
   if got:tell(name+', '+part,got)
  log('RAW',name,[(round(r['t']-rows[0]['t'],1),r['took'],r['code'],r['same']) for r in rows])
  if edits:log('STORED',label,seen)
 churn.clear();time.sleep(1);log('CALM',s.sq('status','--wait=40000',A)[3])
 cmds={}
 for l in (s.b/'git.log').read_text().splitlines():
  a=l.split(' ',2)[2].split()
  while a and a[0].startswith('-'):a=a[2 if a[0] in('-C','-c') else 1:]
  cmds[a[0] if a else '?']=cmds.get(a[0] if a else '?',0)+1
 log('CALLS',cmds)
except Exception:traceback.print_exc();bad.append('exception');s.dump()
finally:stop.set();log('STOP',s.sq('stop')[:2])
end()

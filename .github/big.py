"""Second reviewer of beta.267: how soon an edit's own test is told in a large project,
with nobody asking, with plain questions, and with somebody who waits for it by name."""
from w import *
import threading
N=int(sys.argv[1]);conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),lint=dict(enabled=False))
A='test/target.test.mjs'
files={f'src/m{i}.mjs':''.join(f"import './m{j}.mjs';\n" for j in range(i+1,min(i+4,60)))+f'export const v={i};\n' for i in range(60)}
files.update({f'test/wide/t{i}.test.mjs':f"import {{it}} from 'vitest'; import '../../src/m{i%20}.mjs'; it('t{i}',()=>{{}});\n" for i in range(N)})
def target(x):return T+f"it('target',()=>{{if({str(x%2==1).lower()})throw Error('wrong {x}')}});\n"
files[A]=target(0);s=World('big',files,conf,label='head')
def put(p,t):
 f=s.trees[0]/p;n=s.b/'new';n.write_text(t);n.rename(f)
stop=threading.Event();rows=[];now=dict(x=0)
def ask(wait):
 while not stop.is_set():
  x=now['x'];t=time.time();c,o,e,took=s.sq('status','--json',*(['--wait=40000'] if wait else []),A)
  if x==now['x']:
   early='"othersListed":false' in o.replace(' ','');rows.append((x,wait,c,early,time.time()))
   if c in(0,1):check(c==x%2,f'answer at {x}',c) if c!=x%2 else None
  stop.wait(.1)
try:
 s.start();assert s.until({A:'pass'},400,every=1) is not None
 t=time.monotonic()
 while time.monotonic()-t<900 and sum(v=='pass' for v in s.store().values())<N+1:time.sleep(2)
 log('SEEDED',sum(v=='pass' for v in s.store().values()));time.sleep(8);x=0
 for arm in ('nobody','plain','wait','nobody','plain','wait'):
  stop.clear();pool=[]
  if arm!='nobody':pool=[threading.Thread(target=ask,args=(arm=='wait',))];pool[0].start();time.sleep(1)
  took=[];first=[]
  for _ in range(8):
   x+=1;put(A,target(x));at=time.time();now['x']=x
   took.append(s.until({A:'fail' if x%2 else 'pass'},60,every=.03));time.sleep(4)
   got=[(round(r[4]-at,1),r[3]) for r in rows if r[0]==x and r[2] in(0,1)];first.append(got[0] if got else None)
  stop.set();[p.join() for p in pool]
  log('ARM',arm,'stored',took,'median',sorted(v if v is not None else 99 for v in took)[len(took)//2],'first answer',first)
  check(None not in took,f'{arm} told')
 log('CPU',sum(map(int,Path(f"/proc/{sp.run(['pgrep','-f','squeal.*daemon'],capture_output=True,text=True).stdout.split()[0]}/stat").read_text().rsplit(')',1)[1].split()[11:13]))/100)
except Exception:traceback.print_exc();bad.append('exception');s.dump()
finally:stop.set();log('STOP',s.sq('stop')[:2])
end()

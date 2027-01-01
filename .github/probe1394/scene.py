"""032-1394. A program writes 8 times a second in an ignored folder that one test lists, with a quick and a slow git.
Does the result of an edit of another test get stored?"""
import w
w.GIT=w.GIT.replace('esac','lag) sleep 0.15;; esac',1)
from w import *
import threading
A='test/target.test.mjs';E='test/scratch.test.mjs';N=int(os.environ.get('N','1600'));FILE=len(sys.argv)>2
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),lint=dict(enabled=False))
files={f'test/wide/t{i}.test.mjs':f"import {{it}} from 'vitest'; it('t{i}',()=>{{}});\n" for i in range(N)}
def target(x):return T+f"it('target',()=>{{if({str(x%2==1).lower()})throw Error('wrong {x}')}});\n"
files[A]=target(0);files[E]=T+"it('scratch',()=>{readdirSync('scratch',{recursive:true})});\n"
files['test/filed.test.mjs']=T+"it('filed',()=>{readFileSync('scratch/log.txt')});\n";files['scratch/log.txt']='0'
files['scratch/keep']='';files['.gitignore']='node_modules\n.tmp\n'
label=sys.argv[1];s=World('file' if FILE else 'scene',files,conf,label=label);(s.trees[0]/'scratch/.tmp').mkdir()
trace=s.b/'trace';trace.write_text('')
def cpu():
 out=0
 for d in Path('/proc').glob('[0-9]*'):
  try:
   c=(d/'cmdline').read_bytes().split(b'\0');v=(d/'stat').read_text().rsplit(')',1)[1].split()
   if any(x in(b'daemon',b'--serve-live-inherited') or b' daemon ' in x for x in c):out+=(int(v[11])+int(v[12]))/100
  except OSError:pass
 return out
def put(p,t):
 f=s.trees[0]/p;n=s.b/'new';n.write_text(t);n.rename(f)
stop=threading.Event();churn=threading.Event()
def churner():
 k=0
 while not stop.is_set():
  if churn.is_set():
   k+=1
   if FILE:(s.trees[0]/'scratch/log.txt').write_text(str(k));stop.wait(.12);continue
   d=s.trees[0]/'scratch/.tmp'/f'p{k%5}'
   if d.exists():shutil.rmtree(d)
   else:d.mkdir();(d/'x.mjs').write_text(str(k))
  stop.wait(.12)
def edit(x,limit=40):
 seen={};t=time.monotonic();put(A,target(x));want='fail' if x%2 else 'pass'
 th=threading.Thread(target=lambda:seen.update(stored=s.until({A:want},limit)));th.start()
 c,o,e,took=s.sq('status','--json',f'--wait={limit*1000}',A);th.join()
 try:j=json.loads(o).get('selection') or {}
 except ValueError:j={}
 if c in(0,1):check(c==x%2,'answer',x,c)
 return dict(x=x,stored=seen['stored'],took=round(took,1),code=c,reason=j.get('reason'),waits=j.get('waitsFor'))
try:
 s.start();assert s.until({A:'pass'},400,every=1) is not None
 t=time.monotonic()
 while time.monotonic()-t<400 and sum(v=='pass' for v in s.store().values())<N+3:time.sleep(1)
 log('SEEDED',label);time.sleep(5);threading.Thread(target=churner).start();x=0
 for name,mood,moves in (('still, slow git','lag',False),('moves, quick git','ok',True),('moves, slow git','lag',True)):
  s.mood(mood);churn.set() if moves else churn.clear();time.sleep(2);got=[];was=cpu();began=time.monotonic()
  if trace.exists():
   with trace.open('a') as f:f.write(f'PHASE {name}\n')
  for _ in range(5 if moves else 3):x+=1;got.append(edit(x));time.sleep(1)
  log('SCENE',label,'FILE' if FILE else 'FOLDER',name,'cpu',round(cpu()-was,1),'of',round(time.monotonic()-began),'stored',[g['stored'] for g in got],'reader',s.store().get(E),'waits',[(g['took'],g['code']) for g in got],'open',[(g['reason'],g['waits']) for g in got if g['code']==3][:2])
 x+=1;want='fail' if x%2 else 'pass';put(A,target(x));time.sleep(6);churn.clear();a=s.until({A:want},40);log('SCENE',label,'after the writing ends, stored',a,'the reader',s.until({E:'pass'},60))
except Exception:traceback.print_exc();bad.append('exception');s.dump()
finally:stop.set();log('STOP',s.sq('stop')[:2])
if trace.exists():shutil.copy(trace,Path(os.environ['RUNNER_TEMP'])/f'trace-{label}-{"file" if FILE else "folder"}')
end()

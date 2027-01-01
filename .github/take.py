from w import *
import traceback
N=32
def files():
    f={f'src/m{i}.mjs':'export const v=1;\n' for i in range(N)}
    f.update({f'test/t{i}.test.mjs':T+f"import {{v}} from '../src/m{i}.mjs'; it('t{i}',()=>{{expect(v).toBe(1)}});\n" for i in range(N)})
    return f
CONF=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),observe=dict(runtimeInputs=True))
def allpass(bad=()): return {f'test/t{i}.test.mjs':('fail' if i in bad else 'pass') for i in range(N)}
def nruns(s): return s.q('select count(*),coalesce(sum(json_array_length(test_files)),0) from runs')[0]
writer=sys.argv[1]
s=World('take',files(),CONF,label=writer)
def stop():
 c,o,e,d=s.sq('stop');log('STOP',s.label,c,round(d,2),o[:180],e[:180]);check(c==0,'stop '+s.label)
def watch(phase,badset=()):
 expected=allpass(badset);start=time.monotonic();wrong=set();last=0;ok=False
 while time.monotonic()-start<140:
  x=s.store();t=time.monotonic()-start
  if x==expected:ok=True;break
  w=tuple(sorted((k,v) for k,v in x.items() if v in ['pass','fail'] and v!=expected[k]))
  if w:wrong.add((round(t,1),w))
  if t>last+15:log('WAIT',phase,len(x),sum(v=='pass' for v in x.values()),sorted(wrong)[:4]);last=t
  time.sleep(.13)
 log('RESULT',phase,ok,round(t,2),nruns(s),'wrong',sorted(wrong)[:6]);check(ok,phase)
 if not ok:log('ERROR',s.sq('status','--full')[:3]);s.dump();raise RuntimeError('not settled')
 if badset:
  log('STATUS',phase,s.sq('status')[:2]);f=s.sq('failures');log('FAILURES',phase,f[:2]);check(all('t%d.test.mjs'%i in f[1] for i in badset),phase+' names')
  log('NAMED',phase,s.named(*(f'test/t{i}.test.mjs' for i in (3,4,5,6,7)),wait=10000))
def edit(i,n,slow=False):
 # A visible gate proves the run was under way when stop arrived.
 text=''
 if slow:text=f"import fs from 'node:fs';fs.appendFileSync('{s.b}/open',Date.now()+' {i}\\n');Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,1800);"
 s.put(f'src/m{i}.mjs',text+f'export const v={n};\n')
try:
 s.start();watch('seed');time.sleep(2)
 if writer=='base':
  stop();before=nruns(s);s.use('head');s.start();watch('quiet');time.sleep(6);check(before==nruns(s),'no new runs after beta.266',before,nruns(s));stop();s.use(writer);s.start();watch('back before edits');time.sleep(1)
 for i in (3,4,5):edit(i,2,True)
 t=time.time()
 while not (s.b/'open').exists() and time.time()-t<16:time.sleep(.02)
 now=time.time();trace=(s.b/'open').read_text();log('GATE',trace,now);assert now-float(trace.split()[0])/1000<1.8
 for i in range(20,28):s.put(f'src/m{i}.mjs',f'export const v=1; // changed {i}\n')
 stop();edit(6,2);s.use("head");stamp=int(time.time()*1000);s.start();log("ON OPEN",s.sq("status")[:3]);watch("open",(3,4,5,6));time.sleep(2);again=s.runs(stamp);log("RUN AGAIN",writer,again,len(again));quiet={"test/t%d.test.mjs"%i for i in range(N) if i not in (3,4,5,6) and not 20<=i<28};extra=[n for n in quiet if n in again];log("UNCHANGED",len(extra),[(n,again[n]) for n in extra]);check(all(again[n]==1 for n in extra),"no second run");stop();stamp=int(time.time()*1000);s.start();watch("second",(3,4,5,6));time.sleep(2);log("RESTARTED",s.runs(stamp));check(not set(s.runs(stamp)).intersection(quiet),"no repeat");edit(3,1);edit(7,2);time.sleep(.3);stop()
 s.use(writer);s.start();log('ON RETURN',s.sq('status')[:3]);watch('return',(4,5,6,7));stop()
except Exception:traceback.print_exc();bad.append('exception');s.sq('stop')
end()


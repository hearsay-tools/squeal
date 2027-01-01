from first import *
import concurrent.futures as cf

def trial(version,kind,delay):
 x=Trial(version,kind,False,'test',delay)
 if version!='stable':
  x.bin=T/version/'squeal';x.env['SQUEAL_RUNNER_HOST']=str(W/'plugins/claude-code/dist/cli/squeal.mjs')
 return x

def steady(ver,kind):
 x=trial(ver,kind,6000)
 put(x.a/'a.test.mjs',x.common+"import {it} from 'vitest';it('kept',()=>mark('kept'));");x.commit()
 try:
  x.start();wait(lambda:x.find('body:init') and x.find('kept'));zero=ms();edits=[]
  for n in range(1,46):
   sleep(max(0,(zero+2000*n-ms())/1000));edits.append(ms());put(x.a/'b.test.mjs',x.body('n'+str(n),False))
  wait(lambda:x.current(edits[-1]),30);sleep(.3);events=x.events();runs=x.runs();starts=[v[2] for v in events if v[2].startswith('body:')];dones=[v[2] for v in events if v[2].startswith('done:')]
  log('STREAM',ver,kind,'elapsed',edits[-1]-zero,'delay',x.find('done:n45')[-1]-edits[-1],'started',len(starts),'finished',len(dones),dones,'other',len(x.find('kept')),'crash',sum(r[1]=='crashed' for r in runs),'runs',len(runs),'states',x.state(),'live',x.live())
  return len(x.state())==2 and all(r[1:5]==('pass','current',None,'pass') for r in x.state())
 except Exception:traceback.print_exc();x.dump();return False
 finally:x.stop();sleep(.6);log('STOP',ver,kind,x.live())

def cpu(x):
 # The daemon and its descendants. Count reaped children via cutime+cstime.
 table={};parents=[]
 for proc in P('/proc').glob('[0-9]*'):
  try:
   data=(proc/'stat').read_text().rsplit(') ',1)[1].split();p=int(proc.name);table[p]=(int(data[1]),sum(int(z) for z in data[11:15]))
   if (proc/'exe').readlink()==x.bin:parents.append(p)
  except (FileNotFoundError,ProcessLookupError,PermissionError):pass
 seen=set(parents)
 for _ in range(12):seen|={p for p,(parent,t) in table.items() if parent in seen}
 assert seen,('no process',parents)
 return sum(table[p][1] for p in seen)/os.sysconf('SC_CLK_TCK')

def ordinary():
 xs=[trial(ver,'ordinary',0) for ver in ('head','base')]
 try:
  for x in xs:x.start();wait(x.current)
  sleep(.5);cost={'base':[],'head':[]};times={'base':[],'head':[]}
  for n in range(10):
   for x in xs[::1 if n%2==0 else -1]:
    start=cpu(x);at=ms();put(x.a/'b.test.mjs',x.body('edit'+str(n)));row=wait(lambda:x.current(at),12)[0];assert row[1]=='pass';sleep(.25);spent=round(cpu(x)-start,3);cost[x.ver].append(spent);times[x.ver].append(row[-1]-at)
  for v in ('head','base'):log('ORDINARY',v,times[v],cost[v],'medians',statistics.median(times[v]),statistics.median(cost[v]),'sumCPU',sum(cost[v]))
 except Exception:
  for x in xs:x.dump()
  raise
 finally:
  for x in xs:x.stop()
if __name__=='__main__':
 side=sys.argv[1]
 if side=='first':
  ordinary(); ok=steady('head','named');ok &= steady('base','named')
 else:
  ok=steady('stable','named');ok &= steady('head','low')
 assert ok

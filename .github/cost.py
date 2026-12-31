from w import *
import traceback
N=200
def files():
    f={f'src/m{i}.mjs':'export const v=1;\n' for i in range(N)}
    f.update({f'test/t{i}.test.mjs':T+f"import {{v}} from '../src/m{i}.mjs'; it('t{i}',()=>{{expect(v).toBe(1)}});\n" for i in range(N)})
    return f
CONF=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False))
def allpass(bad=()): return {f'test/t{i}.test.mjs':('fail' if i in bad else 'pass') for i in range(N)}
def nruns(s): return s.q('select count(*),coalesce(sum(json_array_length(test_files)),0) from runs')[0]
import collections
from collections import Counter
import socket
def counted(s):
 sockets=[p for p in (s.b/'run').rglob('*') if p.is_socket()];log('SOCKETS',sockets)
 if len(sockets)!=1:return Counter()
 with socket.socket(socket.AF_UNIX) as sk:
  sk.settimeout(4);sk.connect(str(sockets[0]));r=sk.makefile('rb')
  def read():return json.loads(r.read(int.from_bytes(r.read(4),'big')))
  hello=read();assert hello[-1]=='ready'
  body=bytes([7])+json.dumps(hello[:4]+[int(time.time()*1000)+3000,None],separators=(',',':')).encode();sk.sendall(len(body).to_bytes(4,'big')+body)
  ans=read();assert ans[2] and ans[1]==hello[3];return Counter({k:v['committedChanges'] for k,v in ans[3]['writers'].items()})
def snap(s):
 try:rows=counted(s)
 except Exception:traceback.print_exc();rows=Counter()
 log('STATS',rows)
 cmds=Counter()
 for l in (s.b/'git.log').read_text().splitlines():
  args=l.split()[2:]
  while args and args[0].startswith('-'):args=args[2 if args[0] in ('-C','-c') else 1:]
  cmds[args[0] if args else 'other']+=1
 return rows,cmds,nruns(s)
def run(side):
 s=World('cost',files(),CONF,label=side,trees=2)
 try:
  for w in [0,1]:
   s.start(w);duration=s.until(allpass(),140,w);log('SEED',side,w,duration,nruns(s));assert duration is not None
  time.sleep(2);rows,cmds,runs=snap(s);t=time.time();counts=[200,200];last=runs
  for n in range(13):
   w=n%2
   if n<10:s.put(f'src/m{n*7}.mjs',f'export const v=1; // edit {n}\n',w)
   else:s.put(f'test/extra{n}.test.mjs',T+f"it('extra{n}',()=>{{}});\n",w);counts[w]+=1
   time.sleep(2.4);d=time.monotonic()
   while time.monotonic()-d<2 and (nruns(s)==last or sum(x=='pass' for x in s.store(w).values())!=counts[w]):time.sleep(.1)
   last=nruns(s);log('STEP',side,w,n,last,[sum(x=='pass' for x in s.store(i).values()) for i in [0,1]])
  time.sleep(5);after,calls,final=snap(s);elapsed=time.time()-t
  total=after-rows;gc=calls-cmds;diff=(final[0]-runs[0],final[1]-runs[1]);cur=[sum(x=='pass' for x in s.store(i).values()) for i in [0,1]]
  log('COST',side,'elapsed',round(elapsed,2),'runs/files',diff,'rows',sum(total.values()),'git',sum(gc.values()),'current',cur,'looks',s.looks(t));log('ROWS',side,dict(total));log('CALLS',side,dict(gc));log('RAN',side,s.runs(int(t*1000)))
  check(cur==counts and sum(total.values())>0 and diff[1]>=13,side+' completeness')
 finally:s.sq('stop')
run(sys.argv[1])
end()

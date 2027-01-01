from w import *
import traceback
N=200
def files():
    f={f'src/m{i}.mjs':'export const v=1;\n' for i in range(N)}
    f.update({f'test/t{i}.test.mjs':T+f"import {{v}} from '../src/m{i}.mjs'; it('t{i}',()=>{{expect(v).toBe(1)}});\n" for i in range(N)})
    return f
CONF=dict(coverage=dict(enabled=True),observe=dict(runtimeInputs=True),baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False))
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
import threading
class Read:
 def __init__(self,s):
  pids=[]
  for d in Path('/proc').iterdir():
   if d.name.isdigit():
    with contextlib.suppress(OSError):
     if os.readlink(d/'exe')==s.bin:pids.append(d)
  log('PIDS',pids);assert len(pids)==1
  self.pid=pids[0];self.stop=threading.Event();self.peak=0;self.thread=threading.Thread(target=self.sample);self.thread.start()
 def sample(self):
  while not self.stop.is_set():
   with contextlib.suppress(OSError):
    anon=int(re.search(r'RssAnon:\s+(\d+)',(self.pid/'status').read_text()).group(1));self.peak=max(self.peak,anon)
   self.stop.wait(.01)
 def snap(self):
  f=(self.pid/'stat').read_text().rsplit(')',1)[1].split();cpu=sum(map(int,f[11:15]))/os.sysconf('SC_CLK_TCK');out=Path(os.environ['TMPDIR'])/('rows.'+self.pid.name)
  return cpu,int.from_bytes(out.read_bytes(),'little') if out.is_file() else 0,list(map(int,f[11:15]))
def run(side,hooks=False):
 s=World('cost-hooks' if hooks else 'cost',files(),CONF,label=side+'-rows',trees=2);ctr=None
 try:
  for w in [0,1]:
   s.start(w);duration=s.until(allpass(),140,w);log('SEED',side,w,duration,nruns(s));assert duration is not None
  ses=[Session(s,0),Session(s,1)]
  if hooks:
   for x in ses:x.hook(True)
  time.sleep(2);rows,cmds,runs=snap(s);ctr=Read(s);first=ctr.snap();t=time.time();counts=[200,200];last=runs
  for n in range(18):
   w=n%2
   if n<10:s.put(f'src/m{n*7}.mjs',f'export const v=1; // edit {n}\n',w)
   elif n<13:s.put(f'test/extra{n}.test.mjs',T+f"it('extra{n}',()=>{{}});\n",w);counts[w]+=1
   else:
    p=f"test/t{n}.test.mjs";s.put(p,f"import '../src/m{100+n}.mjs';\n"+(s.trees[w]/p).read_text(),w)
   if hooks:
    for _ in range(3):time.sleep(.6);ses[w].hook()
    time.sleep(.6)
   else:time.sleep(2.4)
   d=time.monotonic()
   while time.monotonic()-d<2 and (nruns(s)==last or sum(x=='pass' for x in s.store(w).values())!=counts[w]):time.sleep(.1)
   last=nruns(s);log('STEP',side,w,n,last,[sum(x=='pass' for x in s.store(i).values()) for i in [0,1]])
  time.sleep(5);after,calls,final=snap(s);elapsed=time.time()-t
  second=ctr.snap();log('COUNTS',side,'cpu',round(second[0]-first[0],3),'rowsRead',second[1]-first[1],'peakKiB',ctr.peak,'snap',first,second);total=after-rows;gc=calls-cmds;diff=(final[0]-runs[0],final[1]-runs[1]);cur=[sum(x=='pass' for x in s.store(i).values()) for i in [0,1]]
  log('COST',side,'hooks' if hooks else 'plain','elapsed',round(elapsed,2),'runs/files',diff,'rows',sum(total.values()),'git',sum(gc.values()),'current',cur,'looks',s.looks(t));log('ROWS',side,dict(total));log('CALLS',side,'hooks' if hooks else 'plain',dict(gc));log('RAN',side,s.runs(int(t*1000)))
  check(cur==counts and sum(total.values())>0 and diff[1]>=18,side+' completeness')
  check(second[1]>first[1] and ctr.peak>0,side+' rows read')
  with contextlib.closing(sqlite3.connect(f"file:{s.state}/code.sqlite?mode=ro",uri=True)) as db:
   nr=db.execute("select count(*) from coverage").fetchone()[0];check(nr>0,"coverage",nr)
 finally:
  if ctr:ctr.stop.set();ctr.thread.join()
  for i in [1,0]:s.sq('stop',w=i)
for hooks in (False,True):
 for side in ('old','head'):run(side,hooks)
end()

"""Second reviewer of beta.267: named questions and hooks while an edit is listed, Git is
disturbed, and a run that ended waits aside. Each answer is compared with the bytes on disk."""
from w import *
from collections import Counter
import w, threading
mode=sys.argv[1];remote=mode=='away';label=sys.argv[2] if len(sys.argv)>2 else 'head'
w.GIT=w.GIT.replace('case $mood in fail) exit 1;; esac','''case " $* " in *" status "*)
 if test -f "$b/once" && mv "$b/once" "$b/done.$mood" 2>/dev/null;then
  echo "$(date +%%s.%%N) $mood" >> "$b/fired"
  case "$mood" in fail) exit 128;; drag) sleep 2;; slow) sleep 7;; warn) echo "warning: could not open directory 'gone/': No such file or directory" >&2;; esac
 fi;; esac''')
N=1600;CHURN='churn' in sys.argv;D='test/folder.test.mjs';E='test/scratch.test.mjs'
A='test/target.test.mjs';B='test/background.test.mjs';C='test/finished.test.mjs'
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),lint=dict(enabled=False))
files={f'test/wide/t{i}.test.mjs':f"import {{it}} from 'vitest'; it('t{i}',()=>{{}});\n" for i in range(N)}
files['src/lib.mjs']='export const v=0;\n'
s=World('asks-'+mode+('-churn' if CHURN else ''),files,conf,{} if remote else None,label=label);trace=s.b/'ran';trace.touch();log('LABEL',label)
def mark(x):return "fs.appendFileSync('"+str(trace)+"',Date.now()+' "+x+" '+process.pid+'\\n')"
H="import {it,expect} from 'vitest'; import fs from 'node:fs'; const nap=ms=>new Promise(r=>setTimeout(r,ms));\n"
def put(p,t):
 f=s.trees[0]/p;n=s.b/'new';n.write_text(t);n.rename(f)
def target(n,red):return H+f"it('target',()=>{{{mark(f'a{n}')};if({str(red).lower()})throw Error('wrong {n}')}});\n"
put(A,target(0,False))
put(B,H+"import {v} from '../src/lib.mjs';it('back',async()=>{"+mark("b'+v+'")+";await nap(5000);"+mark("bend'+v+'")+"},20000);\n")
put(C,H+"import {v} from '../src/lib.mjs';it('kept',()=>{"+mark("c'+v+'")+";if(v%2)throw Error('lib '+v)});\n")
if CHURN:
 # D passes while data/ holds an even number of files. E lists a folder that somebody writes to all the time.
 (s.trees[0]/'data').mkdir();(s.trees[0]/'data/keep0').write_text('');(s.trees[0]/'data/keep1').write_text('')
 (s.trees[0]/'scratch/.tmp').mkdir(parents=True);(s.trees[0]/'scratch/keep').write_text('')
 (s.trees[0]/'.gitignore').write_text('node_modules\n.tmp\n')
 put(D,H+"it('even',()=>{if(fs.readdirSync('data').length%2)throw Error('odd')});\n")
 put(E,H+"it('scratch',()=>{fs.readdirSync('scratch',{recursive:true})});\n")
s.g('add','.');s.g('commit','-qm','tests');time.sleep(2.2)
def truth(names,n,lib):return (A in names and n%2==1) or (C in names and lib%2==1) or (D in names and lib%2==1)
def churner():
 k=0
 while not stop.is_set():
  k+=1;d=s.trees[0]/'scratch/.tmp'/f'p{k%5}'
  if d.exists():shutil.rmtree(d)
  else:d.mkdir();(d/'x.mjs').write_text(str(k))
  stop.wait(.12)
answers=[];now=dict(at=0,red=False,n=0,lib=0);busy=threading.Event();stop=threading.Event();lock=threading.Lock()
def one(kind,names=(A,)):
 t0=time.time();still=not now.get('writing');n0,at0,l0=now['n'],now['at'],now['lib'];red0=truth(names,n0,l0)
 args=['status','--json']+([] if kind=='plain' else ['--wait=40000'])+list(names)
 c,o,e,took=s.sq(*args)
 t1=time.time();n1=now['n']
 try:x=json.loads(o)['selection']
 except Exception:x={}
 row=dict(kind=kind,t=round(t0,3),took=round(took,2),code=c,result=x.get('result'),outcome=x.get('outcome'),early=x.get('othersListed') is False,n=n0,red=red0,names=[x[5:-9] for x in names],calm=still and n0==n1 and l0==now['lib'] and not now.get('writing'),since=round(t0-at0,2))
 with lock:answers.append(row)
def asker(kind,pause):
 while not stop.is_set():
  one(kind);stop.wait(pause)
def ended_asker():
 k=0
 while not stop.is_set():
  if not busy.wait(.2):continue
  one('ended',((C,),(B,),(A,C),(D,),(A,D))[k%(5 if CHURN else 3)]);k+=1;stop.wait(.1)
def lines(x):return [l.split()[1] for l in trace.read_text().splitlines() if re.match(x,l.split()[1])]
def edit(n,red):
 now['writing']=True;put(A,target(n,red));now.update(n=n,red=red,at=time.time());now['writing']=False
fired=[]
try:
 s.start();t=s.until({A:'pass',B:'pass',C:'pass'},400,every=1);log('SEED',t);assert t is not None
 end_=time.monotonic()
 while time.monotonic()-end_<400 and sum(v=='pass' for v in s.store().values())<N+3:time.sleep(1)
 log('ALL',Counter(s.store().values()) if 'Counter' in globals() else len(s.store()))
 session=Session(s,0);session.hook(True);time.sleep(3)
 T1=time.time()
 pool=[threading.Thread(target=asker,args=a) for a in (('plain',.15),('wait',.1))]+[threading.Thread(target=ended_asker)]+([threading.Thread(target=churner)] if CHURN else []);[p.start() for p in pool]
 n=0;lib=0
 for r in range(36):
  # Somebody waits by name for the run that ended in every second group of three.
  (busy.set if (r//3)%2 else busy.clear)()
  m=['ok','fail','warn','drag','ok','slow'][r%6]
  ended=r%3==0
  if ended:
   lib+=1;now['writing']=True;put('src/lib.mjs',f'export const v={lib};\n');(s.trees[0]/f'data/more').touch() if CHURN and lib%2 else (s.trees[0]/'data/more').unlink(missing_ok=True) if CHURN else None;now.update(lib=lib);now['writing']=False
   t=time.monotonic()
   while time.monotonic()-t<30 and not lines(f'b{lib}$'):time.sleep(.05)
   # The edit comes shortly before, or shortly after, the end of that run.
   t=time.monotonic()
   while time.monotonic()-t<12 and not lines(f'bend{lib}$' if r%2 else f'b{lib}$'):time.sleep(.02)
   if not r%2:time.sleep(4.2)
  s.mood(m)
  if m!='ok':(s.b/'once').touch()
  n+=1;edit(n,n%2==1)
  if r%4==1:time.sleep(.9);n+=1;edit(n,n%2==1)
  session.hook()
  want={A:'fail' if n%2 else 'pass',B:'pass',C:'fail' if lib%2 else 'pass'}
  if CHURN:want[D]='fail' if lib%2 else 'pass'
  took=s.until(want,45)
  log('ROUND',r,m,'ended' if ended else '-','n',n,'lib',lib,'named',busy.is_set(),'settled',took,'b',lines(f'b{lib}$'),lines(f'bend{lib}$'));check(took is not None,f'round {r}',s.store().get(A),s.store().get(B),s.store().get(C))
  session.hook();time.sleep(1.2)
 stop.set();[p.join() for p in pool]
 wrong=[a for a in answers if a['calm'] and a['code'] in (0,1) and a['code']!=int(a['red'])]
 odd=[a for a in answers if a['code'] not in (0,1,3)]
 openw=[a for a in answers if a['kind']!='plain' and a['code']==3]
 for k in ('plain','wait','ended'):
  mine=[a for a in answers if a['kind']==k];log('ANSWERS',k,len(mine),'codes',{c:sum(a['code']==c for a in mine) for c in (0,1,3)},'early',sum(a['early'] for a in mine),'early calm',sum(a['early'] and a['calm'] for a in mine),'calm',sum(a['calm'] for a in mine),'slowest',max(a['took'] for a in mine))
 first={}
 for a in answers:
  if a['kind']=='plain' and a['code'] in(0,1) and a['calm'] and a['n'] not in first:first[a['n']]=(round(a['since']+a['took'],2),a['early'])
 log('FIRST',label,'median',sorted(v[0] for v in first.values())[len(first)//2],'early',sum(v[1] for v in first.values()),'of',len(first),first)
 waits=sorted(a['took'] for a in answers if a['kind']!='plain' and a['calm']);log('WAITS',label,len(waits),'median',waits[len(waits)//2],'90%',waits[len(waits)*9//10])
 pids=[int(p.name) for p in Path('/proc').iterdir() if p.name.isdigit() and (p/'cmdline').exists() and str(s.bin).encode() in (p/'cmdline').read_bytes() and b'daemon' in (p/'cmdline').read_bytes()]
 log('CPU',label,{p:sum(map(int,Path(f'/proc/{p}/stat').read_text().rsplit(')',1)[1].split()[11:15]))/100 for p in pids},'seconds',round(time.time()-T1))
 log('EARLY',[(a['n'],a['kind'],a['since'],a['took'],a['code']) for a in answers if a['early']][:40])
 check(not wrong,'answers',wrong[:10]);check(not odd,'codes',odd[:5]);check(not openw,'waits that ended without a verdict',openw[:10])
 check(CHURN or label in('old','base','stable') or sum(a['early'] for a in answers)>=5,'early answers were given')
 log('FIRED',(s.b/'fired').read_text().split());check(len((s.b/'fired').read_text().splitlines())>=15,'Git was disturbed')
 tr=s.q("select t.kind,c.test_path from transitions t join checks c on c.id=t.check_id order by t.id");log('TRANSITIONS',Counter(tr) if 0 else {p:[k for k,q in tr if q==p] for p in (A,B,C)})
 tc=[k for k,q in tr if q==C];log('C',len(tc),'lib flips',lib)
 check(len(tc)==lib,'each failure and repair of the ended run told once',tc)
 ran=s.runs(int(T1*1000));log('RAN',{p:ran.get(p) for p in (A,B,C)},'others',sum(v for p,v in ran.items() if 'wide' in p),'bodies',{f'b{i}':(len(lines(f'b{i}$')),len(lines(f'bend{i}$')),len(lines(f'c{i}$'))) for i in range(1,lib+1)})
 cmds={}
 for l in (s.b/'git.log').read_text().splitlines():
  at,_,cmd=l.split(' ',2)
  if float(at)<T1:continue
  a=cmd.split()
  while a and a[0].startswith('-'):a=a[2 if a[0] in('-C','-c') else 1:]
  cmds[a[0] if a else '?']=cmds.get(a[0] if a else '?',0)+1
 log('CALLS',label,cmds)
 log('STORY',' '.join(':'.join([l.split()[0][-7:],l.split()[1]]) for l in trace.read_text().splitlines()))
 for f in sorted((s.state/'logs').glob('*')):
  t=f.read_text(errors='replace');log('LOG',f.name,len(t),'restarts',len(re.findall(r'restart|crash|withdr',t)));print(t[-2500:])
except Exception:traceback.print_exc();bad.append('exception');s.dump()
finally:
 stop.set();log('STOP',s.sq('stop')[:2])
end()

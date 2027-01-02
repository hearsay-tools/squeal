# plant.py <squeal> <label> <names per test, 0 none>: 8 worktrees of one clone, 1,739 node:test files; memory at rest and processor time with and without a planted record
import json,os,random,shutil,sqlite3,subprocess as sp,sys,tempfile,time
SQ,L,K=sys.argv[1],sys.argv[2],int(sys.argv[3]);T=os.environ['TMPDIR'];H=tempfile.mkdtemp(prefix='p-',dir=T);P=H+"/repo";N,WT=1739,int(os.environ.get('WT','8'));random.seed(1)
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ.get('RH',''))
run=lambda*a,cwd=P:sp.run(a,cwd=cwd,env=env,capture_output=True,text=True)
def put(n,t,r=P):
 os.makedirs(os.path.dirname(r+'/'+n),exist_ok=True);open(r+'/'+n,'w').write(t)
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n')
put('squeal.config.json','{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}')
for i in range(N//20+1):put(f'src/m{i}.mjs','export const v=0;\n')
for i in range(N):put(f't/z{i:05}.test.mjs',f"import test from 'node:test';import{{v}}from'../src/m{i//20}.mjs';test('x',()=>v);")
for j in range(1340):put(f'pkg{j%9}/src/part{j}/workers/main.ts','')
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
W=[P]
open(H+'/trace','w').close()
for i in range(1,WT):run('git','worktree','add','-q','--detach',f'{H}/w{i}');W.append(f'{H}/w{i}')
TK=os.sysconf('SC_CLK_TCK')
def count():
 v=dict(sqlite3.connect('file:'+store()+'?mode=ro',uri=True).execute("select key,value from meta where key='observed.app'")).get('observed.app','{}');return sum(map(len,json.loads(v).values())),len(v)>>20
def daemon():
 out=[]
 for p in os.listdir('/proc'):
  try:
   if p.isdigit() and ('--serve-live' in(c:=open(f'/proc/{p}/cmdline').read()) or 'daemon' in c) and H in c+open(f'/proc/{p}/environ').read():out.append(p)
  except OSError:pass
 return out
def cpu(ps):return sum(map(cpu1,ps))
def cpu1(p):f=open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split();return(int(f[11])+int(f[12]))/TK
def rss(ps):return sum(map(rss1,ps))
def rss1(p):return int([l for l in open(f'/proc/{p}/status') if 'RssAnon' in l][0].split()[1])/1024
def quiet(p):
 b=time.time();a=cpu(p);n=0
 while n<4 and time.time()-b<60:
  time.sleep(.5);c=cpu(p);n=n+1 if c-a<.03 else 0;a=c
 return a
def steps(t,t0):
 import collections,re
 n=collections.Counter();ms=collections.Counter();look=collections.defaultdict(list);g=lambda s,k:int(re.search(k+r'=(\d+)',s)[1]);last={};w0=collections.Counter()
 laps=collections.Counter();lapn=collections.Counter()
 for l in t.splitlines():
  if l.startswith('LAP'):
   _,at,took,tr,what=l.split(' ',4)
   if tr==os.path.basename(P):laps[what]+=int(took);lapn[what]+=1
   continue
  try:tree,at,took,rest=l.split(' ',3);was,now=rest.split(' -> ');head,was=was.split(' ',2)[:2],was.split(' ',2)[2]
  except ValueError:continue
  tree='edited' if tree=='repo' else 'w'+tree[-1];k=int(head[1].split('=')[1]);dk=k-last.get(tree,k);last[tree]=k
  dg=g(now,'git')-g(was,'git');dj=g(now,'judge')-g(was,'judge');what=(was.split()[0]+('+look' if dg else '')+('+judge' if dj else '')+('+keyed' if dk else ''))
  n[what]+=1;ms[what]+=int(took);w0[tree,'looks']+=dg;w0[tree,'keyed']+=dk;w0[tree,'ms']+=int(took);w0[tree,'steps']+=1
  if dg:look[what].append(int(head[0].split('=')[1]))
 print('   steps by kind: count, wall ms together, ms of each look')
 for k,_ in ms.most_common(22):x=sorted(look[k]);print('    %-34s %5d %7d  %s'%(k,n[k],ms[k],(x[len(x)//2],x[-1]) if x else ''))
 print('   laps of the edited tree: ms together (count)',{k:(v//1000,lapn[k]) for k,v in laps.most_common()})
 a,b=EDGE;print('   one edit');sh=lambda s:re.sub(r'aside=\d+ |pending=false |deferred=false |restart=false |inval=0 |aff=0 |cov=0','',s)
 for l in t.splitlines():
  f=l.split(' ',3)
  if a<=int(f[1])<=b and (f[0]=='repo' or f[0]=='LAP' and f[3].startswith(os.path.basename(P)+' ') and int(f[2])>3000):print('    ',int(f[1])-a,f[0],f[2],sh(f[3]))
 for tr in sorted({a for a,_ in w0}):print('   ',tr,{b:v for (a,b),v in sorted(w0.items()) if a==tr})
store=lambda:sp.run(['find',P+'/.git','-name','store.sqlite'],capture_output=True,text=True).stdout.split()[0]
try:
 for w in W:run(SQ,'start',cwd=w)
 r=run(SQ,'status','--wait','60000','t/z00000.test.mjs');quiet(daemon());[run(SQ,'stop',cwd=w) for w in W];time.sleep(1)
 db=sqlite3.connect(store());print([ (k,len(v)) for k,v in db.execute("select key,value from meta where key glob 'observed*'")],r.stdout[:80])
 if K:
  # Shaped like a used store of 2 January: entries by kind, and the different names of each.
  V=os.environ['V'];here=[f'src/m{i}.mjs' for i in range(N//20+1)]*(os.environ.get('OWN')=='1')+[f't/z{i:05}.test.mjs' for i in range(N)]+[f'pkg{j%9}/src/part{j}/workers/main.ts' for j in range(1340)]
  ext=('','.ts','.js','.mjs','.tsx','.json','/index.js','/index.ts');lost=[f'pkg{j%9}/src/part{j}/workers/index{e}' for j in range(190) for e in ext]
  folders=[f'pkg{j%9}/src/part{j}/workers/index{e}' for j in range(200,212) for e in('','.js')];cand=[f'{d}/index{e}' for d in folders for e in('','.js','.ts','.mjs','.json','/index.js','/index.ts')]
  temp=[f'pkg0/tmp/r{random.getrandbits(48):012x}/deep/m.mjs{e}' for j in range(888) for e in ext];home=[f'pkg0/home/u/w/proj/src/x{j}.ts{e}' for j in range(40) for e in ext]
  J={}
  for i in range(N):
   l=random.sample(here,252)+random.sample(lost,198)
   c=random.sample(cand,118);h=random.sample(home,23);m=random.sample(temp,816)
   if V in('full','d','f','df'):l+=folders+[x for x in c if 'f' not in V.replace('full','') or '/index.js/' not in x]
   if V in('full','d','f','df') and i%5==0:l+=h
   if V in('full','f') and i%30==0:l+=m
   if V=='folders':l+=folders[:17]+(['pkg0/home'] if i%5==0 else [])+(['pkg0/tmp'] if i%30==0 else [])
   J[f't/z{i:05}.test.mjs']=sorted(l)
  v=json.dumps(J,separators=(',',':'))
  db.execute("insert or replace into meta(key,value) values('observed.app',?)",(v,));db.commit();print('planted',sum(map(len,J.values())),'names',len(v)>>20,'MB')
 db.close()
 SQ=os.environ.get('NEW',SQ);b=time.time();run(SQ,'start');print(f'{L} first answer of start {time.time()-b:.1f} s');p=daemon();0 and print('cpu until then %.1f s, highest memory %d MB'%(cpu(p),int([l for l in open(f'/proc/{p}/status') if 'VmHWM' in l][0].split()[1])>>10))
 for w in W[1:]:run(SQ,'start',cwd=w)
 for w in W:run(SQ,'status','--wait','60000','t/z00000.test.mjs',cwd=w)
 print('record names, MB',count());p=daemon();print('daemons',len(p));c=quiet(p);print(f'{L} start of {WT}: cpu {c:.1f} s, ready after {time.time()-b:.0f} s, RssAnon {rss(p):.0f} MB',flush=True)
 if os.environ.get('WARM'):
  for i in range(int(os.environ.get('E','10'))):
   w=P if os.environ.get('ONE') else W[i%WT];put(f'src/m{i}.mjs',f'export const v=-{i+1};\n',w);run(SQ,'status','--wait','60000',f'src/m{i}.mjs',cwd=w)
  print('after the first round of edits: record names, MB',count());c=quiet(p)
 pk=0;TR=H+'/trace';A=os.path.getsize(TR) if os.path.exists(TR) else 0;t0=time.time();lat=[];EDGE=[0,0];AT=[]
 if os.environ.get('PERF'):pf=sp.Popen(['perf','record','-o',os.environ['PERF'],'-F','499','-g','-p',','.join(p)],stdout=sp.DEVNULL,stderr=sp.DEVNULL)
 for i in range(int(os.environ.get('E','10'))):
  w=P if os.environ.get('ONE') else W[i%WT];AT.append(int(time.time()*1000));put(f'src/m{i}.mjs',f'export const v={i+1};\n',w);b=time.time();run(SQ,'status','--wait','30000',f'src/m{i}.mjs',cwd=w);lat.append(round(time.time()-b,2));EDGE=[int(b*1000),int(time.time()*1000)] if i==3 else EDGE;pk=max(pk,rss(p))
 te=time.time()-t0;ce=cpu(p);d=quiet(p);print(f'{L} waits {lat}; until the last answer {te:.0f} s and cpu {ce-c:.1f} s, quiet after {time.time()-t0:.0f} s');print(f'{L} ten edits of a source with 20 tests: cpu {d-c:.1f} s, RssAnon {rss(p):.0f} MB, seen at most {pk:.0f} MB',flush=True)
 # The scene means 20 test files for each edit: count what ran, and stop if it is another number.
 rows=[(a,t) for a,t in sqlite3.connect('file:'+store()+'?mode=ro',uri=True).execute('select started_at,test_files from runs where started_at>=?',(AT[0],))]
 ran=[sum(len(json.loads(t)) for a,t in rows if lo<=a<hi) for lo,hi in zip(AT,AT[1:]+[1<<60])];print(f'{L} test files that ran for each edit',ran)
 if ran!=[20]*len(AT):print(f'{L} STOP: the scene means 20 for each edit, the numbers above do not count');raise SystemExit(3)
 if os.environ.get('PERF'):pf.send_signal(2);pf.wait()
 print('record names, MB',count())
 if os.path.exists(TR):steps(open(TR).read()[A:],t0)
finally:
 for w in W:run(SQ,"stop",cwd=w)
 for d,_,fs in os.walk(H):
  for f in fs:
   if "log" in f or "log" in d:
    for l in open(d+"/"+f,errors="replace"):
     if "shared replay" in l or "PROBE" in l:print(l.strip()[-300:])
 shutil.rmtree(H,ignore_errors=True)

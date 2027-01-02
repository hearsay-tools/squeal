# t1397.py <label> <files> <pair> <squeal> [pace]: an edit that 200 tests read, and edits elsewhere go on; the runs as the store has them
import glob,sqlite3,json,os,shutil,subprocess as sp,sys,tempfile,threading,time
L,N,PAIR,SQ=sys.argv[1],int(sys.argv[2]),sys.argv[3],sys.argv[4]
G=int(os.environ.get('G','200'));H=tempfile.mkdtemp(prefix='n-',dir=os.environ['TMPDIR']);os.chmod(H,0o700);P=H+'/repo';os.makedirs(P+'/node_modules')
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ['RH'])
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):
 os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(P+'/'+n,'w').write(t)
def test(n,src):put(f't/{n}.test.mjs',f"import fs from 'node:fs';import test from 'node:test';import{{v}}from'../{src}.mjs';test('x',async()=>{{await new Promise(r=>setTimeout(r,40));fs.appendFileSync('{H}/ends','{n} '+v+' '+Date.now()+'\\n')}});")
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n')
put('squeal.config.json','{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}')
src=lambda n,v:put(n+'.mjs',f'export const v={v};\n')
for n in('shared','a','b','c','d'):src(n,0);test(n,n)
for i in range(G):test(f'w{i:04}','shared')
for i in range(N-G-5):
 if i%20==0:src(f'm{i//20}',0)
 test(f'z{i:05}',f'm{i//20}')
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
now=lambda:time.time()*1000
def ends(v,names):
 d={}
 if os.path.exists(H+'/ends'):
  for l in open(H+'/ends').read().split('\n')[:-1]:
   n,w,t=l.split()
   if int(w)==v and n in names:d.setdefault(n,[]).append(float(t))
 return d
W={f'w{i:04}' for i in range(G)};LAST=f'w{G-1:04}'
def wait(f,mx=150):
 b=time.time()
 while time.time()-b<mx:
  if f():return True
  time.sleep(.05)
 return False
def ask(out):
 b=now();r=run(SQ,'status','--json','--wait','120000',f't/{LAST}.test.mjs');out.update(code=r.returncode,ms=now()-b)
s=lambda x:'-' if x is None else f'{x/1000:.2f}'
def one(kind,v,named,stream=0):
 out={};at=now();src('shared',v)
 th=threading.Thread(target=ask,args=(out,));
 if named:th.start()
 own=[];b=time.time();i=0
 while i<stream:
  time.sleep(max(0,b+.8*(i+1)-time.time()));n='abcd'[i%4];src(n,1000*v+i);own.append((n,1000*v+i,now()));i+=1
 done=wait(lambda:len(ends(v,W))==G)
 if named:th.join()
 e=ends(v,W);o=ends(v,{'shared'}).get('shared');last=max(x[0] for x in e.values())-at if e else None
 lat=sorted(x for x in((ends(w,{n}).get(n) or [None])[0] and ends(w,{n})[n][0]-t for n,w,t in own) if x)
 print(f'{L:5} files={N} pair={PAIR} {kind:12} answer={s(out.get("ms"))} code={out.get("code")} named={s(e[LAST][0]-at if LAST in e else None)} own={s(o[0]-at if o else None)} group_last={s(last)} group={len(e)}/{G} starts={sum(map(len,e.values()))} stream_own={len(lat)}/{len(own)} median={s(lat[len(lat)//2] if lat else None)} max={s(lat[-1] if lat else None)} done={done}',flush=True)
 time.sleep(4)
PACE=float(sys.argv[5]) if len(sys.argv)>5 else .8
TK=os.sysconf('SC_CLK_TCK')
def cpu():
 d={}
 for p in os.listdir('/proc'):
  if not p.isdigit():continue
  try:
   if f'HOME={H}'.encode() not in open(f'/proc/{p}/environ','rb').read().split(b'\0') and H not in open(f'/proc/{p}/cmdline').read():continue
   f=open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split();c=open(f'/proc/{p}/cmdline').read().replace('\0',' ')[:400]
   d[p]=(c,(int(f[11])+int(f[12]))/TK,(int(f[13])+int(f[14]))/TK)
  except OSError:pass
 return d
def scene(v):
 c0=cpu();stop=threading.Event();at=now();src('shared',v);own=[]
 def edits():
  i=0
  while not stop.wait(PACE):n='abcd'[i%4];src(n,1000*v+i);own.append((n,1000*v+i,now()));i+=1
 th=threading.Thread(target=edits);th.start()
 wait(lambda:len(ends(v,W))==G,90);stop.set();th.join();e=ends(v,W);last=max(x[0] for x in e.values())-at
 t=sorted(x[0]-at for x in e.values());b={}
 for x in t:b[int(x/500)]=b.get(int(x/500),0)+1
 print(f'{L} files={N} group_last={last/1000:.2f} of {len(e)} starts={sum(map(len,e.values()))} edits={len(own)}; ends per half second',' '.join(str(b.get(i,0)) for i in range(max(b)+1)),flush=True)
 c1=cpu()
 for p,(c,o,k) in c1.items():
  a=c0.get(p,(0,0,0));o-=a[1];k-=a[2]
  if o+k>.3:print(f'   cpu own {o:.1f} children {k:.1f} s:',c.replace(H,'H').replace(os.environ['TMPDIR'],'T')[:150],flush=True)
 open(H+'/trace','a').write(f'{int(at)} SCENE '+' '.join(str(int(t)) for _,_,t in own)+'\n')
 return at
try:
 open(H+'/trace','w')
 run(SQ,'start');wait(lambda:run(SQ,'status','--json','--wait','60000','t/a.test.mjs').returncode in(0,1),120)
 for v in range(1,1+int(os.environ.get('K','2'))):
  at=scene(v)
  for f in sp.run(['find',H,'-name','store.sqlite'],capture_output=True,text=True).stdout.split():
   db=sqlite3.connect('file:'+f+'?mode=ro',uri=True)
   if v==1 and L=='schema':print(db.execute("select sql from sqlite_master where name='runs'").fetchone()[0])
   cols=[c[1] for c in db.execute('pragma table_info(runs)')]
   sc,ec=('started_at','finished_at') if 'finished_at' in cols else ('started_at','ended_at')
   rs=[(s_-at,(e_ or 0)-at,json.loads(f_)) for s_,e_,f_ in db.execute(f'select {sc},{ec},test_files from runs where {sc}>=? order by {sc}',(at-50,))]
   mx=max(e_ for _,e_,_ in rs);bins=int(mx/500)+1;st=[0]*bins;busy=[0]*bins
   for s_,e_,f_ in rs:
    st[int(s_/500)]+=len(f_)
    for q in range(bins):busy[q]+=max(0,min(e_,q*500+500)-max(s_,q*500))/500
   print('  runs',len(rs),'files per run max',max(len(f_) for *_,f_ in rs),'| started',*st,'| at once',*[f'{x:.1f}' for x in busy],flush=True)
  time.sleep(3)
finally:
 run(SQ,'stop')
 if os.path.exists(H+'/trace'):shutil.copy(H+'/trace',os.environ['TMPDIR']+'/v1/trace-'+L)
 shutil.rmtree(H,ignore_errors=True)

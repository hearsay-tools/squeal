# many.py <label> <squeal> <tracked files> <waits at once>: waits for single tests, all at once, while 900 tests run; how long after its own run each is told
import json,os,shutil,subprocess as sp,sys,tempfile,time
L,SQ,F,W=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4]);T=os.environ['TMPDIR'];H=tempfile.mkdtemp(prefix='g-',dir=T);P=H+'/repo';os.makedirs(P);N=900
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ.get('RH',''))
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):open(P+'/'+n,'w').write(t)
put('squeal.config.json',json.dumps({"nodeTest":[{"name":"p","include":["*.test.mjs"]}],"runner":{"tierSize":4},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":False}}))
put('package.json','{"type":"module"}')
for i in range(F):
 d=f'{P}/src/d{i//40}'
 if i%40==0:os.makedirs(d)
 open(f'{d}/f{i}.txt','w').write(str(i))
for n in range(N):
 put(f't{n}.test.mjs',f"import test from 'node:test';import fs from 'node:fs';test('t',()=>{{fs.appendFileSync({json.dumps(H+'/ends')},`{n} ${{Date.now()}}\\n`);{'throw Error(1);' if n%2 else ''}}});\n")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
ends=lambda:dict(l.split() for l in open(H+'/ends').read().splitlines()) if os.path.exists(H+'/ends') else {}
def cpu():
 t=0
 for p in os.listdir('/proc'):
  if p.isdigit():
   try:
    c=open(f'/proc/{p}/cmdline').read();st=open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split();e=os.readlink(f'/proc/{p}/exe')
   except OSError:continue
   if e==os.path.realpath(SQ) and 'status' not in c and H in open(f'/proc/{p}/environ').read():t+=int(st[11])+int(st[12])
 return t/os.sysconf('SC_CLK_TCK')
try:
 run(SQ,'start')
 while len(ends())<20:time.sleep(.05)
 print('20 ran',file=sys.stderr,flush=True)
 rows=[]
 for k in range(int(os.environ.get('ROUNDS','3'))):
  have=len(ends())
  if have>N*.8:break
  ns=[(N-1-k*200-i*9)%N for i in range(W)];t0=time.time();c0=cpu()
  ps=[(n,sp.Popen([SQ,'status','--wait','60000',f't{n}.test.mjs'],cwd=P,env=env,stdout=sp.DEVNULL,stderr=sp.DEVNULL)) for n in ns]
  done={}
  while len(done)<W:
   for n,p in ps:
    if n not in done and p.poll() is not None:done[n]=time.time()
   time.sleep(.01)
  t1=time.time();c1=cpu();e=ends()
  rows.append((round(t1-t0,1),round((len(e)-have)/(t1-t0),1),round((c1-c0)/(t1-t0),2),round(c1-c0,1),sum(p.returncode not in(3,n%2) for n,p in ps),sum(p.returncode==3 for n,p in ps),sorted(round(done[n]-float(e.get(str(n),0))/1000,1) for n in ns)[W//2],len(e)))
 print(f'{L} files {F} waits {W}: (s until all told, test files ended per s, daemon cores, daemon s, wrong, no answer, median s after own run, ran)',*rows,flush=True)
finally:
 run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)

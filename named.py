# named.py <label> <squeal> <tracked files> <waits>: waits for single tests, one after another, while 900 tests run; how long after its own run each is told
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
try:
 run(SQ,'start');out=[]
 for k in range(W):
  n=(N-1-k*37)%N;asked=time.time()
  r=run(SQ,'status','--wait','30000',f't{n}.test.mjs');now=time.time()
  e=ends();mine=float(e.get(str(n),0))/1000
  out.append((n%2,r.returncode,round(now-max(mine,asked),2),len(e)))
  if len(e)>=N*.95:break
 late=sorted(o[2] for o in out)
 print(f'{L} files {F}: waits {len(out)}, no answer {sum(o[1]==3 for o in out)}, wrong {sum(o[1] not in(3,o[0]) for o in out)}, s after own run: median {late[len(late)//2]} max {late[-1]}; (fails, exit, s, ran):',*out,flush=True)
finally:
 run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)

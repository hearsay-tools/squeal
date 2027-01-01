# named1377.py <label> <files> <pair> <squeal>: an edit that 200 tests read, and somebody waits for the last of them by name
import json,os,shutil,subprocess as sp,sys,tempfile,threading,time
L,N,PAIR,SQ=sys.argv[1],int(sys.argv[2]),sys.argv[3],sys.argv[4]
G=200;H=tempfile.mkdtemp(prefix='n-',dir=os.environ['TMPDIR']);os.chmod(H,0o700);P=H+'/repo';os.makedirs(P+'/node_modules')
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
import resource
def ask(out):
 b=now();c=sp.Popen((SQ,'status','--json','--wait','120000',f't/{LAST}.test.mjs'),cwd=P,env=env,stdout=sp.DEVNULL,stderr=sp.DEVNULL)
 if L=='leave':
  threading.Thread(target=lambda:(wait(lambda:len(ends(1,{LAST}))==1),c.kill()),daemon=True).start()
 _,st,ru=os.wait4(c.pid,0);c.returncode=st;out.update(code=st,ms=now()-b,cpu=ru.ru_utime+ru.ru_stime)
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
 print(f'{L:5} files={N} pair={PAIR} {kind:12} answer={s(out.get("ms"))} code={out.get("code")} named={s(e[LAST][0]-at if LAST in e else None)} own={s(o[0]-at if o else None)} group_last={s(last)} group={len(e)}/{G} starts={sum(map(len,e.values()))} stream_own={len(lat)}/{len(own)} median={s(lat[len(lat)//2] if lat else None)} max={s(lat[-1] if lat else None)} cpu={out.get("cpu")} done={done}',flush=True)
 time.sleep(4)
try:
 r=run(SQ,'start');wait(lambda:run(SQ,'status','--json','--wait','60000','t/a.test.mjs').returncode in(0,1),120)
 print('##',L,N,PAIR,'start',r.returncode,flush=True)
 one('first-edit',1,True)
 r=run(SQ,'status','--json');j=json.loads(r.stdout);print('end',L,N,PAIR,r.returncode,{k:j[k] for k in j if isinstance(j[k],(int,bool)) and not isinstance(j[k],str)},flush=True)
finally:
 run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)

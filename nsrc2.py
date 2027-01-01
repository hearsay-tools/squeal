# nsrc2.py <label> <files> <pair> <squeal>: somebody waits for an edited source that 5 tests read (or 480), while 200 others run or edits elsewhere go on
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
src('five',0);src('big',0);B=480
for i in range(B):test(f'b{i:04}','big')
for i in range(5):test(f'f{i}','five')
for i in range(G):test(f'w{i:04}','shared')
for i in range(N-G-B-10):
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
ASK=[]
def ask(out):
 b=now();r=run(SQ,'status','--wait','120000',*ASK);out['text']=r.stdout+r.stderr;out.update(code=r.returncode,ms=now()-b)
s=lambda x:'-' if x is None else f'{x/1000:.2f}'
def one(kind,v,names,stream=0):
 src_=names[0].split('.')[0];n_=B if src_=='big' else 5;pre='b' if src_=='big' else 'f'
 out={};ASK[:]=names;at=now();src(src_,v)
 if not stream:src('shared',v)
 th=threading.Thread(target=ask,args=(out,));th.start()
 i=0
 while th.is_alive() and i<stream:
  time.sleep(max(0,at/1000+.8*(i+1)-time.time()));src('abcd'[i%4],1000*v+i);i+=1
 F={f'f{i}' for i in range(5)} if n_==5 else {f'b{i:04}' for i in range(B)}
 done=wait(lambda:(stream or len(ends(v,W))==G) and len(ends(v,F))==n_);th.join()
 e=ends(v,W);f=ends(v,F);last=lambda d:max(x[0] for x in d.values())-at if d else None
 line=[l for l in out['text'].split('\n') if 'amed' in l or 'erdict' in l]
 print(f'{L:6} files={N} pair={PAIR} {kind:12} answer={s(out.get("ms"))} code={out.get("code")} five_last={s(last(f))} group_last={s(last(e))} own={len(f)}/{n_} group={len(e)}/{G} edits={i} starts={sum(map(len,e.values()))+sum(map(len,f.values()))} done={done}',flush=True)
 c=[dict(x.split('=') for x in l.split()[1:]) for l in out['text'].split('\n') if l.startswith('CMP')]
 if c:
  for q in('whole','memory','checkpoint'):
   x=sorted(int(d[q]) for d in c);print('   CMP',q,'n',len(x),'median',x[len(x)//2],'max',x[-1],x,flush=True)
  print('   CMP not ready or refused',[(d['ok'],d['ready']) for d in c].count(('false','false')),sum(d['ready']!='true' for d in c),flush=True)
 print('  ',(line or [out['text'][:200]])[0][:230],flush=True);time.sleep(1)
try:
 r=run(SQ,'start');wait(lambda:run(SQ,'status','--json','--wait','60000','t/a.test.mjs').returncode in(0,1),120)
 print('##',L,N,PAIR,'start',r.returncode,flush=True)
 one('source',1,['five.mjs']);one('source',2,['five.mjs']);one('source-edits',3,['five.mjs'],50);one('big-edits',4,['big.mjs'],50);time.sleep(2)
 for n in('five.mjs','big.mjs'):
  x=[]
  for _ in range(8):b=now();run(SQ,'status','--wait','20000',n);x.append(round(now()-b))
  print(f'{L:6} files={N} pair={PAIR} at rest {n} ms',sorted(x),flush=True)
 r=run(SQ,'status','--json');j=json.loads(r.stdout);print('end',L,N,PAIR,r.returncode,{k:j[k] for k in j if isinstance(j[k],(int,bool)) and not isinstance(j[k],str)},flush=True)
finally:
 run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)

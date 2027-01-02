# rand1397.py <squeal> <seed> <steps>: 24 node:test files import one module and one of their own, and read a file.
# Edits come while runs go on and wait for their look. No answer at any moment may say "pass" of a file that fails on disk, and at rest each is the true one.
import json,os,random,shutil,subprocess as sp,sys,tempfile,time
SQ,SEED,N=sys.argv[1],sys.argv[2],int(sys.argv[3]);R=random.Random(int(SEED));T=os.environ['TMPDIR'];H=tempfile.mkdtemp(prefix='r-',dir=T);P=H+'/repo';K=24
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ.get('RH',''))
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):
 os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(P+'/'+n,'w').write(t)
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n')
put('squeal.config.json','{"nodeTest":[{"name":"app","include":["t/*.test.mjs"]}],"inputs":["data/**"],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}')
S={'shared':1,**{f'm{i}':1 for i in range(K)},**{f'd{i}':1 for i in range(K)}}
name=lambda k:f'data/{k}.txt' if k[0]=='d' else f'src/{k}.mjs'
def write(k,v):S[k]=v;put(name(k),str(v) if k[0]=='d' else f'export const v={v};\n')
for k in S:write(k,1)
tests=[f't/z{i:02}.test.mjs' for i in range(K)]
for i,t in enumerate(tests):put(t,f"import test from 'node:test';import fs from 'node:fs';import{{v as a}}from'../src/shared.mjs';import{{v as b}}from'../src/m{i}.mjs';test('x',async()=>{{const d=fs.readFileSync('data/d{i}.txt','utf8');await new Promise(r=>setTimeout(r,{R.choice([0,0,30,150])}));if(a<1||b<1||+d<1)throw Error('wrong')}});")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
ok=lambda i:S['shared']>0 and S[f'm{i}']>0 and S[f'd{i}']>0
def read(r):
 try:j=json.loads(r.stdout)
 except ValueError:return {}
 return {f['path']:f['verdict'] if f['state']=='current' else f['state'] for f in (j.get('wait') or {}).get('testFiles',[])}
LOG=[];T0=time.time();bad=asked=seen=0;n=1
def change():
 global n
 k=R.choice(['shared']*5+[R.choice(list(S)) for _ in range(5)]);n+=1;LOG.append((round(time.time()-T0,2),k));write(k,R.choice([n,n,-n,S[k],1,0]))
try:
 run(SQ,'start');write('shared',2);run(SQ,'status','--wait','60000',*tests)
 for s in range(N):
  for _ in range(R.randint(1,4)):change();time.sleep(R.choice([0,.05,.2,.4,.8]))
  for _ in range(R.randint(0,3)):
   W=R.choice(['150','600','2500']);b=time.time();r=run(SQ,'status','--wait',W,'--json',*tests);j=read(r);asked+=r.returncode in(0,1);j=j if r.returncode in(0,1) else {};seen+=len(j)
   w=[t for i,t in enumerate(tests) if j.get(t) in('pass','fail') and j[t]!=('pass' if ok(i) else 'fail')]
   if w:bad+=1;print('WRONG at once',s,[(t[2:5],j[t],S['m%d'%int(t[3:5])],S['d%d'%int(t[3:5])]) for t in w][:4],len(w),'shared',S['shared'],'asked at',round(b-T0,2),'took',round(time.time()-b,2),'wait',W,'exit',r.returncode,LOG[-3:]);x=json.loads(r.stdout);print('   ',json.dumps({k:v for k,v in x.items() if k not in('testFiles','scores','failures')})[:900]);print('   ',[f for f in x['wait']['testFiles'] if f['path']==w[0]])
   if R.random()<.5:change()
  if R.random()<.5 or s==N-1:
   if R.random()<.15:run(SQ,'stop');change();run(SQ,'start')
   r=run(SQ,'status','--wait','60000','--json',*tests);j=read(r);w=[(t[2:5],j.get(t),S[f'm{i}'],S[f'd{i}'],S['shared']) for i,t in enumerate(tests) if j.get(t)!=('pass' if ok(i) else 'fail')]
   if w:bad+=1;print('WRONG at rest',s,w[:3],len(w),r.returncode,r.stderr[:200])
finally:
 run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)
print('seed',SEED,'steps',N,'questions',asked,'answers',seen,'wrong',bad,flush=True)

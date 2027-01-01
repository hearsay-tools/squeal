# asks.py <squeal> <files> <rounds> [pace]: waits for a named test while edits go on; prints each question of the command from TMPDIR/asks.log
import json,os,shutil,subprocess as sp,sys,tempfile,threading,time
import signal;signal.signal(signal.SIGTERM,lambda*a:sys.exit(1))
SQ,N,K=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]);PACE=float(sys.argv[4]) if len(sys.argv)>4 else .8;NAME=sys.argv[5] if len(sys.argv)>5 else 't/e.test.mjs'
H=tempfile.mkdtemp(prefix='a-',dir=os.environ['TMPDIR']);os.chmod(H,0o700);P=H+'/repo';os.makedirs(P+'/node_modules')
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ['RH'])
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):
 os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(P+'/'+n,'w').write(t)
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n')
put('squeal.config.json','{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}')
src=lambda n,v:put(n+'.mjs',f'export const v={v};\n')
for i in range(N):
 s=i//20
 if i%20==0:src(f'm{s}',0)
 put(f't/z{i:05}.test.mjs',f"import test from 'node:test';import{{v}}from'../m{s}.mjs';test('x',()=>{{}});")
LOG=lambda w:f"(await import('node:fs')).appendFileSync('{H}/runs','{w} '+v+' '+Date.now()+'\\n');"
for n in 'abcde':src(n,0);put(f't/{n}.test.mjs',f"import test from 'node:test';import{{v}}from'../{n}.mjs';test('x',async()=>{{{LOG('s') if n=='e' else ''}await new Promise(r=>setTimeout(r,{9000 if n=='e' else 1}));{LOG('e') if n=='e' else ''}}},{{timeout:20000}});")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
stop=threading.Event()
def edits():
 i=0
 while not stop.wait(PACE):i+=1;src('abcd'[i%4],i)
try:
 run(SQ,'start');run(SQ,'status','--json','--wait','90000','t/a.test.mjs')
 th=threading.Thread(target=edits);th.start();L=H+'/asks.log';seen=0
 for k in range(1,K+1):
  src('e',k);b=time.time();r=run(SQ,'status','--json','--wait','30000',NAME);d=time.time()-b
  l=open(L).read().split('\n')[:-1] if os.path.exists(L) else [];print(f'{d:.2f}s code={r.returncode}',*[x[4:] for x in l[seen:]],sep='\n    ',flush=True);seen=len(l);print('   runs',[(x.split()[0],int(x.split()[1]),round(int(x.split()[2])/1000-b,1)) for x in open(H+'/runs').read().split('\n')[:-1] if x.split()[1]==str(k)],flush=True)
finally:
 stop.set();run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)

# told.py <shape>: what the run command waits for, beside the daemon's own rows
import json,os,subprocess as sp,sys,tempfile,threading,time,shutil
T=os.environ['TMPDIR'];SQ=os.environ.get('SQ') or T+'/t18/rust/target/debug/squeal';NM=T+'/../../../..'
W=os.environ.get('NM') or 'node_modules/'
H=tempfile.mkdtemp(prefix='told-',dir=T);os.chmod(H,0o700);P=H+'/repo';os.mkdir(P);os.makedirs(P+'/node_modules')
for n in('vitest','@vitest'):os.symlink(os.path.realpath(W+n),P+'/node_modules/'+n)
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H)
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(P+'/'+n,'w').write(t)


B={'look':"fs.existsSync('out/NAME/d');",'mk':"fs.mkdirSync('out/NAME/d',{recursive:true});"}
W="fs.writeFileSync('out/NAME/d/shot-'+Date.now()+'.txt','x');"
C="execFileSync('/bin/sh',['-c','date +%N > out/NAME/d/shot-'+Date.now()]);"
F={'own-look':B['mk']+B['look']+W,'look-own':B['look']+B['mk']+W,'child-look':B['mk']+B['look']+C,
'stat-own':"fs.statSync('out/NAME/d');"+W,
'own-list':B['mk']+"fs.readdirSync('out/NAME/d');"+W,'child-list':B['mk']+"fs.readdirSync('out/NAME/d');"+C,
'own-back':"const p='out/NAME/d/s'+Date.now();fs.writeFileSync(p,'1');fs.readFileSync(p);",
'back-exists':"const p='out/NAME/d/s'+Date.now();if(!fs.existsSync(p))fs.writeFileSync(p,'1');fs.readFileSync(p);",
'child-back':"const p='out/NAME/d/s'+Date.now();execFileSync('/bin/sh',['-c','date +%N > '+p]);fs.readFileSync(p);",
'same-over':"fs.writeFileSync('out/NAME/d/a.txt',''+Date.now());fs.readFileSync('out/NAME/d/a.txt');",
'own-read':"fs.readFileSync('out/NAME/d/old');fs.writeFileSync('out/NAME/d/old',''+Date.now());",'plain':''}
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\nout/\n');put('src.mjs','export const ok=true;\n')
put('vitest.config.mjs',"export default{test:{globals:true,testTimeout:60000,include:['*.test.mjs']}};")
put('squeal.config.json','{"coverage":{"enabled":false}}')
for n,b in F.items():
 put('out/'+n+'/d/old','1')
 put(n+'.test.mjs',"import fs from 'node:fs';import{execFileSync}from'node:child_process';import{ok}from'./src.mjs';test('works',()=>{fs.appendFileSync('../ends','"+n+" ');"+b.replace('NAME',n)+"if(!ok)throw Error('ouch')});")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
t0=time.time();say=lambda*a:print(round(time.time()-t0,1),*a,flush=True)
def counts():
 r=open(H+'/ends').read().split() if os.path.exists(H+'/ends') else []
 return {n:r.count(n) for n in F}
def phase(what,wait):
 a=counts();time.sleep(wait);b=counts()
 import json as j
 d=j.loads(run(SQ,'status','--json').stdout or '{}')
 import sqlite3;c=sqlite3.connect("file:"+P+"/.git/squeal/store.sqlite?mode=ro",uri=True)
 st={}
 for p,o,v,su in c.execute("select c.test_path,s.outcome,s.validity,s.summary from known_states s join checks c on c.id=s.check_id where c.kind='file' or s.outcome='fail'"):st.setdefault(p[:-9],[]).append((o,v,(su or '')[:130]))
 print('##',what)
 for n in F:print(f'{n:12} {b[n]-a[n]}x',*st.get(n,[]))
say(run(SQ,'start').returncode);
try:
 phase('start',int(sys.argv[1]));put('src.mjs','export const ok=true;//1\n');phase('edit',int(sys.argv[1]));phase('at rest',60);
finally:
 run(SQ,"stop");shutil.rmtree(H)

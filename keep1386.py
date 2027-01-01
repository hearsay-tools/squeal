# keep1386.py <label> <vitest|node> <node bin dir> <command...>: does an old pass stay when a listed folder has a new name
import json,os,shutil,sqlite3,subprocess as sp,sys,tempfile,time
L,RUN,ND,SQ=sys.argv[1],sys.argv[2],sys.argv[3],sys.argv[4:]
PK=os.environ['PK'];H=tempfile.mkdtemp(prefix='k-',dir=os.environ['TMPDIR']);os.chmod(H,0o700);P=H+'/repo';os.makedirs(P+'/node_modules')
env=dict(PATH=ND+':'+os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H)
if 'RH' in os.environ and L.startswith('line'):env['SQUEAL_RUNNER_HOST']=os.environ['RH']
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(P+'/'+n,'w').write(t)
LIST={'self':"fs.readdirSync(d)",
'ls':"execFileSync('ls',[d],{encoding:'utf8'}).split('\\n')",
'child':"execFileSync(process.execPath,['-e','process.stdout.write(require(\"node:fs\").readdirSync(process.argv[1]).join(\"\\\\n\"))',d],{encoding:'utf8'}).split('\\n')",
'worker':"await new Promise((r,x)=>{const w=new Worker('const{parentPort:p,workerData:d}=require(\"node:worker_threads\");p.postMessage(require(\"node:fs\").readdirSync(d))',{eval:true,workerData:d});w.on('message',r);w.on('error',x)})",
'blind':"[]"}
HEAD="import fs from 'node:fs';import{execFileSync}from'node:child_process';import{Worker}from'node:worker_threads';import{ok}from'./src.mjs';"
HEAD+={'vitest':"import{test}from'vitest';",'node':"import test from'node:test';"}[RUN]
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\nout/\n');put('src.mjs','export const ok=true;\n')
if RUN=='vitest':
 for n in('vitest','@vitest'):os.symlink(os.path.realpath(PK+n),P+'/node_modules/'+n)
 put('vitest.config.mjs',"export default{test:{testTimeout:60000,include:['*.test.mjs']}};");put('squeal.config.json','{"coverage":{"enabled":false}}')
else:put('squeal.config.json','{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}')
for rm in('rm','stay'):
 for k,b in LIST.items():
  n=k+'-'+rm
  put(f'out/{n}/d/made','1')
  tail="fs.rmSync(d,{recursive:true,force:true});fs.mkdirSync(d);fs.writeFileSync(d+'/made','1');" if rm=='rm' else ""
  put(n+'.test.mjs',HEAD+f"test('works',async()=>{{fs.appendFileSync('../ends','{n} ');const d='out/{n}/d';const names={b};if(names.includes('bad')||!ok)throw Error('found bad');{tail}}});")
F=[k+'-'+rm for rm in('rm','stay') for k in LIST]
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
def counts():
 r=open(H+'/ends').read().split() if os.path.exists(H+'/ends') else []
 return {n:r.count(n) for n in F}
def rest(mx,quiet=12):
 last=counts();b=q=time.time()
 while time.time()-b<mx and time.time()-q<quiet:
  time.sleep(1);c=counts()
  if c!=last:last,q=c,time.time()
def saved():
 c=sqlite3.connect("file:"+P+"/.git/squeal/store.sqlite?mode=ro",uri=True);st={}
 for p,o,v in c.execute("select c.test_path,s.outcome,s.validity from known_states s join checks c on c.id=s.check_id where c.kind='file' or s.outcome='fail'"):st.setdefault(p[:-9],set()).add(f'{o}/{v}')
 return st
def ask(n):
 r=run(*SQ,'status','--json','--wait','40000',n+'.test.mjs')
 try:
  s=json.loads(r.stdout)['selection'];f=s['testFiles'][0];return r.returncode,s.get('result'),f.get('state'),f.get('verdict')
 except Exception as e:return r.returncode,repr(e)[:80],(r.stdout+r.stderr)[:150]
try:
 r=run(*SQ,'start');print('##',L,RUN,run(*SQ,'--version').stdout.strip(),run('node','--version').stdout.strip(),'start',r.returncode,(r.stdout+r.stderr)[:200] if r.returncode else '',flush=True)
 rest(60);a=counts();st=saved();before={n:ask(n) for n in F};b=counts();again={n:ask(n) for n in F};b2=counts()
 for n in F:open(P+f'/out/{n}/d/bad','w').close()
 rest(25,8);c=counts();after={n:ask(n) for n in F};e=counts()
 def kind(n,x,ran):return 'KEPT' if x[n][0]==0 and not ran else 'fail' if x[n][0]==1 else 'pass+ran' if x[n][0]==0 else 'none'
 res={n:[kind(n,after,e[n]-b2[n])] for n in F};base=e
 def step(name):
  global base
  rest(25,8);x={n:ask(n) for n in F};y=counts()
  for n in F:res[n].append(kind(n,x,y[n]-b2[n]))
 put('other.mjs','export const a=1;\n');step('edit')
 run(*SQ,'stop');time.sleep(3);r=run(*SQ,'start');print('restart',r.returncode,flush=True);step('restart')
 for n in F:print(f'{L:7} {RUN:6} {ND.split("/")[-3]:8} {n:12} before {again[n][1:3]} => at rest {res[n][0]:9} after another edit {res[n][1]:9} after a restart {res[n][2]:9} runs since the name +{counts()[n]-b2[n]} there={os.path.exists(P+f"/out/{n}/d/bad")}',flush=True)
finally:
 run(*SQ,'stop');shutil.rmtree(H,ignore_errors=True)

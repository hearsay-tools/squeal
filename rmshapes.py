# rmshapes.py <label> <node bin dir> <command...>: which bodies get a saved result
import json,os,shutil,sqlite3,subprocess as sp,sys,tempfile,time
L,ND,SQ=sys.argv[1],sys.argv[2],sys.argv[3:]
NM=os.environ['NM'];PK=os.environ['PK'];H=tempfile.mkdtemp(prefix='rm-',dir=os.environ['TMPDIR']);os.chmod(H,0o700);P=H+'/repo';os.makedirs(P+'/node_modules')
for n in('vitest','@vitest'):os.symlink(os.path.realpath(NM+n),P+'/node_modules/'+n)
for n in('fs-extra','rimraf','del'):
 if os.path.exists(PK+n):os.symlink(os.path.realpath(PK+n),P+'/node_modules/'+n)
env=dict(PATH=ND+':'+os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H)
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(P+'/'+n,'w').write(t)
D="const d='out/NAME/d';";O="{recursive:true,force:true}";M="fs.mkdirSync(d);";W="fs.writeFileSync(d+'/s',''+Date.now());";R="fs.readFileSync(d+'/s');"
rm={'sync':f"fs.rmSync(d,{O});",'call':f"await new Promise((r,x)=>fs.rm(d,{O},e=>e?x(e):r()));",'prom':f"await fs.promises.rm(d,{O});",
'retry':"await fs.promises.rm(d,{recursive:true,force:true,maxRetries:3,retryDelay:10});"}
F={}
for k,b in rm.items():F[k+'-read']=D+b+M+W+R;F[k+'-only']=D+b+M+W
F['none-read']=D+W+R
F['cp']=D+f"fs.cpSync('src',d,{{recursive:true}});";F['cp-prom']=D+f"await fs.promises.cp('src',d,{{recursive:true}});"
F['mkdtemp']=D+"const t=fs.mkdtempSync(d+'/t-');fs.writeFileSync(t+'/a','1');fs.readFileSync(t+'/a');await fs.promises.rm(t,{recursive:true});"
I="const m=await import('PKG');const x=m.default??m;"
F['extra-empty']=D+I.replace('PKG','fs-extra')+"await x.emptyDir(d);"+W+R
F['extra-emptySync']=D+I.replace('PKG','fs-extra')+"x.emptyDirSync(d);"+W+R
F['extra-remove']=D+I.replace('PKG','fs-extra')+"await x.remove(d);"+M+W+R
F['rimraf']=D+"const {rimraf}=await import('rimraf');await rimraf(d);"+M+W+R
F['lists']=D+"fs.readdirSync(d);"+W
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\nout/\n');put('src.mjs','export const ok=true;\n');put('src/a','1')
put('vitest.config.mjs',"export default{test:{globals:true,testTimeout:60000,include:['*.test.mjs']}};");put('squeal.config.json','{"coverage":{"enabled":false}}')
for n,b in F.items():
 put('out/'+n+'/d/old','1')
 put(n+'.test.mjs',"import fs from 'node:fs';import{ok}from'./src.mjs';test('works',async()=>{fs.appendFileSync('../ends','"+n+" ');"+b.replace('NAME',n)+"if(!ok)throw Error('ouch')});")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
def counts():
 r=open(H+'/ends').read().split() if os.path.exists(H+'/ends') else []
 return {n:r.count(n) for n in F}
def rest(mx):
 last=counts();b=q=time.time()
 while time.time()-b<mx and time.time()-q<12:
  time.sleep(1);c=counts()
  if c!=last:last,q=c,time.time()
def phase(what):
 a=counts() if what!='start' else {n:0 for n in F};rest(70);b=counts()
 c=sqlite3.connect("file:"+P+"/.git/squeal/store.sqlite?mode=ro",uri=True);st={}
 for p,o,v,su in c.execute("select c.test_path,s.outcome,s.validity,s.summary from known_states s join checks c on c.id=s.check_id where c.kind='file' or s.outcome='fail'"):st.setdefault(p[:-9],[]).append(f'{o}/{v} {(su or "")[:110]}')
 for n in F:print(f'{L:14} {what:5} {n:16} {b[n]-a[n]}x',' | '.join(st.get(n,['-'])),flush=True)
try:
 r=run(*SQ,'start');print('##',L,run(*SQ,'--version').stdout.strip(),run('node','--version').stdout.strip(),'start',r.returncode,(r.stdout+r.stderr)[:200] if r.returncode else '',flush=True)
 phase('start');put('src.mjs','export const ok=true;//1\n');phase('edit')
finally:
 run(*SQ,'stop');shutil.rmtree(H,ignore_errors=True)

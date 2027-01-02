# big.py <squeal> <scene> <files> [edits]: a folder with many files, and a test that makes new names each time; answers and names in the record
import re,json,os,shutil,sqlite3,subprocess as sp,sys,tempfile,time
SQ,V,F,N,RD,RR=sys.argv[1],sys.argv[2],5,3,sys.argv[3],sys.argv[4];T=os.environ['TMPDIR'];H=tempfile.mkdtemp(prefix='g-',dir=T);P=H+'/repo';os.makedirs(P+'/src');os.makedirs(H+'/t')
os.symlink(os.environ['NM'],P+'/node_modules')
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H+'/t',XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ.get('RH',''))
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):
 os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(P+'/'+n,'w').write(t)
put('package.json','{"type":"module","devDependencies":{"vitest":"4"}}');put('.gitignore','node_modules\n/tmp/\n/out/\n');put('vitest.config.ts','export default {}\n')
put('squeal.config.json','{"coverage":{"enabled":false},"baseline":{"onStart":"run"}}');put('src/index.ts','export const a=0;\n')
D={'import':'','tmp':'tmp/','keep':'tmp/','fix':'fixtures/','fixname':'fixtures/','probe':'fixtures/','rootdir':'','keepnew':'tmp/','keepsame':'tmp/','keepfile':'tmp/','keepfirst':'out/','keeplist':'tmp/','keepcount':'tmp/','keepmk':'tmp/','keepdeep':'tmp/'}[V]
for i in range(F):put(f'{D}x{i}.txt','')
D=='out/' or put(D+'x.txt','')
W=repr(P+'/'+D)
body={'import':"const d=fs.mkdtempSync(path.join(os.tmpdir(),'one-'));const f=path.join(d,'m.mjs');fs.writeFileSync(f,'export const b=1');expect((await import(f)).b).toBe(1);fs.rmSync(d,{recursive:true});",
'tmp':f"const d=fs.mkdtempSync({W}+'one-');fs.writeFileSync(d+'/f','1');expect(fs.readFileSync(d+'/f','utf8')).toBe('1');fs.rmSync(d,{{recursive:true}});",
'keep':f"const d=fs.mkdtempSync({W}+'one-');fs.writeFileSync(d+'/f','1');expect(fs.readFileSync(d+'/f','utf8')).toBe('1');",
'keepnew':f"const d={W}+'one-'+process.pid+Date.now();fs.mkdirSync(d);fs.writeFileSync(d+'/f','1');expect(fs.readFileSync(d+'/f','utf8')).toBe('1');",
'keepsame':f"const d={W}+'one';fs.mkdirSync(d,{{recursive:true}});fs.writeFileSync(d+'/f','1');expect(fs.readFileSync(d+'/f','utf8')).toBe('1');",
'keepfile':f"const d={W}+'one-'+process.pid+Date.now();fs.writeFileSync(d,'1');expect(fs.readFileSync(d,'utf8')).toBe('1');",
'keepdeep':f"const d=fs.mkdtempSync({W}+'one-');fs.mkdirSync(d+'/a/b',{{recursive:true}});fs.writeFileSync(d+'/a/b/f','1');expect(fs.existsSync(d+'/none')).toBe(false);expect(fs.readdirSync(d+'/a')).toEqual(['b']);expect(fs.readFileSync(d+'/a/b/f','utf8')).toBe('1');",
'keeplist':f"const d=fs.mkdtempSync({W}+'one-');fs.writeFileSync(d+'/f','1');expect(fs.readFileSync(d+'/f','utf8')).toBe('1');expect(fs.readdirSync({W}).length).toBeGreaterThan(0);",
'keepmk':f"fs.mkdirSync({W},{{recursive:true}});const d=fs.mkdtempSync({W}+'one-');fs.writeFileSync(d+'/f','1');expect(fs.readFileSync(d+'/f','utf8')).toBe('1');",
'keepcount':f"fs.mkdirSync({W},{{recursive:true}});const d=fs.mkdtempSync({W}+'one-');fs.writeFileSync(d+'/f','1');expect(fs.readFileSync(d+'/f','utf8')).toBe('1');expect(fs.readdirSync({W}).length).toBeGreaterThan(0);",
'keepfirst':f"fs.mkdirSync({W},{{recursive:true}});const d=fs.mkdtempSync({W}+'one-');fs.writeFileSync(d+'/f','1');expect(fs.readFileSync(d+'/f','utf8')).toBe('1');",
'rootdir':f"const d=fs.mkdtempSync({W}+'one-');fs.writeFileSync(d+'/f','1');expect(fs.readFileSync(d+'/f','utf8')).toBe('1');fs.rmSync(d,{{recursive:true}});",
'fix':f"const d={W}+'out.tmp';fs.writeFileSync(d,'1');expect(fs.readFileSync(d,'utf8')).toBe('1');fs.rmSync(d);",
'fixname':f"const d={W}+'out-'+process.pid+'-'+Date.now()+'.tmp';fs.writeFileSync(d,'1');expect(fs.readFileSync(d,'utf8')).toBe('1');fs.rmSync(d);",
'probe':f"expect(fs.existsSync({W}+'none-'+Date.now())).toBe(false);"}[V]
put('a.test.ts',"import {test,expect} from 'vitest';import fs from 'node:fs';import os from 'node:os';import path from 'node:path';import {a} from './src/index';\ntest('x',async()=>{"+body+"expect(a).toBeLessThan(9)});\n")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
def names():
 r=n=0
 for f in sp.run(['find',H,'-name','store.sqlite'],capture_output=True,text=True).stdout.split():
  db=sqlite3.connect('file:'+f+'?mode=ro',uri=True)
  try:r=db.execute('select count(*) from runs').fetchone()[0]
  except Exception:r='?'
  for k,v in db.execute("select key,value from meta where key glob 'observed.*'"):n=len({x for l in json.loads(v).values() for x in l})
 return r,n
try:
 out=[]
 def edit(sq,i):
  put('src/index.ts',f'export const a={i};\n');r=run(sq,'status','--wait','20000','src/index.ts');time.sleep(.5);return r.returncode,names()[0]
 run(SQ,'start');out.append(('wrote',*edit(SQ,1)));run(SQ,'stop')
 said=sp.run(['grep','-rlaF','unshown',H+'/repo/.squeal',*[H+'/'+d for d in os.listdir(H) if d!='repo']],capture_output=True,text=True).stdout.split()
 said=[f for f in said if 'node_modules' not in f and not f.endswith('.mjs') and not f.endswith('.cjs')]
 env['SQUEAL_RUNNER_HOST']=RR
 run(RD,'start');time.sleep(1);r=run(RD,'status','--wait','20000','src/index.ts');out.append(('read',r.returncode,names()[0]))
 out.append(('read after an edit',*edit(RD,2)));out.append(('back to the first',*edit(RD,1)))
 print('CROSS',V,os.path.basename(SQ),'->',os.path.basename(RD),'(exit, runs):',*out,'files that hold the flag:',len(said),[re.sub('[0-9a-f-]{16,}','#',f.replace(H,'')) for f in said][:4],flush=True)
finally:
 run(RD,'stop');run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)

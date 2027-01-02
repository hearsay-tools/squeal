# came1418.py <base squeal> <head squeal> <asks|outside> <files|branch> [once|stopped]
# A name below a folder passes while it is missing and the folder is there. The clean-up drops the
# name. Then the name comes with what makes the test fail. Prints what each Squeal says.
import os,shutil,subprocess as sp,sys,tempfile,time,sqlite3,json,signal
BASE,HEAD,KIND,HOW=sys.argv[1:5];MORE=sys.argv[5:];T=os.environ['TMPDIR'];H=tempfile.mkdtemp(prefix='w-',dir=T);P=H+'/repo';os.makedirs(P+'/src');os.makedirs(H+'/t');os.makedirs(H+'/out/deep')
os.symlink(os.environ.get('NM',T+'/x1396/node_modules'),P+'/node_modules')
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H+'/t',XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ.get('RH',''),GIT_AUTHOR_NAME='x',GIT_AUTHOR_EMAIL='x@example.org',GIT_COMMITTER_NAME='x',GIT_COMMITTER_EMAIL='x@example.org')
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
git=lambda*a:run('git',*a)
def put(n,t):
 os.makedirs(os.path.dirname(P+'/'+n) or P,exist_ok=True);open(P+'/'+n,'w').write(t)
open(H+'/out/deep/m.mjs','w').write('export const b=1')
put('package.json','{"type":"module","devDependencies":{"vitest":"4"}}');put('.gitignore','node_modules\n');put('vitest.config.ts','export default {}\n')
put('squeal.config.json','{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}');put('src/index.ts','export const a=0;\n')
if KIND=='asks':
 TOP='gen';NAME='gen/client/flags.json';BAD='{"ok":false}'
 body="if(existsSync('gen')&&existsSync('gen/client/flags.json'))expect(JSON.parse(readFileSync('gen/client/flags.json','utf8')).ok).toBe(true)"
else:
 TOP=H.split('/')[1];NAME=H[1:]+'/out/deep/m.mjs';BAD='export const b=2'
 body=f"const f={H+'/out/deep/m.mjs'!r};expect((await import(f)).b).toBe(1)"
put('a.test.ts',f"import {{test,expect}} from 'vitest';import {{existsSync,readFileSync}} from 'node:fs';import {{a}} from './src/index';test('x',async()=>{{{body};expect(a).toBe(a)}});\n")
git('init','-q','-b','main');git('add','-A');git('commit','-qm','x')
if HOW=='branch':
 for b,n,t in(('one',TOP+'/other.mjs','1'),('two',NAME,BAD)):
  git('checkout','-qb',b,'main');put(n,t);git('add','-A','-f');git('commit','-qm',b)
 git('checkout','-q','main')
def state(s):
 if HOW=='branch':
  r=git('checkout','-q',s)
  if r.returncode:print(r.stderr)
  return
 shutil.rmtree(P+'/'+TOP,ignore_errors=True)
 if s=='one':put(TOP+'/other.mjs','1')
 if s=='two':put(NAME,BAD)
def sql(q,*a):
 d=sqlite3.connect(P+'/.git/squeal/store.sqlite',timeout=20);r=d.execute(q,a).fetchall();d.commit();d.close();return r
runs=lambda:sql('select count(*) from runs')[0][0]
def st(sq,label):
 time.sleep(1.5);r=run(sq,'status','--wait','25000','a.test.ts');print(f'  {label:34}',r.returncode,'| runs',runs(),'|',' / '.join(l.strip() for l in r.stdout.split('\n') if 'a.test' in l or 'assed' in l or 'ailed' in l or 'no known' in l)[19:130],flush=True)
def stop(sq):
 run(sq,'stop')
 for _ in range(100):
  o=[]
  for p in os.listdir('/proc'):
   try:
    if p.isdigit() and H.encode() in open(f'/proc/{p}/environ','rb').read():o.append(p)
   except OSError:pass
  if not o:return
  time.sleep(.1)
 print('still there',o)
names=lambda:json.loads(sql("select value from meta where key glob 'observed.*'")[0][0])['a.test.ts']
try:
 run(BASE,'start');put('src/index.ts','export const a=1;\n');st(BASE,'nothing there')
 state('one');st(BASE,'the folder is there');state('main');st(BASE,'gone again');print('  record',[n.replace(H[1:],'H') for n in names()]);stop(BASE)
 if BASE!=HEAD or 'plant' in MORE:
  k,v=sql("select key,value from meta where key glob 'observed.*'")[0];j=json.loads(v)
  j['a.test.ts']=sorted(set(j['a.test.ts'])|{NAME+x for x in('','.js','.ts','/index.js')}|{f'{os.path.dirname(NAME)}/n{i}.mjs' for i in range(40)}-({TOP} if 'once' in MORE else set()))
  if 'once' in MORE:j['a.test.ts']=[n for n in j['a.test.ts'] if n!=TOP]
  sql('update meta set value=? where key=?',json.dumps(j,separators=(',',':')),k);sql("delete from meta where key='dev.upgrade.032-1418'")
 run(HEAD,'start');st(HEAD,'after the update');print('  record',len(names()),'names, list',sql("select value from meta where key='dev.inventory.standIns'"))
 if 'stopped' in MORE:stop(HEAD)
 state('two')
 if 'stopped' in MORE:run(HEAD,'start')
 st(HEAD,'the name came, it must fail')
 state('one');st(HEAD,'only the folder again');state('main');st(HEAD,'gone again')
finally:
 run(HEAD,'stop');shutil.rmtree(H,ignore_errors=True)

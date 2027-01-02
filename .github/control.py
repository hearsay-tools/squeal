import json,os,sys,time,tempfile,subprocess as sp,sqlite3
from pathlib import Path as P
T=P(os.environ['TMPDIR']); mono=time.monotonic
home=P(tempfile.mkdtemp(dir=T));r=home/'work';r.mkdir();(home/'tmp').mkdir(); binary=T/'bin'/sys.argv[2]
dist=P.cwd()/'plugins/claude-code/dist'; env=dict(PATH=os.environ['PATH'],HOME=str(home),TMPDIR=str(home/'tmp'),XDG_RUNTIME_DIR=str(home),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(dist/'cli/squeal.mjs'),SQUEAL_CI_DIST=str(dist))
coverage=sys.argv[1]=='yes'; print('COVERAGE',coverage)
def write(f,s):
 p=r/f;p.parent.mkdir(parents=True,exist_ok=True); t=home/('new'+p.name);t.write_text(s);t.replace(p)
def cmd(*a):
 start=mono(); p=sp.run(a,env=env,cwd=r,text=True,capture_output=True,timeout=50);print('CMD',str(a[0]).split('/')[-1],*a[1:],p.returncode,round(mono()-start,3),p.stderr[:220]);return p

def start(): assert cmd(binary,'start').returncode==0
def stop(): assert cmd(binary,'stop').returncode==0

def setup(n=1):return 'export const value = globalThis.S = '+str(n)+';'
def config(name='setup.mjs'):
 projects=[{'test':{'name':'one','include':['t/[abcd].test.mjs'],'setupFiles':['./'+name] if name else []}},{'test':{'name':'two','include':['t/[ef].test.mjs'],'setupFiles':['./other.mjs']}}]
 write('vitest.config.mjs','export default '+json.dumps({'test':{'cache':False,'projects':projects}})+';')

def test(name,source,expr):
 write('t/'+name+'.test.mjs',"import {it} from 'vitest';import fs from 'node:fs'; import edit from '../source.mjs';"+source+'''it('result',async()=>{
 fs.appendFileSync('../events','''+repr(name)+'''+':'+edit+'\\n');
 if(edit===20||edit===24){for(let i=0;i<160&&!fs.existsSync('../release');i++)await new Promise(r=>setTimeout(r,25));}
 if(edit%2===0||!(('''+expr+''')))throw Error('RED '+edit);
});''')
def source(n):write('source.mjs',f'export default {n};')
def events():return (home/'events').read_text().splitlines()
def wait(label,bad,paths='abcdef'):
 p=cmd(binary,'status','--wait','8000','--json','t');v=json.loads(p.stdout);w=v['wait']; files={(f.get('testFile') or f)['path']:f.get('verdict') if f['state']=='current' else f['state'] for f in w['testFiles']}; expected={'t/'+n+'.test.mjs':('fail' if n in bad else 'pass') for n in paths};ok=files==expected and p.returncode==int(bool(bad)) and w['complete'];print('ANSWER',label,'want',bad or '-',files,'OK',ok,'rev',v.get('revision'),'events',events()[-8:]);
 if not ok: print('DETAIL',str(w)[:1500],p.stderr[:600]);errors.append(label)
 if not ok:
  print('STATE',cmd(binary,'status').stdout[:1000]); print('QUEUE',[(f['path'],f['state'],f.get('reason')) for f in w['testFiles']]);print('LAST',sqlite3.connect('file:'+str(r/'.git/squeal/store.sqlite')+'?mode=ro',uri=True).execute('select revision,started_at,ended_at,substr(test_files,1,80) from runs order by rowid desc limit 6').fetchall())
  if p.returncode!=3 or not any(a=='pending' for a in files.values()):raise Exception('wrong answer',files)
  for name,what in files.items():
   if what!='pending':assert what==expected[name]

def wait_body(turn=20):
 end=mono()+18
 while not any(e.endswith(':'+str(turn)) for e in events()):
  if mono()>end:raise Exception('no body',events()[-9:])
  time.sleep(.015)

(home/'events').touch();(r/'node_modules').mkdir();(r/'node_modules/vitest').symlink_to(P.cwd()/'node_modules/vitest');write('.gitignore','node_modules/\n');write('package.json','{"name":"example","type":"module"}');write('squeal.config.json',json.dumps({'coverage':{'enabled':coverage},'runner':{'tierSize':1},'baseline':{'onStart':'lookup-then-run-missing'},'observe':{'runtimeInputs':True}}));source(1);config();write('setup.mjs',setup());write('other.mjs',setup(3));test('a','','(globalThis.S??1)===1');test('b',"import {value} from '../setup.mjs';",'value===1');test('c','',"fs.readFileSync('setup.mjs','utf8').includes('= 1;')");test('d','','(globalThis.S??1)===1');test('e','','globalThis.S===3');test('f','',"(await import(['..','setup.mjs'].join('/'))).value===1");
for args in [('init','-qb','main'),('add','.'),('-c','user.name=x','-c','user.email=x@example.org','commit','-qm','seed')]:assert cmd('git',*args).returncode==0
errors=[]
try:
 start();wait('initial','');source(2);wait('wide-red','abcdef');source(3);wait('wide-green','');write('setup.mjs',setup(2));wait('edited','abcdf');write('other.mjs',setup(4));wait('second','abcdef');write('other.mjs',setup(3));config(None);wait('removed','bcf');write('setup.mjs',setup());wait('without-green','');stop();start();write('setup.mjs',setup(2));wait('without-restart-red','bcf');test('b','','true');wait('lost','cf');test('d',"import {value} from '../setup.mjs';",'value===1');wait('gained','cdf');write('setup.mjs',setup());wait('without-green2','');config();wait('added','');(r/'setup.mjs').rename(r/'renamed.mjs');config('renamed.mjs');write('setup.mjs',setup());write('renamed.mjs',setup(2));wait('renamed','a');write('renamed.mjs',setup());wait('restored','');(r/'t/c.test.mjs').rename(home/'gone');wait('gone','','abdef');(home/'gone').rename(r/'t/c.test.mjs');write('setup.mjs',setup(2));wait('back-red','cdf');write('setup.mjs',setup());wait('back-green','');source(20);wait_body();source(21);time.sleep(.12);source(22);(home/'release').touch();wait('edited-again','abcdef');stop();start();wait('after-restart','abcdef');source(23);wait('last','')
 (home/'release').rename(home/'old-release');source(24);wait_body(24);stop();write('renamed.mjs',setup(2));source(25);start();wait('stop-during-run','a');write('renamed.mjs',setup());wait('green-again','');print('ERRORS',errors)
finally:cmd(binary,'stop')
print("PENDING",sys.argv[2],errors)

import sys,os,time,json,tempfile,subprocess as sp,sqlite3,shutil,random,traceback
from pathlib import Path
side,trial=sys.argv[1:]
bin=str(Path('rust/target/debug/squeal').resolve())
start=time.monotonic
sleep=time.sleep
ms=lambda t:round((start()-t)*1000)
forms=['meta','option','alias','define']
tests=[f+'.test.mjs' for f in forms]
def say(*a):print('PROBE',side,trial,*a,flush=True)
def write(p,s):p.write_text(s)
def opt(p):return p.read_text() if p.exists() else ''
def out(r):return r.stdout[-600:]+r.stderr[-600:]
def vector(s):
 a={f['path']:f['verdict'][0] if f['state']=='current' and f.get('verdict') else f['state'][0].upper() for f in s.get('selection',{}).get('testFiles',[])}
 return ''.join(a.get(f,'-') for f in tests)
def sync(p,s,wait=10):
 t=start()
 while s not in opt(p) and ms(t)<wait*1000:sleep(.005)
 return s in opt(p)
def action(x):return json.dumps(x,separators=(',',':'))
class Fixture:
 def __init__(self,v,kind='normal',flip=False):
  self.v=v;self.kind=kind;self.home=h=Path(tempfile.mkdtemp(dir='/tmp',prefix='r'))
  self.root=root=h/'root';root.mkdir();self.fixture=Path('/tmp/v'+v);self.src=self.fixture/'node_modules'
  self.env=dict(HOME=str(h),PATH=str(h)+':'+os.environ['PATH'],TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1')
  self.envname='.env.local';self.flip=flip;self.marker=h/'seen'; self.samples=[];self.stream=[]
  self.cmd('git','init','-q'); self.modules()
  for n in ('package.json','pnpm-lock.yaml'):shutil.copy(self.fixture/n,root/n)
  write(root/'.gitignore','node_modules/\n*.local\n');write(root/'README.md','no readers\n')
  write(root/'squeal.config.json',action({'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'}}));write(root/'source.mjs','export const x=1\n')
  for name in ['good','bad']:write(root/(name+'.mjs'),f'export default "{name}"\n')
  self.configure()
  self.cmd('git','add','.');self.cmd('git','-c','user.name=probe','-c','user.email=test@example.com','commit','-qm','seed')
  if kind=='remote':self.remote()
 def modules(self):
  d=self.root/'node_modules';d.mkdir()
  for pkg in ['vitest','vite']:(d/pkg).symlink_to((self.src/pkg).resolve())
 def configure(self):
  h=self.home;root=self.root;mark=str(self.marker);kind=self.kind
  add='';setup='';body=''
  if kind=='startup':add=f"fs.appendFileSync('{mark}','config\\n');await new Promise(r=>setTimeout(r,200));"
  if kind in ['setup','pull']:
   setup="globalSetup:'./setup.mjs',"
   write(root/'setup.mjs',"import fs from 'node:fs';export default function(){fs.writeFileSync('.env.local','GENERATED=1\\n')}\n")
  if kind=='temp':body="fs.writeFileSync('.env','TMP=1\\n');fs.unlinkSync('.env');"
  if kind=='same':body="fs.writeFileSync('.env.local','GENERATED=1\\n');"
  if kind=='change':body="fs.writeFileSync('.env.local','GENERATED='+Date.now());"
  write(root/'vitest.config.mjs',f'''import {{loadEnv}} from 'vite'; import fs from 'node:fs';
export default async ({{mode}})=>{{
 const e=loadEnv(mode,process.cwd(),'');const bad=(e.VITE_PROBE||'').startsWith('bad'); {add}
 return {{resolve:{{alias:{{'@choice':process.cwd()+(bad?'/bad.mjs':'/good.mjs')}}}},define:{{__FLAG__:JSON.stringify(bad?'bad':'good')}},
 test:{{{setup}cache:false,include:['*.test.mjs'],env:{{OPT:e.OPT||'good'}}}}}}}}
''')
  for i,expr in enumerate(['import.meta.env.VITE_PROBE','process.env.OPT','value','__FLAG__']):
   extra="import value from '@choice';" if i==2 else ''
   delay="await new Promise(r=>setTimeout(r,400));" if kind=='during' else ''
   write(root/tests[i],f'''import fs from 'node:fs';import {{it}} from 'vitest';import {{x}} from './source.mjs';{extra}
it('{forms[i]}',async()=>{{const bad=({expr}||'good').startsWith('bad');
fs.appendFileSync('{mark}',process.cwd()+' {forms[i]} '+(bad?'B':'G')+' '+x+'\\n');{delay}{body if i==0 else ''}
if(bad!=={str(self.flip).lower()})throw Error('wrong selection')}})''')
 def remote(self):
  h=self.home;d=h/'.config/squeal';d.mkdir(parents=True)
  pool={'target':'fake','maxLeases':1,'runners':['vitest'],'lanes':'all','planning':'remote','whenLost':'not-run','diskCheck':{'enabled':False}}
  write(d/'pools.json',action({'pools':{'box':pool},'repositories':{str(self.root):{'start':'on-demand','whenFull':'wait','stack':['box']}}}))
  ssh=h/'ssh';write(ssh,'''#!/bin/sh
set -eu
for cmd;do :;done
echo called >> "$HOME/ssh.log"
export HOME="$HOME/there"
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
''');ssh.chmod(0o700)
 def cmd(self,*args,limit=35):
  r=sp.run(args,env=self.env,cwd=self.root,capture_output=True,text=True,timeout=limit)
  if args[0]=='git' and r.returncode:raise ValueError(out(r))
  if args[0]==bin:self.stream.append(r.stdout+r.stderr)
  return r
 def cli(self,*args):return self.cmd(bin,*args)
 def status(self,*paths,wait=0):
  r=self.cli('status','--json',*([f'--wait={wait}'] if wait else []),*paths)
  if not r.stdout.strip():raise ValueError(out(r))
  return json.loads(r.stdout)
 def set(self,value):
  p=self.root/self.envname
  if value is None:p.unlink(missing_ok=True)
  else:write(p,f'VITE_PROBE={value}SYNTHETIC_1096\nOPT={value}SYNTHETIC_1096\n')
 def source(self,n):write(self.root/'source.mjs',f'export const x={n}\n')
 def launch(self):
  t=start();r=self.cli('start');self.start=ms(t)
  if r.returncode:raise ValueError(out(r))
 def wait(self,*names,limit=15000):return self.status(*(names or tests),wait=limit)
 def plain(self):
  r=self.cmd('node','node_modules/vitest/vitest.mjs','run','--reporter=json')
  b=json.loads(r.stdout);d={Path(f['name']).name:f['status'][0] for f in b['testResults']}
  return ''.join(d.get(f,'-') for f in tests)
 def poll(self,limit=9,minimum=950):
  t=start();self.samples=[];self.paths=[];last='';v={}
  while ms(t)<limit*1000:
   a=self.status();self.paths.append(a); v=self.status(*tests);s=v['selection'];z=vector(v)
   row=(a.get('revision'),s['verdict']['revision'],z,s['result'])
   if row!=last:self.samples.append((ms(t),*row));last=row
   if z in ('pppp','ffff') and ms(t)>minimum and s['result']!='none':break
   sleep(.045)
  return v
 def diagnostics(self):
  h=self.home;p=self.root/'.git/squeal/store.sqlite';leaks=[]
  def audit(path):
   if not path.is_symlink() and path.is_file() and path.stat().st_size<100000000 and b'SYNTHETIC_1096' in path.read_bytes():leaks.append(str(path.relative_to(h)))
  for path in h.rglob('*'):
   try:
    if path.name.startswith('.env') and path.parent==self.root:continue
    audit(path)
   except OSError:pass
  perms=[oct(f.stat().st_mode&0o777) for f in (p.parent,p)] if p.exists() else []
  say('audit',perms,leaks[:10],'cli',any('SYNTHETIC_1096' in l for l in self.stream))
  if trial=='pilot' and self.paths:
   say('shape',action(self.paths[-1])[:1800]);say('seen',opt(self.marker)[-600:]);say('ssh',len(opt(h/'ssh.log').splitlines()))
   if p.exists():
    with sqlite3.connect(f'file:{p}?mode=ro',uri=True) as db:
     for tbl in ['runs','results','file_states','environments','revisions']:
      try:say(tbl,str(db.execute(f'select * from {tbl} order by rowid desc limit 1').fetchone())[:400])
      except Exception as e:say(str(e))
 def close(self):
  try:self.cli('stop')
  except Exception as e:say('stop',str(e))
def edit(n,kind,op,v,name,delay):
 x=Fixture(v,kind,op=='delete');x.envname=name
 try:
  x.set({'create':None,'delete':'bad0'}.get(op,'good0'));x.launch();before='cold';hit=True
  if kind!='startup':
   initial=x.wait();before=vector(initial)
   if before!='pppp':say('initial',action(initial['selection'])[:750]);return False
   write(x.marker,'')
  if kind=='during':x.source(2);hit=sync(x.marker,' 2\n')
  if kind=='startup':hit=sync(x.marker,'config')
  sleep(delay/1000)
  if kind=='together':x.source(3)
  if op=='quick':x.set('good1');sleep(.035)
  x.set(None if op=='delete' else 'bad2');t=start()
  if kind=='startup':x.source(4)
  after=x.poll();took=ms(t);named=x.status(name,wait=6500);final=x.status(*tests);trace=opt(x.marker).count('\n');oracle=x.plain()
  say('edit',n,v,kind,op,name,delay,hit,'before',before,'after',vector(after),'named',vector(named),'final',vector(final),'plain',oracle,'startMs',x.start,'elapsed',took,'seen',trace,'poll',len(x.paths),action(x.samples))
  x.diagnostics();return hit and len(oracle)==4 and '-' not in oracle and all(c in 'pf' for c in vector(final))
 finally:x.close()
def remote(v):
 x=Fixture(v,'remote')
 try:
  x.set('bad1');x.launch();s=x.wait(limit=24000);say('remote-initial',vector(s),action(s['selection'])[:800]);x.paths=[s]
  x.set('bad2');after=x.poll(6,2500);say('remote',vector(after),action(x.samples));x.diagnostics()
 finally:x.close()
if trial=='pilot':
 for args in [(0,'rest','edit','5.0.3','.env.local',3),(1,'startup','create','4.1.10','.env.test',23)]:
  try:edit(*args)
  except Exception:traceback.print_exc()
 try:remote('5.0.3')
 except Exception:traceback.print_exc()

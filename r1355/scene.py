import os,subprocess as sp,sqlite3,time,json,re,shutil,hashlib,contextlib
from pathlib import Path
T=Path(os.environ['TMPDIR']); B=T/'r';G=Path('/sys/fs/cgroup/check1355/cpu.stat'); assert G.exists()
program={'base':[T/'base/bin/squeal'],'head':[T/'head/bin/squeal'],'stable':['node','--disable-warning=ExperimentalWarning',T/'stable/dist/cli/squeal.mjs']}
def cmd(*args,ok=True):
 p=sp.run(args,env=env,cwd=w,capture_output=True,text=True,timeout=420);msg=(p.stdout+p.stderr).strip()
 if p.returncode and ok: raise Exception((args,p.returncode,msg[-1200:]))
 return msg

def make(n,sources):
 global w,env,db
 w=B/str(n);w.mkdir(parents=True); db=w/'.git/squeal'
 env=dict(PATH=str(Path(shutil.which('node')).parent)+':/usr/bin:/bin',HOME=str(B/'h'),TMPDIR=str(B/'t'),XDG_RUNTIME_DIR=str(B/'x'),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',REVIEW1355='yes')
 for x in ('h','t','x'):(B/x).mkdir(exist_ok=True,mode=0o700)
 def put(p,data):
  path=w/p;path.parent.mkdir(parents=True,exist_ok=True);path.write_text(data+'\n')
 put('.gitignore','node_modules/');put('squeal.config.json','{"coverage":{"enabled":true}}')
 put('package.json',json.dumps(dict(name='fixture',private=True,type='module',devDependencies={'vitest':'5.0.3','vite':'8.4.0','@vitest/coverage-v8':'5.0.3'})))
 put('vitest.config.mjs','export default {test:{include:["test/*.test.mjs"],maxWorkers:4}}')
 sp.run(['pnpm','install','--config.nodeLinker=hoisted','--ignore-scripts'],cwd=w,check=True)
 groups=n//50;parts=sources-6*groups-10
 for j in range(10):put(f'src/common{j}.mjs',f'export function plus(x){{return x>{j}?x+{j}:x}}')
 for i in range(parts):put(f'src/features/feature-number-{i//10:03}/component-part-{i:04}.mjs',f'import {{plus}} from "../../common{i%10}.mjs";\nexport function run(x){{if(x==={i})return plus(x);return x?{i}:0}}')
 for g in range(groups):
  put(f'src/shared{g}.mjs',f'export const shared={g};')
  for j in range(5):
   x=g*5+j;ids=range(parts*x//(groups*5),parts*(x+1)//(groups*5));lines=[]
   for i in ids:lines.append('import '+('{run} from ' if i==ids.start else '')+f'"./features/feature-number-{i//10:03}/component-part-{i:04}.mjs";')
   put(f'src/group{x}.mjs','\n'.join(lines)+f'\nexport const call=x=>run(x);')
 for i in range(n):
  g=i//50;put(f'test/t{i}.test.mjs',f'import {{it,expect}} from "vitest";\nimport {{call}} from "../src/group{g*5+i%5}.mjs";\nimport {{shared}} from "../src/shared{g}.mjs";\nit("case{i}",()=>{{call(1);expect(shared).toBe({g})}});')
 cmd('git','init','-qb','main');cmd('git','add','.');cmd('git','-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','initial')
 print('FIXTURE',n,sources,len(list((w/'src').rglob('*.mjs'))))

def sql(q):
 try:
  with contextlib.closing(sqlite3.connect(f'file:{db}/store.sqlite?mode=ro',uri=True)) as c:return c.execute(q).fetchone()[0]
 except sqlite3.Error:return None

def procs():
 for d in Path('/proc').iterdir():
  if not d.name.isdigit():continue
  with contextlib.suppress(OSError):
   if b'REVIEW1355=yes' in (d/'environ').read_bytes() or os.readlink(d/'exe').startswith((str(T/'base/bin'),str(T/'head/bin'))):
    s=(d/'cmdline').read_bytes().replace(b'\0',b' ').decode(errors='replace');yield d,s

def cpu():return int(G.read_text().split()[1])/1e6

def calm():
 at=time.monotonic();last=cpu();start=at
 while time.monotonic()-start<180:
  time.sleep(.25);t=cpu()
  if t-last>.055:at=time.monotonic();last=t
  if time.monotonic()-at>2.6:return
 raise Exception('still busy')

def snapshot(path):
 with contextlib.closing(sqlite3.connect(f'file:{db}/code.sqlite?mode=ro',uri=True)) as c,contextlib.closing(sqlite3.connect(path)) as d:c.backup(d)

def run(n,r,label):
 sq=program[label];tag=f'{n}-{r}-{label}';cmd('git','restore','.')
 print('START',tag,cmd(*sq,'start',ok=False)[-220:]);start=time.monotonic()
 while sql('select count(*) from test_file_keys')!=n:
  if time.monotonic()-start>120:raise Exception(('listing',list(procs()),sql('select count(*) from test_file_keys')))
  time.sleep(.3)
 calm()
 if n==500:
  seen=[]
  for d,s in procs():
   if re.search(r' (daemon|--serve-live(-inherited)?)( |$)',s):seen.append(int(re.search(r'RssAnon:\s+(\d+)',(d/'status').read_text())[1]))
  print('MEM',tag,seen);assert len(seen)==1, list(procs())
 else:
  for phase,file in [('all',None),('test','test/t3.test.mjs'),('shared','src/shared0.mjs')]:
   before=sql('select coalesce(sum(json_array_length(test_files)),0) from runs');t=cpu();wall=time.monotonic()
   if file:
    with open(w/file,'a') as f:f.write(f'// edit {r}\n')
    msg=cmd(*sq,'status','--wait','120000',file,ok=False)
   else:msg=cmd(*sq,'run','--all','--wait','360000',ok=False)
   calm();elapsed=cpu()-t;after=sql('select coalesce(sum(json_array_length(test_files)),0) from runs');print('PHASE',tag,phase,round(elapsed,3),after-before,round(time.monotonic()-wall,2),msg[-220:].replace('\n',' '))
   if label!='stable':snapshot(T/f'{tag}-{phase}.db')
 print('STOP',tag,cmd(*sq,'stop',ok=False)[-120:]);time.sleep(.6)
 for i in range(100):
  if not list(procs()):break
  time.sleep(.2)
 assert not list(procs()), list(procs());db.rename(T/f'done-{tag}')

def rows(p):
 with contextlib.closing(sqlite3.connect(f'file:{p}?mode=ro',uri=True)) as c:
  return [c.execute(q).fetchall() for q in ['select * from coverage order by 1,2','select * from coverage_parts order by 1',"select * from meta where key like 'coverage:%' order by 1"]]

def compare(r,phase):
 data=[T/f'1000-{r}-{k}-{phase}.db' for k in ('base','head')];a,b=map(rows,data)
 print('LIVE',r,phase,'sizes',list(map(len,a)),list(map(len,b)),'whole rows', [x==y for x,y in zip(a,b)],'key+manifest', [x[:3] for x in a[0]]==[x[:3] for x in b[0]],'part hashes+bytes',sorted(x[1:3] for x in a[1])==sorted(x[1:3] for x in b[1]))
 actual=[]
 for j,p in enumerate(data):
  outs=[]
  for k in ('base','head'):
   d=T/f'replay-{r}-{phase}-{j}-{k}';(d/'src').mkdir(parents=True);sp.run([T/f'replay-{k}',p,d],check=True);outs.append(rows(d/'code.sqlite'))
   if k=='head':actual.append((d/'raw').read_bytes())
  equal=[x==y for x,y in zip(*outs)];print('BYTE',r,phase,j,list(map(len,outs[0])),equal,hashlib.sha256(repr(outs[0]).encode()).hexdigest());assert all(equal) and all(outs[0])
 print('ASSEMBLED',r,phase,actual[0]==actual[1],len(actual[0]),len(actual[1]))

make(500,1499)
for i in range(3):
 for k in (['base','head'] if i%2==0 else ['head','base']):run(500,i,k)
make(1000,4000)
for i in range(3):
 for k in (['base','head','stable'] if i%2==0 else ['stable','head','base']):run(1000,i,k)
for i in range(3):
 for phase in ('all','test','shared'):compare(i,phase)

import sys,os,sqlite3,tempfile,time,subprocess,random,json,concurrent.futures,traceback
from pathlib import Path
from contextlib import closing
T=Path(os.environ['TMPDIR']); B=T/'bin'; host=(Path.cwd()/'plugins/claude-code/dist/cli/squeal.mjs').resolve();beta=next((T/'old').rglob('bin/squeal'))
class Fixture:
 def __init__(self,path,side,n=3):
  self.unexpected=0;self.side=side;self.path=path;self.live=[];self.exe=None
  self.roots=[path/f'w{i}' for i in range(n)];self.root=self.roots[0];self.log=path/'executions';self.log.touch()
  self.db=self.root/'.git/squeal/store.sqlite'
  self.env={'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1','GIT_CONFIG_NOSYSTEM':'1'}
  for i,key in enumerate(['HOME','TMPDIR','XDG_RUNTIME_DIR','XDG_STATE_HOME','XDG_CACHE_HOME']):
   d=path/str(i);d.mkdir(mode=0o700);self.env[key]=str(d)
  self.root.mkdir();self.git(0,'init','-q','-b','primary')
 def cmd(self,i,*args):
  out=subprocess.run(args,cwd=self.roots[i],env=self.env,text=True,capture_output=True,timeout=60)
  if out.returncode:raise ValueError((self.side,i,args[1:],out.returncode,out.stdout[-650:],out.stderr[-650:]))
  return out.stdout.strip()
 def git(self,i,*args):return self.cmd(i,'git','-c','user.name=probe','-c','user.email=probe@example.invalid',*args)
 def commit(self,i):self.git(i,'add','-A');self.git(i,'commit','-qm','state');return self.git(i,'rev-parse','HEAD')
 def project(self,memory=False):
  (self.root/'package.json').write_text('{"name":"probe","private":true,"type":"module"}')
  (self.root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-only' if memory else 'lookup-then-run-missing'},'coverage':{'enabled':False}}))
  (self.root/'.gitignore').write_text('node_modules/\n')
 def test(self,i,name,dep):
  (self.roots[i]/f'{name}.test.mjs').write_text(f'''import test from 'node:test';
import {{appendFileSync}} from 'node:fs';
import value from './{dep}.mjs';
test('observed {name}',()=>{{appendFileSync({json.dumps(str(self.log))},process.cwd()+' {name} '+value+'\\n'); if(value<0) throw new Error('red control');}});
''')
 def query(self,q,*args):
  if not self.db.exists():return []
  with closing(sqlite3.connect(f'file:{self.db}?mode=ro',uri=True,timeout=3)) as c:return c.execute(q,args).fetchall()
 def until(self,fn,what,timeout=40,delay=.04):
  deadline=time.monotonic()+timeout
  while time.monotonic()<deadline:
   v=fn()
   if v:return v
   time.sleep(delay)
  raise TimeoutError((self.side,what,self.log.read_text()[-430:],self.query('select path,substr(key,1,6),pending from test_file_keys limit 8'),self.query('select kind,validity,outcome from known_states join checks on check_id=checks.id limit 10')))
 def pid(self):
  for proc in Path('/proc').iterdir():
   if proc.name.isdecimal():
    try:args=(proc/'cmdline').read_bytes().split(b'\x00')
    except OSError:continue
    if b'--serve-live-inherited' in args and bytes(self.root/'.git') in args:return proc
 def start(self,old=False):
  self.exe=beta if old else B/self.side
  if old:self.env.pop('SQUEAL_RUNNER_HOST',None)
  else:self.env['SQUEAL_RUNNER_HOST']=str(host)
  for i in range(len(self.roots)):
   self.live.append(i);self.cmd(i,self.exe,'start')
  p=self.until(self.pid,'process');assert (p/'exe').resolve()==self.exe,(p,self.exe,(p/'exe').resolve())
 def stop(self):
  while self.live:self.cmd(self.live.pop(),self.exe,'stop')
  self.until(lambda:not self.pid(),'stop',16)
 def links(self,refs):
  for i,h in enumerate(refs[1:],1):self.git(0,'worktree','add','--detach','-q',self.roots[i],h)
  self.git(0,'switch','--detach','-q',refs[0]);
  for r in self.roots:(r/'node_modules').mkdir(exist_ok=True)
 def key(self,i,name):
  return self.query('SELECT k.key FROM test_file_keys k JOIN worktrees w ON k.worktree_id=w.id WHERE w.root=? AND k.path=? AND k.pending IS NULL AND k.key IS NOT NULL',str(self.roots[i]),f'{name}.test.mjs')
 def states(self):
  return [(Path(w).name,p,o) for w,p,o in self.query("SELECT w.root,c.test_path,s.outcome FROM known_states s JOIN worktrees w ON s.worktree_id=w.id JOIN checks c ON s.check_id=c.id JOIN test_file_keys k ON k.path=c.test_path AND k.project=c.project AND k.worktree_id=w.id JOIN results r ON r.key=k.key AND r.check_id=c.id AND r.outcome=s.outcome WHERE c.kind='test' AND s.validity='current' AND k.pending IS NULL ORDER BY w.root,c.test_path")]
 def ready(self,n=3):
  def settled():
   s=self.states();return s if len(s)==n*len(self.roots) else None
  return self.until(settled,'current states')
 def branch(self,i,ref):
  self.git(i,'switch','-q','-c','case-'+ref,ref);self.at_head(i,ref);self.ready()
 def at_head(self,i,ref):
  self.until(lambda:self.query("SELECT CASE WHEN json_extract(m.value,'$.revision')>=r.number THEN json_extract(m.value,'$.head') ELSE r.head END FROM revisions r JOIN worktrees w ON w.id=r.worktree_id LEFT JOIN meta m ON m.key='head-move.'||w.id WHERE w.root=? ORDER BY r.number DESC LIMIT 1",str(self.roots[i]))==[(ref,)],('head',i,ref))
 def edit(self,i,dep,num):
  self.ready();time.sleep(.12);previous=self.log.read_text().splitlines();root=self.roots[i]
  tests=sorted(p.name.split('.')[0] for p in root.glob('*.test.mjs') if f"from './{dep}.mjs'" in p.read_text());assert 0<len(tests)<3
  old=[self.key(i,x) for x in tests];assert all(old)
  (root/f'{dep}.mjs').write_text(f'export default {num};\n')
  def done():
   keys=[self.key(i,x) for x in tests];return all(keys) and all(a!=b for a,b in zip(keys,old))
  self.until(done,('edit',i,dep,num));self.ready();time.sleep(.1)
  expected=sorted(f'{root} {x} {num}' for x in tests);seen=sorted(self.log.read_text().splitlines()[len(previous):]);
  if num<0:
   # A newly failing test is re-run once by the product. Require the exact second execution and its settled marker.
   def second():
    return self.query("SELECT count(*) FROM meta m JOIN worktrees w ON m.key='reruns:'||w.id JOIN json_each(m.value) j JOIN test_file_keys k ON k.path=json_extract(j.value,'$.testFile.path') AND k.worktree_id=w.id AND k.key=json_extract(j.value,'$.key') WHERE w.root=? AND json_extract(j.value,'$.pending')=0",str(root))==[(len(tests),)]
   self.until(second,'second look');expected=sorted(expected*2);seen=sorted(self.log.read_text().splitlines()[len(previous):])
  if expected!=seen:
   print('UNEXPECTED',self.side,num,expected,seen,self.query('SELECT path,closure_paths FROM test_files'),flush=True);self.unexpected+=1
   assert all(x in seen for x in expected),(expected,seen)
  states=self.ready();assert all((root.name,f'{x}.test.mjs','fail' if num<0 else 'pass') in states for x in tests),states
  return len(tests)
def seed(side,s):
 with tempfile.TemporaryDirectory(dir=T) as td:
  path=Path(td);f=Fixture(path,side);rng=random.Random(s);steps=[];checks=[]
  try:
   f.project();refs=[];a=list('abc');rng.shuffle(a)
   for j in range(3):
    for dep in ['p','q']:(f.root/f'{dep}.mjs').write_text(f'export default {100*j+1};\n')
    for k,name in enumerate(a):f.test(0,name,'q' if k==0 else 'p')
    refs.append(f.commit(0))
   f.links(refs);f.start()
   # Unreferenced text: the ageing rule deletes it on its first pass, after one minute.
   with closing(sqlite3.connect(f.db)) as c:c.execute("INSERT INTO failure_texts VALUES ('unused-probe','unused','[]')");c.commit()
   f.ready();time.sleep(.4);who=rng.randrange(3);other=(who+1)%3;third=(who+2)%3
   def edit(label,i,dep,red=False):
    num=(10000+100*s+len(steps))*(-1 if red else 1);checks.append(f.edit(i,dep,num));steps.append(label)
   edit('initial',who,'p');h=f.commit(who);f.at_head(who,h);edit('commit',other,'q');h2=f.commit(other);f.at_head(other,h2)
   f.branch(who,refs[third]);edit('switch',who,'p');hh=f.commit(who);f.at_head(who,hh);f.branch(who,h);edit('back',who,'q',True);edit('recover',who,'q')
   try:f.until(lambda:not f.query("SELECT 1 FROM failure_texts WHERE id='unused-probe'"),'ageing',85,.25)
   except TimeoutError:
    print('NO-AGEING',side,s,f.query("SELECT value FROM meta WHERE key='prune:last-at'"),flush=True);f.unexpected+=1
   edit('clean',other,'p')
   f.stop();f.start();edit('restart',third,'q');f.stop();f.start(True);edit('beta265',who,'p');f.stop();f.start();edit('return',other,'q',True)
   final=f.ready();f.stop()
   # Independent clone of each final set of inputs. No reused results or old process.
   fresh=[]
   for j,r in enumerate(f.roots):
    d=path/f'fresh{j}';d.mkdir(mode=0o700);g=Fixture(d,side,1)
    for p in r.iterdir():
     if p.name!='.git' and p.is_file(): (g.root/p.name).write_bytes(p.read_bytes())
    g.commit(0);g.links([g.git(0,'rev-parse','HEAD')]);
    try:g.start();fresh.extend((r.name,k,v) for _,k,v in g.ready())
    finally:g.stop()
   assert final==fresh,(final,fresh)
   print('SEED',side,s,len(steps),sum(checks),'extra',f.unexpected,'fresh',len(fresh),'failures',sum(o=='fail' for _,_,o in final),flush=True);return f.unexpected==0
  except Exception as e:
   print('SEED-ERROR',side,s,steps,repr(e),flush=True);traceback.print_exc();return False
  finally:
   if f.live:f.stop()
def mem(side,n):
 with tempfile.TemporaryDirectory(dir=T) as td:
  f=Fixture(Path(td),side,n);f.project(True);refs=[]
  for x in range(2100):
   if x==0:f.test(0,'t0','single')
   else:(f.root/f't{x}.test.mjs').write_text("import test from 'node:test';import value from './many.mjs';test('works',()=>{if(!value)throw Error()});\n")
  for i in range(n):
   for name in ['single','many']:(f.root/f'{name}.mjs').write_text(f'export default {1+i};\n')
   refs.append(f.commit(0))
  f.links(refs)
  try:
   f.start();pid=f.pid();f.until(lambda:f.query('SELECT count(*) FROM test_file_keys WHERE key IS NOT NULL')==[(2100*n,)],'listing',100)
   def rss():
    time.sleep(2);assert pid==f.pid();return int(next(line.split()[1] for line in (pid/'status').read_text().splitlines() if line.startswith('RssAnon:')))
   points=[rss()];keys=set();started=time.monotonic()
   for k in range(200):
    i=k%n;old=f.until(lambda:f.key(i,'t0'),('settling',k))
    (f.roots[i]/'single.mjs').write_text(f'export default {100000+k};\n')
    def done():
     key=f.key(i,'t0');return key[0][0] if key and key!=old else None
    keys.add(f.until(done,('key',k),30,.025));
    if k in [49,99,149,199]:points.append(rss());print('MEM',side,n,k+1,points,flush=True)
   assert len(keys)==200
   print('MEM-DONE',side,n,len(keys),points,'executions',len(f.log.read_text().splitlines()),'seconds',round(time.monotonic()-started,1),'walk rows',f.query('SELECT count(*) FROM test_file_imports'),flush=True)
  finally:f.stop()
if sys.argv[1]=='seeds':
 with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
  tasks=[pool.submit(seed,side,s) for s in range(11,21) for side in ['base','head']]; results=[t.result() for t in tasks]
  print('PASSED',sum(results),'of',len(results));assert all(results)
else:
 for n in [1,5]:
  for side in ['base','head']:mem(side,n)

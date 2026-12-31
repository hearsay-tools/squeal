import os,sys,subprocess as sp,time,json,gzip,traceback,sqlite3,signal,shutil,hashlib,contextlib
from pathlib import Path as P
from concurrent.futures import ThreadPoolExecutor
T=P(os.environ['TMPDIR']); W=P.cwd(); E=T/'evidence'; first=os.environ['PART']=='first'
cli={'c':[W/'rust/target/debug/squeal'],'base':[T/'base/bin/squeal'],'beta':[T/'beta/bin/squeal'],'stable':['node','--disable-warning=ExperimentalWarning',T/'stable/plugins/claude-code/dist/cli/squeal.mjs']}
actual=W/'plugins/claude-code/dist/cli/squeal.mjs'
class Case:
 def __init__(self,name,delmode=False,donor=False,fail=False):
  self.n=name; self.d=T/name; self.a=self.d/'a'; self.p=self.d/'b'; self.a.mkdir(parents=True); self.d.chmod(0o700); self.db=self.a/'.git/squeal/store.sqlite'; self.delete=delmode; self.ver='c'; self.proc=None
  self.env=dict(HOME=str(self.d),TMPDIR=str(self.d),XDG_RUNTIME_DIR=str(self.d),LANG='C.UTF-8',PATH=os.path.dirname(shutil.which('node'))+':/usr/bin:/bin',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',GIT_AUTHOR_NAME='test',GIT_COMMITTER_NAME='test',GIT_AUTHOR_EMAIL='t@example.com',GIT_COMMITTER_EMAIL='t@example.com')
  put=lambda f,s:(self.a/f).write_text(s)
  put('package.json','{"private":true,"type":"module"}'); put('package-lock.json','{"lockfileVersion":3}'); put('.gitignore','node_modules/\n'); self.modules(self.a)
  put('squeal.config.json','{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"lint":{"enabled":false}}'); put('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],cache:false,maxWorkers:2}};")
  (self.a/'src').mkdir(); put('src/datum.js','export default '+('0' if delmode else '1')+';'); put('src/x.txt','xx'); put('src/common.mjs','export default 1;')
  if delmode: put('src/datum.mjs','export default 1;')
  pre="import {it,expect} from 'vitest';import fs from 'node:fs';import ok from './src/common.mjs';\n"
  extra="fs.readFileSync('src/x.txt');" if donor else ''
  put('value.test.mjs',pre+"import val from './src/datum';it('choice',()=>{"+extra+"expect(val).toBe(ok)});")
  put('dir.test.mjs',pre+"it('listed',()=>{"+extra+"expect(fs.readdirSync('src').includes('datum.mjs')).toBe("+str(delmode).lower()+")});")
  put('guard.test.mjs',pre+"it('guarded',()=>{"+extra+"expect(ok).toBe("+str(0 if fail else 1)+")});")
  self.git('init','-q','-b','main');self.git('add','.');self.git('commit','-qm','initial')
  self.log=E/(name+'.txt'); self.log.write_text(''); self.gate=self.d/'hold'; self.hit=self.d/'hit'; self.host=self.d/'host.mjs'
  self.host.write_text('''import fs from 'node:fs';const push=process.stdin.push;
process.stdin.push=function(c,...args){if(c && fs.existsSync('%s')){fs.appendFileSync('%s',process.pid+' '+c.toString().slice(0,55).replaceAll('\\n',' ')+'\\n');process.kill(process.pid,'SIGSTOP');}return push.call(this,c,...args)};
process.argv[1]='%s';await import(process.argv[1]);'''%(self.gate,self.hit,actual))
 def modules(self,root):
  (root/'node_modules').mkdir();(root/'node_modules/vitest').symlink_to((W/'node_modules/vitest').resolve())
 def git(self,*a):sp.run(['git',*a],cwd=self.a,env=self.env,check=True)
 def sql(self,s):
  with contextlib.closing(sqlite3.connect(f'file:{self.db}?mode=ro',uri=True)) as db:return db.execute(s).fetchall()
 def rows(self,root=None):
  wt=hashlib.sha256(str(root or self.a).encode()).hexdigest()[:16]
  return self.sql(f"select k.path,k.key,k.pending,c.kind,c.full_name,s.outcome,s.validity,s.pending_phase from test_file_keys k left join checks c on c.project=k.project and c.test_path=k.path left join known_states s on s.check_id=c.id and k.worktree_id=s.worktree_id where k.worktree_id='{wt}' order by 1,4,5")
 def snap(self,n,root=None):
  rows=self.rows(root); print(self.n,n,'marks',self.sql("select key from meta where key glob 'dev.withdrawn.*'"),'physical',[(r[0],(r[1] or '')[:7],r[2],*r[5:]) for r in rows]);return rows
 def envfor(self,v,root):
  e=self.env.copy()
  if v in ('c','base') and root==self.a:e['SQUEAL_RUNNER_HOST']=str(self.host if v=='c' else self.d/'basehost.mjs')
  return e
 def cmd(self,*args,root=None,v=None,inp='',timeout=26):
  v=v or self.ver; root=root or self.a; opts=dict(cwd=root,env=self.envfor(v,root)); gist=' '.join(map(str,args)); label=f'{self.n} {root.name} {v} {gist}'
  try:
   p=sp.run([*cli[v],*args],**opts,capture_output=True,text=True,input=inp,timeout=timeout); out=p.stdout+p.stderr; rc=p.returncode
  except sp.TimeoutExpired:out='timeout';rc=-1
  with self.log.open('a') as f:f.write(f'\n{label} => {rc}\n{out}\n')
  print(label,rc,out[:320].strip().replace('\n',' | '));return rc,out
 def hook(self,h='claude-code',event='session-start'):
  obj=dict(cwd=str(self.a),session_id='33333333-3333-4333-8333-333333333333',hook_event_name=''.join(x.title() for x in event.split('-')),permission_mode='default',source='startup',transcript_path=str(self.d/'t.jsonl'),tool_name='Read',tool_input={'file_path':str(self.a/'src/common.mjs')},tool_calls=[dict(tool_name='Read',tool_input={},tool_use_id='read')]);self.cmd('hook',h,event,inp=json.dumps(obj))
 def start(self,gdb=False):
  if self.ver=='base':(self.d/'basehost.mjs').write_text(self.host.read_text().replace(str(actual),str(T/'base/dist/cli/runner-host.mjs')))
  cmd=[*cli[self.ver],'daemon','.']
  if gdb:
   script=self.d/'gdb';script.write_text('''set pagination off
set confirm off
set print thread-events off
break inventory/mod.rs:95
commands
silent
python
import os,gdb,signal
if os.path.exists(os.path.join(os.environ['HOME'],'armed')):
 print('KILL write inside transaction',flush=True)
 os.kill(gdb.selected_inferior().pid,signal.SIGKILL)
end
continue
end
run
''');cmd=['gdb','--batch','-x',script,'--args',*cmd]
  self.proc=sp.Popen(cmd,cwd=self.a,env=self.envfor(self.ver,self.a),stdout=(E/(self.n+'.daemon')).open('a'),stderr=sp.STDOUT);time.sleep(13 if gdb else (3 if self.ver=='stable' else 1.8));self.settle();assert self.snap('initial'),(E/(self.n+'.daemon')).read_text()[-600:]
 def settle(self,root=None):
  self.cmd('status','--wait','6500','value.test.mjs','dir.test.mjs','guard.test.mjs',root=root);time.sleep(.45)
 def hold(self):
  self.gate.touch(); f=self.a/'src/datum.mjs'
  if self.delete:f.unlink()
  else:f.write_text('export default 0;')
  time.sleep(1.3); print(self.n,'held',self.hit.read_text() if self.hit.exists() else 'NO');self.snap('before')
 def free(self):
  self.gate.unlink(missing_ok=True)
  if self.hit.exists():
   for line in self.hit.read_text().splitlines():
    with contextlib.suppress(ProcessLookupError):os.kill(int(line.split()[0]),signal.SIGCONT)
 def kill(self):
  self.proc.kill();self.proc.wait(timeout=4);self.free();time.sleep(.3);self.snap('kill')
 def stop(self):
  self.free(); self.cmd('stop');time.sleep(.2)
 def export(self,v='c'):
  path=self.d/(v+'.gz'); rc,out=self.cmd('export','--out',path,v=v if v!='c' else self.ver)
  if not rc:
   b=json.load(gzip.open(path));print('exported',self.n,v,[(x['path'],x.get('observed'),x.get('key')) for x in b['testFiles']]);return path
 def readers(self,offline=False):
  args=[('status','--full'),('status','value.test.mjs'),('status','--json','value.test.mjs'),('status','src/common.mjs'),('status','--json','src/common.mjs'),('why','choice'),('why','--json','choice'),('status','dir.test.mjs'),('status','--wait','350','value.test.mjs'),('status','--wait','350')]
  with ThreadPoolExecutor(5) as pool:list(pool.map(lambda a:self.cmd(*a),args))
  self.export()
  if not offline and (self.d/'parts').exists():self.cmd('ci','export','--parts',self.d/'parts','--out',self.d/'gap.gz')
  if not offline:
   self.hook();self.hook(event='post-tool-batch');self.hook(event='pre-tool-use')
  self.snap('after reads')
 def old(self):
  for v in ['beta','stable']:
   for a in [('status','--full'),('status','--json','value.test.mjs'),('status','value.test.mjs'),('why','choice'),('why','--json','choice')]:self.cmd(*a,v=v)
   self.export(v)
 def peer(self):
  self.git('worktree','add','-q','--detach',self.p);self.modules(self.p);self.cmd('start',root=self.p);self.settle(self.p);return self.snap('peer',self.p)
 def revive(self):
  self.cmd('start');time.sleep(1.5);self.settle();self.snap('revived');self.cmd('why','choice')
 def cold(self):
  self.stop();old=self.rows(); (self.a/'.git/squeal').rename(self.d/'saved');self.revive();new=self.rows(); print(self.n,'all verdicts/keys cold equal',old==new,'differ',set(old)^set(new));self.stop()

def gap(name,delete=False,base=False,peer=False):
 r=Case(name,delete);ci(r);r.ver='base' if base else 'c';r.start();r.hook();r.hold();r.readers()
 if peer:
  prev=r.peer();(r.p/'other.txt').write_text('peer');time.sleep(1);r.settle(r.p);print('peer unchanged',prev==r.snap('peer finishes first',r.p));r.snap('A held');r.cmd('status','src/common.mjs');r.cmd('status','value.test.mjs',root=r.p);(r.p/'src/datum.mjs').write_text('export default 0;');time.sleep(1.1);r.settle(r.p);r.snap('matching peer',r.p);r.snap('A still held')
 r.kill();r.readers(True)
 if first:r.old()
 r.revive();r.cold()
def stop():
 r=Case('cleanstop');r.start();r.hold();r.cmd('stop',timeout=15);r.snap('stop');r.free();r.old();r.revive();r.stop()
def cut():
 r=Case('midwrite');r.start(True);r.hold();(r.d/'armed').touch();r.free();time.sleep(4);print('gdb',r.proc.poll(),(E/'midwrite.daemon').read_text()[-800:]);r.snap('crash');
 if r.proc.poll()!=None:r.revive();r.cold()
 else:r.stop()
def versions():
 r=Case('betawrites');r.cmd('start',v='beta');time.sleep(2);r.cmd('status','--wait','7500','value.test.mjs',v='beta');r.cmd('stop',v='beta');r.snap('beta');r.cmd('status','value.test.mjs');r.start();r.old();r.hold();r.kill();r.cmd('start',v='beta');time.sleep(2);r.cmd('status','--wait','7500','value.test.mjs',v='beta');r.snap('beta wrote over mark');r.cmd('status','value.test.mjs');r.cmd('stop',v='beta');r.revive();r.stop()
def late():
 import select
 r=Case('late');r.start();mark=r.d/'started';os.mkfifo(mark);fd=os.open(mark,os.O_NONBLOCK|os.O_RDONLY)
 (r.a/'guard.test.mjs').write_text("import {it} from 'vitest';import fs from 'node:fs';it('late',async()=>{fs.writeFileSync('"+str(mark)+"','began'); await new Promise(f=>setTimeout(f,2400));});")
 if not select.select([fd],[],[],9)[0]:print('missed late run');r.stop();return
 os.read(fd,5);r.hold();time.sleep(2);r.snap('late result');r.cmd('status','guard.test.mjs');r.cmd('why','late');r.free();time.sleep(2);r.settle();r.snap('ended');r.stop()
def remove():
 r=Case('removed');main=r.a;r.git('worktree','add','-q','--detach',r.p);r.modules(r.p);r.a=r.p;r.p=main;r.start();r.cmd('start',root=main);r.settle(main);prev=r.snap('peer',main);r.hold();r.kill();sp.run(['git','worktree','remove','--force',r.a],cwd=main,env=r.env,check=True);r.cmd('start',root=main);r.settle(main);print('after removal',prev==r.snap('peer after',main));r.cmd('status','value.test.mjs',root=main);r.cmd('stop',root=main)
def ci(r):
 time.sleep(2.4);parts=r.d/'parts';out=r.d/'part.gz';r.env['CI']='1';r.env['GITHUB_RUN_ID']=os.environ['GITHUB_RUN_ID'];r.env['GITHUB_REPOSITORY']=os.environ['GITHUB_REPOSITORY'];r.cmd('ci','record','--out',parts,'--','node','node_modules/vitest/vitest.mjs','run');r.cmd('ci','export','--parts',parts,'--out',out)
 r.env.pop('CI',None)
 if out.exists():
  print('CI parts',r.n,[(x['path'],x.get('observed'),x.get('key')) for x in json.load(gzip.open(out))['testFiles']]);return out

def imports():
 d=Case('donor',donor=True);part=ci(d);d.start();bundle=d.export();d.stop();bundle=part or bundle;assert bundle
 rows=[]
 for name in ['during','later']:
  r=Case(name,fail=True);cfg=r.a/'squeal.config.json';cfg.write_text(json.dumps({**json.loads(cfg.read_text()),'observe':{'runtimeInputs':False}}));r.git('add','squeal.config.json');r.git('commit','-qm','observer disabled');r.git('fetch','-q',d.a,'HEAD');r.start();r.hold()
  if name=='later':r.free();time.sleep(1.5);r.settle()
  r.snap('pre-import');print('MAP PRIOR',name,r.sql("select key,value from meta where key like 'observed%'"));r.cmd('import',bundle);r.snap('post-import');print('MAP AFTER',name,r.sql("select key,value from meta where key like 'observed%'"));r.cmd('status','value.test.mjs');r.cmd('why','guarded');r.free();time.sleep(2);r.settle();r.cmd('status','--full');r.cmd('why','guarded');rows.append(r.snap('after listing'));print(name,r.sql("select key,value from meta where key like 'observed.%'"));r.stop()
 print('imports same?',rows[0]==rows[1],set(rows[0])^set(rows[1]))
def go(fn,*args):
 try:fn(*args)
 except Exception:traceback.print_exc()
import ctypes,select,re

def four(r,stage):
 print('FOUR',r.n,r.ver,stage)
 r.cmd('why','choice');r.cmd('status','--full');r.cmd('status','value.test.mjs');r.cmd('export','--out',r.d/(stage+'.gz'))

def revive_time(r):
 lib=ctypes.CDLL(None,use_errno=True);fd=lib.inotify_init1(os.O_CLOEXEC|os.O_NONBLOCK);assert lib.inotify_add_watch(fd,str(r.db.parent).encode(),2|8|256)>=0
 def state():
  return r.sql("select s.validity,s.outcome,(select count(*) from meta where key like '%unlooked%') from known_states s join checks c on s.check_id=c.id where c.full_name='choice'")
 def since():return round(1000*(time.monotonic()-start))
 def wrap(a):
  a0=since();code,text=r.cmd(*a);print('TIMED',r.n,a,a0,since(),code,next((x for x in text.splitlines() if 'Known state:' in x or 'Known failures:' in x),'?'))
 def wal():
  last=state();print('WAL',r.n,since(),last)
  for ev in range(500):
   if since()>6000 or not select.select([fd],[],[],3)[0]:break
   names=os.read(fd,65536)
   if b'store.sqlite' not in names:continue
   current=state()
   if current!=last:print('WAL',r.n,since(),current);last=current
   if last and last[0][0:2]==('current','fail'):break
  os.close(fd)
 start=time.monotonic()
 with ThreadPoolExecutor(2) as pool:
  track=pool.submit(wal);wrap(('start',));wrap(('why','choice'));wrap(('status','--wait','12000','value.test.mjs'));track.result()
 four(r,'listed');r.snap('listed');r.stop()

def control(v,mode):
 r=Case(v+mode);r.ver='c' if mode=='marked' else v;r.cmd('--version');r.start();r.cmd('why','choice')
 if mode=='marked':r.hold();r.kill()
 else:
  if mode=='clean':r.stop();r.proc.wait(timeout=8)
  else:r.kill()
  print('DAEMON ENDED BEFORE EDIT',r.n,r.proc.returncode);assert r.proc.returncode!=None
  (r.a/'src/datum.mjs').write_text('export default 0;')
 r.snap('offline');r.ver=v;four(r,'offline');revive_time(r)

for v in ['beta','stable']:
 for mode in ['clean','killed','marked']:go(control,v,mode)
go(imports);go(cut)

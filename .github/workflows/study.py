import os,sys,subprocess as sp,sqlite3,json,shutil,re,tempfile,time,signal,statistics,traceback,collections,concurrent.futures as cf
from pathlib import Path
T=Path(os.environ['TMPDIR']).resolve(); src=Path.cwd(); node=Path(shutil.which('node')).parent
now=time.monotonic
N='a.test.mjs'
def write(p,s):p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
def read(p):return p.read_text(errors='replace') if p.exists() else ''
def until(fn,wait=10):
 end=now()+wait
 while not (v:=fn()):
  if now()>end:raise TimeoutError(str(fn))
  time.sleep(.007)
 return v
def marks(bin):
 words={'WorktreeEngine':['foresee','loss','full_pass','regrow','grow_files','complete','key','publish'],'Listing':['known','membership'],'Watch':['attach'],'Tree':['raw_status']}
 lines=[]
 for l in sp.check_output(['nm',bin],text=True).splitlines():
  if 'squeal' not in l or 'closure' in l or 'NC' in l:continue
  for owner,names in words.items():
   if owner in l:
    for name in names:
     if re.search(r'\d'+name+r'(?:E|17h|$|B)',l):lines.append(l.split()[0]+' '+name)
 print('MARKS',bin.parent.name,lines);return '\n'.join(lines)
class Trial:
 def __init__(self,home,side):
  self.h=home;self.b=T/side/'squeal';self.r=home/'r';self.r.mkdir();self.peer=home/'p';self.db=self.r/'.git/squeal/store.sqlite'
  self.env=dict(HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),PATH=f'{home}:{node}:/usr/bin:/bin',GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(src/'plugins/claude-code/dist/cli/squeal.mjs'),LANG='C.UTF-8',GIT_AUTHOR_NAME='P',GIT_COMMITTER_NAME='P',GIT_AUTHOR_EMAIL='t@example.org',GIT_COMMITTER_EMAIL='t@example.org',GIT_AUTHOR_DATE='2026-01-02T00:00:00Z',GIT_COMMITTER_DATE='2026-01-02T00:00:00Z')
  self.git('init','-q','-b','main');self.modules(self.r)
  self.put('package.json','{"type":"module","private":true}')
  self.put('vitest.config.mjs',"export default {test:{cache:false,include:['*.test.mjs'],testTimeout:25000}};")
  self.put('squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'observe':{'runtimeInputs':True}}))
  self.put('.gitignore','node_modules/\n*.tmp\n')
 def modules(self,r):
  (r/'node_modules').mkdir(exist_ok=True);(r/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve())
 def put(self,n,s):write(self.r/n,s)
 def git(self,*a):return sp.check_output(['/usr/bin/git',*a],cwd=self.r,env=self.env,text=True)
 def commit(self):self.git('add','-A');self.git('commit','-qm','setup')
 def cmd(self,*args,root=None,timeout=30):return sp.run([self.b,*args],cwd=root or self.r,env=self.env,capture_output=True,text=True,timeout=timeout)
 def start(self,debug=False):
  cmd=[self.b,'daemon','.']
  if getattr(self,'partial',False):
   self.partial=False;cmd=['strace','-f','--seccomp-bpf','-o',str(self.h/'refused'),'-e','trace=inotify_add_watch','-e','inject=inotify_add_watch:error=ENOSPC:when=2+']+cmd
  if debug:
   write(self.h/'marks',symbols[self.b.parent.name]);cmd=['gdb','-nx','-q','--batch','-ex','set pagination off','-ex','set debuginfod enabled off','-ex','set print thread-events off','-ex','set follow-fork-mode parent','-ex','handle SIGPIPE nostop noprint pass','-ex','starti','-ex','source '+str(T/'gate.py'),'-ex','continue','--args']+cmd
  with open(self.h/'log','a') as log:self.proc=sp.Popen(cmd,cwd=self.r,env=self.env,stdout=log,stderr=sp.STDOUT,start_new_session=True)
 def stop(self):
  for r in [self.peer,self.r]:
   if r.exists() and self.proc.poll() is None:self.cmd('stop',root=r,timeout=12)
  try:self.proc.wait(1.5)
  except sp.TimeoutExpired:
   os.killpg(self.proc.pid,signal.SIGTERM);self.proc.wait(4)
 def rows(self,root=None):
  if not self.db.exists():return None
  try:
   db=sqlite3.connect('file:'+str(self.db)+'?mode=ro',uri=True,timeout=.2)
   try:
    db.execute('begin');wid=db.execute('select id from worktrees where root=?',(str(root or self.r),)).fetchone()
    if not wid:return None
    keys=db.execute('select key,pending from test_file_keys where worktree_id=? and path="a.test.mjs"',wid).fetchall()
    states=db.execute('select s.outcome,s.validity,s.pending_phase from known_states s join checks c on s.check_id=c.id where s.worktree_id=? and c.full_name like "%sample%"',wid).fetchall()
    results=db.execute('select r.key,r.outcome from results r join checks c on r.check_id=c.id where c.full_name like "%sample%" order by r.recorded_at').fetchall()
    extra=db.execute('select path from file_hashes where worktree_id=? and path like "aux/%" order by path',wid).fetchall()
    return [keys,states,results,extra]
   finally:db.close()
  except sqlite3.Error:return None
 def current(self,r=None):
  s=self.rows(r);return s if s and s[0] and s[0][0][0] and not s[0][0][1] and s[1] and s[1][0][1:] == ('current',None) else None
 def status(self,wait=False,root=None,ms=10000):
  args=['status','--json'];args+=['--wait='+str(ms),N] if wait else []
  p=self.cmd(*args,root=root,timeout=ms/1000+12);v=json.loads(p.stdout)
  return [p.returncode,v.get('selection',{}).get('result'),v.get('testFileCounts',{}).get('current'),v.get('knownFailureCounts',{}).get('current'),v.get('selection',{}).get('reason')]
 def check(self):
  p=self.status();w=self.status(True);a=self.status();s=self.rows()
  return [p,w,a,s]
body='''import fs from 'node:fs'; import {test} from 'vitest';
const gate='../'+process.cwd().split('/').at(-1)+'-';
const pause=async name=>{fs.writeFileSync(gate+name,'');while(fs.existsSync(gate+name+'.wait'))await new Promise(r=>setTimeout(r,4))};
const text=name=>{try{return fs.readFileSync(name,'utf8')}catch{return '-'}};
const list=(path,recursive=false)=>{try{return fs.readdirSync(path,{recursive}).sort().join(',')}catch{return '-'}};
test('sample',async()=>{
 await pause('before');
 const value=text('pick'),s=[text('main'),value==='old'?'old':text('file'),value==='old'?'a':list('flat'),value==='old'?'sub,sub/a':list('deep',true)];
 const ok=s.join('|')==='old|old|a|sub,sub/a';fs.appendFileSync(gate+'samples',ok?'P':'F');
 await pause('after');if(!ok)throw Error('changed '+s.join('|'));
});'''
initial='root nested info outside default worktree intent index indexed unhide changed hide'.split()
def setup(t,case):
 h=t.h;r=t.r
 t.put(N,"import { execFileSync } from 'node:child_process';\n"+body.replace("const ok=", "const ok=!execFileSync('/usr/bin/git',['ls-files','--others','--exclude-standard']).toString().includes('aux/'+'visible') && "));t.put('main','old');t.put('file','old');t.put('flat/a','old');t.put('deep/sub/a','old');t.put('noise-a','');t.put('pick','old' if case.startswith('peer') else 'new');t.put('aux/anchor','old');t.put('src/v','old')
 if case in initial or case=='repo':
  cfg=json.loads(read(r/'squeal.config.json'));cfg['inputs']=['aux/**'];t.put('squeal.config.json',json.dumps(cfg))
 if case=='index':t.put('aux/visible','new');t.put('.gitignore','node_modules/\n*.tmp\nvisible\n')
 if case=='unhide':t.put('.gitignore','node_modules/\n*.tmp\nvisible\n')
 if case=='glob':t.put('glob/one.mjs','export default 1');t.put(N,"const g=import.meta.glob('./glob/**/*.mjs');\n"+body.replace('const ok=', 'const ok=Object.keys(g).length===1 && '))
 if case=='mount':t.put(N,body.replace("text('main')","text('src/v')"));write(h/'over/v','old')
 if case=='worktree':t.git('config','extensions.worktreeConfig','true')
 if case in ['worktree','outside','changed']:
  write(h/'external','visible\n');t.git('config','core.excludesFile',str(h/'external'))
 if case=='default':write(h/'.config/git/ignore','visible\n')
 if case=='info':t.put('.git/info/exclude','visible\n')
 if case=='indexed':t.put('.gitignore','node_modules/\n*.tmp\nvisible\n')
 if case=='index':t.git('add','-f','aux/visible')
 t.commit()
 if case in initial and case!='index':t.put('aux/visible','new')
 if case=='repo':t.put('aux/nest/a','new')
 if case=='branch':
  t.git('switch','-q','-c','other');t.put('file','new');t.commit();t.git('switch','-q','main')
 if case.startswith('peer'):
  t.git('worktree','add','-q','--detach',t.peer);t.modules(t.peer);write(t.peer/'pick','new')
 if case=='glob':(r/'glob/tree').mkdir()
 write(h/'git', '''#!/bin/bash
case " $* " in *' status '*) echo "$EPOCHREALTIME $PWD" >> "$HOME/asks";; esac
exec /usr/bin/git "$@"
''');(h/'git').chmod(0o755)
def mutate(t,c):
 r=t.r;h=t.h
 if c.startswith('peer'):
  t.put('pick','new');c=c[4:]
 if c=='file':t.put('file','new')
 elif c=='gone':(r/'file').unlink()
 elif c=='flat':t.put('flat/b','b')
 elif c=='sub':t.put('deep/sub/deeper/b','b')
 elif c=='delete':(r/'flat/a').unlink()
 elif c=='rename':(r/'flat').rename(r/'elsewhere')
 elif c=='swap':(r/'deep/sub').rename(r/'deep/sub2')
 elif c=='tmp':t.put('deep/sub/b.tmp','b')
 elif c=='glob':t.put('glob/tree/new.mjs','export default 2')
 elif c=='root':t.put('.gitignore','node_modules/\n*.tmp\nvisible\n')
 elif c=='nested':t.put('aux/.gitignore','visible\n')
 elif c=='unhide':t.put('.gitignore','node_modules/\n*.tmp\n')
 elif c=='info':t.put('.git/info/exclude','')
 elif c=='outside':write(h/'external','')
 elif c=='default':write(h/'.config/git/ignore','')
 elif c=='worktree':t.git('config','--worktree','core.excludesFile','/dev/null')
 elif c=='changed':t.git('config','core.excludesFile','/dev/null')
 elif c=='index':t.git('update-index','--force-remove','aux/visible')
 elif c=='indexed':t.git('add','-f','aux/visible')
 elif c=='intent':t.git('add','-N','aux/visible')
 elif c=='branch':t.git('switch','-q','other')
 elif c=='commit':t.git('commit','--allow-empty','-qm','next')
 elif c=='repo':t.git('init','-q','aux/nest')
 elif c=='mount':sp.run(['sudo','-n','mount','--bind',h/'over',r/'src'],check=True)
 else:assert c=='still',c

def project(side,phase,case):
 lab=side+':'+phase+':'+case
 with tempfile.TemporaryDirectory(dir=T,prefix='b') as tmp:
  h=Path(tmp);t=Trial(h,side);setup(t,case);peer=case.startswith('peer');debug=phase in ('foresee','full_pass','overflow','first','grow_files','key','warm') or peer
  gate='p-' if peer else 'r-';before=h/(gate+'before.wait');after=h/(gate+'after.wait');before.touch();after.touch()
  if phase=='first':(h/'arm-foresee').touch()
  try:
   t.partial=phase=='partial';t.start(debug)
   if phase=='warm':
    before.unlink();after.unlink();until(lambda:t.current(),16);time.sleep(.4)
    (h/'r-before').unlink();(h/'r-after').unlink();before.touch();after.touch();t.put('pick','new2')
   if peer:
    until(lambda:t.current(),16);p=t.cmd('start',root=t.peer);assert p.returncode==0,p.stderr
   if phase=='first':
    until(lambda:(h/'here').exists(),10);mutate(t,case);(h/'go').touch()
   until(lambda:(h/(gate+'before')).exists(),15)
   if phase=='before':mutate(t,case)
   before.unlink();until(lambda:(h/(gate+'after')).exists())
   if phase in ('after','peerafter','warm','partial'):mutate(t,case)
   if phase=='warm':t.put('pick','new3')
   if phase in ('foresee','full_pass','overflow','grow_files','key'):
    (h/('arm-'+('foresee' if phase=='overflow' else phase))).touch();after.unlink();until(lambda:(h/'here').exists(),7)
    if phase=='overflow':
     a=t.r/'noise-a';b=t.r/'noise-b'
     for _ in range(int(read(Path('/proc/sys/fs/inotify/max_queued_events')))//4+300):os.rename(a,b);os.rename(b,a)
    mutate(t,case)
   changed=now();calls=len(read(h/'asks').splitlines());(h/'go').touch();after.unlink(missing_ok=True)
   if case=='mount':
    until(lambda:t.current(),12);time.sleep(.35);t.put('src/v','new');changed=now()
   samples=[];hist=[];last=None;tm=changed;settled=None;member=None
   while now()<changed+8:
    state=t.rows();dt=round((now()-changed)*1000);samples=[read(h/'r-samples'),read(h/'p-samples')]
    if state and member==None and any(row[0]=='aux/visible' for row in state[-1]):member=dt
    if last!=(state,samples):
     hist.append([dt,state,samples]);last=(state,samples);tm=now()
    if t.current() and (not peer or t.current(t.peer)) and now()-tm>.45 and dt>500:
     settled=hist[-1][0];break
    time.sleep(.015)
   asks=len(read(h/'asks').splitlines())-calls
   warm=t.check();peerwarm=t.status(True,root=t.peer) if peer else None
   timed=[(round((float(s)-changed)*1000),k) for s,k in (l.split() for l in read(h/'trace').splitlines()) if float(s)>changed-.012];trace=[k for _,k in timed];t.stop()
   if phase in ('overflow','first','warm') or case in ('outside','worktree','default','mount','still'):print('TIMES',lab,' '.join(str(d)+':'+k for d,k in timed[:65]))
   if phase=='partial':print('REFUSED',lab,read(h/'refused').count('ENOSPC'),read(h/'refused')[:325])
   hot=read(h/'r-samples');ph=read(h/'p-samples');(t.r/'.git/squeal').rename(h/'old-store')
   # Independent direct run and fresh daemon on these very paths.
   plain=sp.run(['node',src/'node_modules/vitest/vitest.mjs','run',N],cwd=t.r,env=t.env,capture_output=True,text=True,timeout=20)
   truth=read(h/'r-samples')[len(hot):];assert truth in ['P','F'] and plain.returncode==int(truth=='F'),(truth,plain.stderr[-350:])
   t.start();cold=until(lambda:t.current(),14);fresh=t.check();t.stop()
   expected='pass' if truth=='P' else 'fail';errors=[];s=warm[-1];f=fresh[-1]
   if not settled and settled!=0:errors.append('unsettled')
   if not s or not s[1] or s[1][0]!=(expected,'current',None):errors.append('state')
   if s and s[0]!=f[0]:errors.append('key')
   if s and s[-1]!=f[-1]:errors.append('aux')
   if warm[:3]!=fresh[:3] or warm[1][1]!=expected or warm[1][0]!=int(truth=='F'):errors.append('cli')
   if peer and peerwarm[1]!='pass':errors.append('peer')
   if s and not all(row in s[2] for row in f[2]):errors.append('result')
   if any(row[0]==f[0][0][0] and row[1]!=expected for _,x,_ in hist+[[0,s,[]]] if x for row in x[2]):errors.append('wrong-key-result')
   if phase=='overflow' and ('loss' not in trace or 'attach' not in trace):errors.append('loss')
   if hist[-1][1]!=s:errors.append('query-moved')
   print('CASE',lab,hot,ph or '-',truth,settled,member,asks,','.join(trace[:32]),errors,flush=True)
   if errors or case in ('outside','worktree','default','mount','still','gone','peerdelete') or phase=='grow_files':print('DETAIL',lab,json.dumps([hist[-5:],warm,fresh,peerwarm]),flush=True)
   return errors
  except Exception:
   print('BROKEN',lab,read(h/'log')[-520:],read(h/'trace')[-380:],t.rows(),traceback.format_exc(),flush=True)
   raise
  finally:
   (h/'go').touch();before.unlink(missing_ok=True);after.unlink(missing_ok=True)
   if hasattr(t,'proc') and t.proc.poll() is None:t.stop()
   if (t.r/'src').is_mount() or os.path.ismount(t.r/'src') or case=='mount' and (h/'over').stat().st_ino==(t.r/'src').stat().st_ino:sp.run(['sudo','-n','umount',t.r/'src'],check=True)

cases={'before':'file flat sub delete gone swap','after':'file flat sub delete gone rename swap tmp glob mount still outside worktree','foresee':'file flat sub tmp glob root nested unhide outside default info worktree changed index indexed intent commit branch repo still','full_pass':'file flat sub outside worktree default nested commit','first':'flat sub outside','key':'file flat sub outside worktree','overflow':'nested commit sub root', 'warm':'mount mount mount','grow_files':'peerfile peerflat peersub','peerafter':'peerfile peerflat peersub'}
def runB():
 global symbols
 symbols={side:marks(T/side/'squeal') for side in ['base','head']}
 with cf.ThreadPoolExecutor(2) as pool:
  jobs=[]
  for phase,names in cases.items():
   for name in names.split():
    for side in ['base','head']:jobs.append(pool.submit(project,side,phase,name))
  print('B errors',collections.Counter(e for j in jobs if not j.exception() for e in j.result()),'broken',sum(j.exception()!=None for j in jobs))

def cpu(pid):
 stats={};kids=collections.defaultdict(list)
 for p in Path('/proc').iterdir():
  if p.name.isdigit():
   try:a=(p/'stat').read_text().rsplit(')',1)[1].split()
   except OSError:continue
   stats[int(p.name)]=sum(map(int,a[11:15]));kids[int(a[1])].append(int(p.name))
 def total(p):return stats[p]+sum(total(k) for k in kids[p])
 return total(pid)/os.sysconf('SC_CLK_TCK'),stats[pid]/os.sysconf('SC_CLK_TCK')
def steal():
 a=list(map(int,Path('/proc/stat').read_text().splitlines()[0].split()[1:9]));return a[7],sum(a)
def measure(side,i):
 n=204
 with tempfile.TemporaryDirectory(dir=T,prefix='m') as tmp:
  h=Path(tmp);t=Trial(h,side)
  for k in range(n):
   t.put(f'd/{k}/base','1');t.put(f'next/{k}/base','2')
   t.put(f'{k}.test.mjs',"import {test} from 'vitest';import fs from 'node:fs';test('sample',()=>{const p='d/"+str(k)+"';if(fs.readdirSync(p).length<1)throw Error('empty');fs.appendFileSync('../executed','x')});")
  t.commit();a=steal();st=now();t.start()
  def count():
   try:
    db=sqlite3.connect('file:'+str(t.db)+'?mode=ro',uri=True,timeout=.2)
    try:return db.execute("select count(*) from known_states where validity='current' and outcome='pass' and pending_phase is null and check_id in (select id from checks where full_name like '%sample%')").fetchone()[0]
    finally:db.close()
   except sqlite3.Error:return -1
  try:
   until(lambda:count()==n or t.proc.poll()!=None,230);first=round(now()-st,3);before=cpu(t.proc.pid);p=t.status();print('START',side,i,first,before,p,len(read(h/'executed')),count(),flush=True)
   assert p[2]==n and count()==n
   lat=[]
   for k in [3,20,37,54,71,88,105,122,139,156,173,190]:
    name=f'{k}.test.mjs';text=read(t.r/name).replace("const p='d/","const p='next/");start=now();t.put(name,text);v=t.cmd('status','--wait=15000','--json',f'{k}.test.mjs');dt=round((now()-start)*1000)
    s=json.loads(v.stdout)['selection'];lat.append(dt)
    if v.returncode or s.get('result')!='pass':print('LATE',i,k,dt,v.returncode,s.get('result'),s.get('reason'))
   time.sleep(.6);end=cpu(t.proc.pid);z=steal();ran=len(read(h/'executed'));curr=count();time.sleep(2);rest=len(read(h/'executed'))-ran
   print('PAIR',i,side,json.dumps(dict(total=end[0],root=end[1],startup=before[0],changes=round(end[0]-before[0],2),lat=lat,median=statistics.median(lat),slow=max(lat),steal_ticks=z[0]-a[0],all_ticks=z[1]-a[1],current=curr,executions=ran,repeats=rest)),flush=True)
  except Exception:
   print('CBROKEN',side,i,read(h/'log')[-500:],count(),len(read(h/'executed')),traceback.format_exc(),flush=True);raise
  finally:t.stop()
def runC():
 for i,pair in enumerate([('base','head'),('head','base'),('base','head')]):
  for side in pair:measure(side,i+1)

def idle(side,case):
 with tempfile.TemporaryDirectory(dir=T,prefix='i') as tmp:
  h=Path(tmp);t=Trial(h,side);setup(t,case);t.start()
  try:
   init=until(lambda:t.current(),16);time.sleep(.4);old=read(h/'asks').splitlines();begin=time.time();mutate(t,case)
   while time.time()-begin<330:
    s=t.rows()
    if s and ('aux/visible',) in s[-1]:break
    time.sleep(.09)
   dur=round(time.time()-begin,3);asks=[round(float(l.split()[0])-begin,3) for l in read(h/'asks').splitlines()[len(old):]]
   print('IDLE',side,case,dur,asks,read(h/'r-samples'),init,s,t.check(),flush=True)
  finally:t.stop()
def see(side,case,kind):
 with tempfile.TemporaryDirectory(dir=T,prefix='see') as tmp:
  h=Path(tmp);t=Trial(h,side);setup(t,case)
  assert 'aux/visible' not in t.git('ls-files') and 'aux/visible' not in t.git('ls-files','--others','--exclude-standard')
  t.start()
  try:
   old=until(lambda:t.current(),16);assert old[1][0][0]=='pass',old
   time.sleep(34 if kind=='regular' else .5);calls=read(h/'asks').splitlines();begin=time.time();mutate(t,case);assert 'aux/visible' in t.git('ls-files','--others','--exclude-standard');time.sleep(.2)
   start=t.rows();early=t.status();requested=round(time.time()-begin,3)
   if kind=='regular':
    until(lambda:len(read(h/'asks').splitlines())>len(calls),320);time.sleep(.3)
   at=round(time.time()-begin,3);s=t.rows();ask=[round(float(l.split()[0])-begin,3) for l in read(h/'asks').splitlines()[len(calls):]]
   warm=t.check();end=round(time.time()-begin,3);t.stop();before=read(h/'r-samples');(t.r/'.git/squeal').rename(h/'old-store')
   plain=sp.run(['node',src/'node_modules/vitest/vitest.mjs','run',N],cwd=t.r,env=t.env,capture_output=True,text=True,timeout=20)
   t.start();cold=until(lambda:t.current(),16);fresh=t.check();t.stop()
   print('SEE',side,case,kind,json.dumps(dict(early=early,requested=requested,at=at,asks=ask,end=end,plain=plain.returncode,hot=before,samples=read(h/'r-samples'),old=old,start=start,prior=s,warm=warm,fresh=fresh)),flush=True)
  except Exception:
   print('SEE_ERROR',side,case,kind,t.rows(),read(h/'log')[-500:],traceback.format_exc());raise
  finally:
   if t.proc.poll() is None:t.stop()
with cf.ThreadPoolExecutor(4) as pool:
 work=[pool.submit(see,side,case,kind) for kind in ['regular','now'] for side in ['base','head'] for case in ['outside','worktree']]
 for job in work:job.result()

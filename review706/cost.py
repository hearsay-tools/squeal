import json,os,sqlite3,statistics,sys,time,uuid,subprocess as sp,contextlib,re
from pathlib import Path
T=Path(os.environ['TMPDIR']); node=Path(os.environ['SQUEAL_NODE']).parent
F,N,M=24,160,240
names=[f'test/set{x:02}.test.mjs' for x in range(F)]
def daemon():
 ids=[]
 for p in Path('/proc').glob('[0-9]*'):
  with contextlib.suppress(OSError):
   if (p/'exe').readlink()==bin and b'--serve-live' in (p/'cmdline').read_bytes() and bytes(str(one),'utf8') in (p/'cmdline').read_bytes(): ids.append(int(p.name))
 assert len(ids)==1,ids
 return ids[0]
def rss(pid):
 try:return int(re.search(r'RssAnon:\s+(\d+)',Path(f'/proc/{pid}/status').read_text()).group(1))
 except (OSError,AttributeError):return 0
def call(w,*args,ok=True):
 p=sp.run(args,env=env,cwd=w,capture_output=True,text=True,timeout=140)
 if ok and p.returncode:raise ValueError((args[:3],p.returncode,p.stdout[-800:],p.stderr[-800:]))
 return p.stdout.strip()
def hook(w,s,event,which,sample=False,**kw):
 data=json.dumps(dict(cwd=str(w),session_id=s,hook_event_name=event,**kw)).encode(); peak=0
 start=time.perf_counter()
 p=sp.Popen([bin,'hook','claude-code',which],stdin=sp.PIPE,stdout=sp.PIPE,stderr=sp.PIPE,cwd=w,env=dict(env,CLAUDE_PLUGIN_ROOT=str(pack),CLAUDE_PROJECT_DIR=str(w)))
 if sample:
  p.stdin.write(data);p.stdin.close();p.stdin=None
  while p.poll() is None and time.perf_counter()-start<5:
   peak=max(peak,rss(p.pid));time.sleep(.0005)
  data=None
 out,err=p.communicate(data,timeout=15);ms=(time.perf_counter()-start)*1000
 assert p.returncode==0,(event,p.returncode,out[:200],err[:200])
 return round(ms,2),peak,(out+err).decode().replace('\\n','\n')
def begin(w,s,sample=False):
 ms,peak,txt=hook(w,s,'SessionStart','session-start',sample,source='startup')
 assert f'all {F} test files are current' in txt and 'not confirmed' not in txt,(ms,txt[:700])
 return ms,peak
def rig():
 for d in [home,base/'r',base/'t',one/'src',one/'test']:d.mkdir(mode=0o700,parents=True)
 (one/'.gitignore').write_text('node_modules/\n')
 (one/'package.json').write_text(json.dumps(dict(name='twelve',private=True,type='module')))
 (one/'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='demo',include=['test/*.test.mjs'])],coverage=dict(enabled=False),complexity=dict(enabled=True),lint=dict(enabled=False))))
 imports=''
 for i in range(M):
  mod=f'library-of-shared-test-fixtures-for-the-weekly-orders-and-stock-figures-part-{i:03}.mjs'
  (one/'src'/mod).write_text(f'export function adjust{i}(q) {{ return q>0 ? q*{i} : 0; }}\n')
  imports+=f"import '../src/{mod}';\n"
 for i,name in enumerate(names):
  (one/name).write_text(imports+f"import test from 'node:test';\nfor(let i=0;i<{N};i++) test('stock level in warehouse {i}, aisle '+i,()=>{{}});\n")
 call(one,'git','init','-q','-b','main');call(one,'git','add','.');call(one,'git','commit','-qm','stock')
 for w in roots[1:]:call(one,'git','worktree','add','-q','--detach',w)
 for w in roots:(w/'node_modules').mkdir()
def load(w):
 started=call(w,bin,'start',ok=False)
 msg=call(w,bin,'run','tests',*names,'--wait','90000',ok=False)
 status=call(w,bin,'status','--json',ok=False)
 if not status or json.loads(status)['testFileCounts']['current']!=F:raise ValueError((started[-240:],msg[-480:],status[:500]))
 print('loaded',w.name,json.loads(status)['testFileCounts']['current'])
def bench():
 rig(); load(one);time.sleep(2);pid=daemon();print('one worktree',rss(pid))
 sessions=[str(uuid.uuid4()) for w in roots]
 begin(one,sessions[0]);starts=[begin(one,str(uuid.uuid4()))[0] for _ in range(13)]
 m1=rss(pid); peaks=[begin(one,str(uuid.uuid4()),True)[1] for _ in range(7)]
 print('start',starts,'process sampled kB',peaks,'daemon',m1)
 for w in roots[1:]:load(w)
 time.sleep(2)
 with contextlib.closing(sqlite3.connect(f'file:{one}/.git/squeal/store.sqlite?mode=ro',uri=True)) as db:
  known=db.execute("select count(distinct worktree_id),count(*) from known_states where outcome='pass'").fetchone()
  print('kinds',db.execute('select c.kind,count(*) from known_states s join checks c on s.check_id=c.id group by c.kind').fetchall())
  size=db.execute('select count(*),sum(length(closure_paths)),min(json_array_length(closure_paths)) from test_files').fetchone()
  print('known',known,'lists',size);assert known==(12,F*(N+1)*12) and size[0]==F and size[-1]>=M
 for w,s in zip(roots,sessions):begin(w,s)
 print('after starts',rss(pid)); rounds=[];mem=[];warn=[]
 for i in range(4):
  times=[];start=time.perf_counter()
  for w,s in zip(roots,sessions):
   a,_,txt=hook(w,s,'UserPromptSubmit','user-prompt-submit',prompt='go')
   b,_,msg=hook(w,s,'Stop','stop',stop_hook_active=False)
   if txt or msg:warn.append((txt+msg)[:120])
   times.append([a,b])
  wall=round(1000*(time.perf_counter()-start),1);rounds.append(wall);mem.append(rss(pid));print('round',i,wall,mem[-1],times)
 print('hook notices',len(warn),warn[:2]);time.sleep(2);assert pid==daemon()
 print('RESULT',label,turn,'start ms',statistics.median(starts),'peak kB',statistics.median(peaks),'daemon1 kB',m1,'lap ms',statistics.median(rounds[1:]),'mem kB',statistics.median(mem[1:]),'after 2s',rss(pid))
 if label=='c':
  lines=(T/'images.log').read_text().splitlines();print('CONTROL',len(lines),lines[-12:]);assert any(s.startswith('12 ') and int(s.split()[1])>=12*F*N for s in lines)
for turn,label in enumerate(sys.argv[1:]):
 pack=T/label;bin=pack/'bin/squeal'; base=T/f'rig{label}{turn}';home=base/'h';roots=[base/f'w{i:02}' for i in range(12)];one=roots[0]
 env=dict(PATH=f'{pack}/bin:{node}:/usr/bin:/bin',HOME=str(home),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',XDG_RUNTIME_DIR=str(base/'r'),TMPDIR=str(base/'t'),SQUEAL_RUNNER_HOST=str(pack/'dist/cli/squeal.mjs'),**{f'GIT_{a}_{b}':'fixture@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
 print('launch',label,turn)
 try:bench()
 finally:
  for w in reversed(roots):
   if w.exists():call(w,bin,'stop',ok=False)

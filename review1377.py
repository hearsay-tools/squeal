from pathlib import Path
import collections,contextlib,json,os,sqlite3,subprocess as sp,sys,time,uuid,tempfile,re,shutil,threading
now=time.monotonic
sleep=time.sleep
mode=sys.argv[1]
code=Path.cwd(); sq=code/'rust/target/debug/squeal'; work=Path(tempfile.mkdtemp()); root=work/'fixture';home=work/'home';tmp=work/'tmp';runtime=work/'run';record=work/'starts';record.touch()
for p in (root,home,tmp,runtime):p.mkdir(mode=0o700)
env=dict(HOME=str(home),TMPDIR=str(tmp),XDG_RUNTIME_DIR=str(runtime),GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8',PATH=str(Path(shutil.which('node')).parent)+':/usr/bin:/bin',CLAUDE_PLUGIN_ROOT=str(code/'plugins/claude-code'),CLAUDE_PROJECT_DIR=str(root))
def call(*a,timeout=60,**kw):return sp.run(a,cwd=root,env=env,capture_output=True,text=True,timeout=timeout,**kw)
def cmd(*a):
 p=call(*a);assert not p.returncode,(p.stdout,p.stderr);return p.stdout
store=root/'.git/squeal/store.sqlite'
def rows(sql):
 try:
  with contextlib.closing(sqlite3.connect(f'file:{store}?mode=ro',uri=True)) as db:return db.execute(sql).fetchall()
 except sqlite3.OperationalError:return []
def put(path,text): (root/path).write_text(text)
N=1040; W=24 if mode=='messages' else 48
put('package.json',json.dumps({'private':True,'type':'module'}))
put('squeal.config.json',json.dumps(dict(nodeTest=[dict(name='app',include=['*.test.mjs'])],runner=dict(tierSize=3),baseline=dict(onStart='lookup-only'),**{k:dict(enabled=False) for k in ['lint','coverage','complexity']})))
for m in ['group','a','b','c','d']:put(m+'.mjs','export default 0;')
for i in range(N):
 name=f'w{i:04}' if i<N-4 else 'abcd'[i-(N-4)]
 m='group' if i<W else name if i>=N-4 else None
 text="import test from 'node:test';\n"
 if m:
  ms=(1400 if i==W-1 else 600) if m=='group' else 180
  text+=f'''import value from './{m}.mjs';import {{appendFileSync}} from 'node:fs';
test('probe-{name}',async()=>{{appendFileSync('{record}', Date.now()+' {name} '+value+'\\n');
 await new Promise(resolve=>setTimeout(resolve,{ms})); appendFileSync('{work}/ends',Date.now()+' {name} '+value+'\\n'); if(value % 2===1{(' && '+str(i)+' === '+str(W-1)) if m=='group' else ''})throw Error('wrong {name}');}});'''
 else:text+="test('unused',()=>{});"
 put(name+'.test.mjs',text)
cmd('git','init','-q','-b','main');cmd('git','add','.');cmd('git','-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','initial')
start=now();sessions=[str(uuid.uuid4()),str(uuid.uuid4())];heard=[[],[]];calls=collections.Counter();history=[]
def elapsed():return round(now()-start,3)
def hook(s,opening=False):
 event='SessionStart' if opening else 'PostToolBatch';arg='session-start' if opening else 'post-tool-batch'
 data=dict(cwd=str(root),session_id=sessions[s],hook_event_name=event)
 if opening:data.update(source='startup')
 else:data.update(tool_calls=[dict(tool_name='Read',tool_use_id=str(uuid.uuid4()),tool_input=dict(file_path=str(root/'a.mjs')))])
 p=call(sq,'hook','claude-code',arg,input=json.dumps(data),timeout=10);calls[p.returncode]+=1
 text=(p.stdout+'\n'+p.stderr).replace('\\n','\n').replace('\\"','"').strip()
 if opening or p.returncode or 'FAIL' in text or 'PASS' in text:print('HOOK',s,elapsed(),text[:1200])
 for state,what in re.findall(r'^\s*(FAIL|PASS)\s\s+(\S.*)$',text,re.M):
  name=re.search(r'probe-(\w+)',what);heard[s].append((elapsed(),state,name[1] if name else what))
def saved():return rows("select c.test_path,r.outcome,r.recorded_at from results r join checks c on c.id=r.check_id where c.kind='test' order by recorded_at")
def states():return {f.split('.')[0]:o for f,o in rows("select c.test_path,s.outcome from known_states s join checks c on c.id=s.check_id where s.validity='current' and c.kind='test'")}
def edit(m,v):
 put(m+'.mjs',f'export default {v};\n');history.append((elapsed(),m,v))
def until(t):sleep(max(0,start+t-now()))
last=f'w{W-1:04}'
def messages():
 # Ten blocks of 15 saves (1, 2, 3 seconds apart), with extra 8-second breaks.
 next_at=0;values=collections.Counter()
 done=threading.Event()
 def read():
  while not done.is_set():
   hook(0);hook(1);done.wait(.85)
 listener=threading.Thread(target=read,daemon=True);listener.start()
 for block in range(10):
  for n in range(15):
   until(next_at)
   if n==0 and block in [0,3,6,9]:m='group';v={0:1,3:2,6:4,9:5}[block]
   elif n==1:m='a';v=[1,2,3,4,5,6,7,8,10,11][block]
   elif n==3:m='b';v=[2,3,4,6,7,8,9,10,12,14][block]
   else:m='cd'[n%2];v=values[m]+2
   values[m]=v;edit(m,v);next_at+=[1,2,3][n%3]
  if block in (2,5,8):next_at+=8
  print('BLOCK',block,elapsed(),len(saved()),states())
 until(next_at);done.set();listener.join()
 for i in range(45):
  hook(0);hook(1)
  if i>=10 and len(states())==W+4:break
  sleep(1)
 print('EDITS',history);print('HOOKS',calls);print('HEARD',heard);print('STATES',states());print('TRANSITIONS',rows('select c.test_path,t.kind,t.to_outcome,t.revision from transitions t join checks c on c.id=t.check_id order by t.id'))
 expected={'a',last};assert len(states())==W+4 and {n for n,o in states().items() if o=='fail'}==expected
 for seq in heard:
  failing=set()
  for t,state,name in seq:
   assert (name in failing)==(state=='PASS'),(t,name,state,failing)
   if state=='FAIL':failing.add(name)
   else:failing.remove(name)
  assert failing==expected
  for name in expected:assert sum(t>=294 and n==name and o=='FAIL' for t,o,n in seq)==1
 print('MESSAGES OK',elapsed())
def starve():
 edit('group',2); wait=[]
 def named():
  p=call(sq,'status','--wait','180000',last+'.test.mjs',timeout=200);wait.append((elapsed(),p.returncode,p.stdout[-600:],p.stderr[-300:]))
 thread=threading.Thread(target=named);thread.start()
 for n in range(150):
  until(.8*(n+1));edit('abcd'[n%4],2*(n+1))
  if n%25==24:print('SAVE',n+1,elapsed(),len(saved()),len(states()),wait)
 for i in range(180):
  if len(states())>=W+4 and not thread.is_alive() and i>6:break
  sleep(.5)
 thread.join();print('WAIT',wait);print('STATES',states()); print('EDITS',history)
 print('RUNS',rows('select end_state,count(*) from runs group by 1'))
 print('ABNORMAL',[(r,fs,round(a/1000-wall,3),round(b/1000-wall,3),end) for r,fs,a,b,end in rows("select revision,test_files,started_at,ended_at,end_state from runs where end_state!='completed' order by started_at")])
 print('ENDS',(work/'ends').read_text().splitlines())
 print('BEGINS',record.read_text().splitlines())
 starts=collections.defaultdict(list);stored=collections.defaultdict(list)
 for line in record.read_text().splitlines():
  t,k,v=line.split(); starts[k].append((round(int(t)/1000-wall,3),v))
 for f,o,t in saved():stored[f.split('.')[0]].append(round(t/1000-wall,3))
 for k in [last,*'abcd',*[f'w{i:04}' for i in range(W-1)]]:print('RESULT',k,'starts',len(starts[k]),starts[k],'saved',len(stored[k]),stored[k])
 assert wait and wait[0][1]==0 and len(states())==W+4 and set(states().values())=={'pass'}
 print('STARVATION OK',elapsed())
try:
 print('START',cmd(sq,'start'))
 for i in range(240):
  if rows('select count(key) from test_file_keys')==[(N,)]:break
  sleep(.25)
 else:raise Exception(call(sq,'status','--full').stdout[:1000])
 if mode=='messages':hook(0,True);hook(1,True)
 sleep(2);print('LISTED',elapsed(),len(states()));start=now();wall=time.time()
 if mode=='messages':messages()
 else:starve()
finally:
 print('STOP',call(sq,'stop').stdout[-500:]);print('START COUNT',len(record.read_text().splitlines()))

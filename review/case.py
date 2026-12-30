import collections,contextlib,json,os,shutil,sqlite3,subprocess as sp,sys,tempfile,time,random
from pathlib import Path
side,case='head','again'
B=Path(tempfile.mkdtemp(dir=os.environ['TMPDIR'])); cli=B.parent/'squeal'; H=B/'h'; H.mkdir(); R=B/'r'; R.mkdir(mode=0o700)
env=dict(HOME=str(H),PATH=os.environ['PATH'],TMPDIR=str(B),XDG_RUNTIME_DIR=str(R),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',SQUEAL_RUNNER_HOST=str(Path('plugins/claude-code/dist/cli/squeal.mjs').resolve()),**{f'GIT_{a}_{b}':'x@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
start=time.monotonic()
def say(*args): print(side,case,round(time.monotonic()-start,2),*args,flush=True)
def call(t,*args,ok=True,text=None,timeout=140):
 p=sp.run(args,cwd=t,env=env,capture_output=True,text=True,input=text,timeout=timeout)
 if ok and p.returncode: raise RuntimeError((t.name,args,p.returncode,p.stdout[-800:],p.stderr[-800:]))
 return p.returncode,(p.stdout+p.stderr).strip()
def git(t,*args): return call(t,'git',*args)
def sql(q,*args):
 with contextlib.closing(sqlite3.connect(f'file:{db}?mode=ro',uri=True)) as c: return c.execute(q,args).fetchall()
def write(t,i): (t/'src.mjs').write_text(f'export const i = {i};\n')
def make(t,n,body,policy):
 t.mkdir(); (t/'.gitignore').write_text('node_modules/\n'); (t/'package.json').write_text('{"type":"module"}')
 (t/'squeal.config.json').write_text(json.dumps(dict(coverage=dict(enabled=False),lint=dict(enabled=False),**policy)))
 (t/'vitest.config.mjs').write_text("export default {test:{cache:false,maxWorkers:4,testTimeout:90000,include:['*.test.mjs']}};")
 write(t,0); (t/'via.mjs').write_text("export {i} from './src.mjs';")
 for j in range(n):
  (t/f'f{j:03}.test.mjs').write_text("""import {test,expect} from 'vitest';import {i} from './via.mjs'; import {appendFileSync,existsSync} from 'node:fs'; import {setTimeout as delay} from 'node:timers/promises';
test('evidence',async()=>{const [who,file]=import.meta.url.split('/').slice(-2); const last=file==='LAST'; if (last) await delay(350); if(i)appendFileSync('../starts',`${who} ${file} ${i} ${process.pid}\\n`);
BODY
expect(i).toBeGreaterThanOrEqual(0)})""".replace('BODY',body).replace('LAST',f'f{n-1:03}.test.mjs'))
 git(t,'init','-q','-b','main');git(t,'add','.');git(t,'commit','-qm','initial')
def modules(t):
 m=t/'node_modules';m.mkdir();(m/'vitest').symlink_to(Path('node_modules/vitest').resolve())
def setup(n,body='',policy={}):
 global trees,a,b,c,db,N,last
 N=n;last=f'f{N-1:03}.test.mjs';trees=[B/x for x in 'abc'];a,b,c=trees;db=a/'.git/squeal/store.sqlite'; make(a,n,body,policy)
 for t in (b,c):git(a,'worktree','add','-q','--detach',t)
 for t in trees:
  modules(t);say('start',t.name,call(t,cli,'start',ok=False)); rc,s=call(t,cli,'run','--all','--wait','110000',ok=False);say('warm',t.name,rc,s[-400:]);assert not rc
 say('warm states',states());assert all(len(curr(t))==n for t in trees)
def curr(t):return dict(sql("select k.path,k.key from test_file_keys k join worktrees w on w.id=k.worktree_id join checks c on c.project=k.project and c.test_path=k.path join known_states s on s.check_id=c.id and s.worktree_id=w.id where w.root=? and c.kind='test' and s.validity='current' and k.pending is null and k.key is not null",str(t)))
def states():return [(Path(w).name,p,v,o,n) for w,p,v,o,n in sql('select w.root,k.pending,s.validity,s.outcome,count(*) from test_file_keys k join worktrees w on w.id=k.worktree_id left join checks c on c.project=k.project and c.test_path=k.path left join known_states s on s.check_id=c.id and s.worktree_id=w.id group by 1,2,3,4')]
def wait(pred,sec=70):
 end=time.monotonic()+sec
 while not pred():
  if time.monotonic()>end: raise RuntimeError(('wait',states(),sql('select value from meta where key like "claim-wait:%"')))
  time.sleep(.1)
def starts():return [x.split() for x in (B/'starts').read_text().splitlines()] if (B/'starts').exists() else []
def runs():
 rows=sql('select w.root,r.revision,r.end_state,r.test_files from runs r join worktrees w on w.id=r.worktree_id where r.started_at>=? order by r.started_at',at)
 total=collections.Counter();freq=collections.Counter()
 for w,rev,e,fs in rows:
  files=[f['path'] for f in json.loads(fs)]; total[Path(w).name]+=len(files);freq.update(files);say('run',Path(w).name,rev,e,len(files),files[:2],last in files)
 say('distribution',total,sum(total.values()),len(freq),collections.Counter(freq.values()),'actual starts',len(starts()))
def count():
 global at
 setup(160);old=curr(a);time.sleep(1); at=time.time()*1000
 for t in trees:write(t,1)
 for t in trees:git(t,'commit','-qam','together')
 wait(lambda: all(len(k:=curr(t))==N and all(k[p]!=old[p] for p in k) for t in trees),160)
 time.sleep(1);say('end states',states());runs();assert curr(a)==curr(b)==curr(c)
def finish():
 for t in trees:
  if t.exists():say('stop',t.name,call(t,cli,'stop',ok=False)[0])
if case=='count':count();finish()

def cfg():
 p=H/'.config/squeal';p.mkdir(parents=True,exist_ok=True);(p/'config.json').write_text('{"capacity":{"hostSlots":24}}')
body="""if (last && i) {
 if(who==='b' && i%10===1) while(!existsSync('../go'+i)) await delay(40);
 if (i%10===2 || (i%10===1 && [31,51,71,91].includes(i))) throw Error('RED '+i);
}"""
def setto(t,i):
 write(t,i);git(t,'commit','-qam',str(i))
def fired(t,i):return [z for z in starts() if z[:3]==[t.name,last,str(i)]]
def keyrows(t):return dict(sql('select k.path,k.key from test_file_keys k join worktrees w on w.id=k.worktree_id where w.root=?',str(t)))
def waiters():return [(Path(w).name,n.split(':')[0]) for w,n in sql("select w.root,m.value from worktrees w join meta m on m.key='claim-wait:'||w.id where length(m.value)>0")]
def stage(i,role=None,other=True):
 global at,old,owner
 old={t:curr(t) for t in trees};at=time.time()*1000;setto(b,i);wait(lambda:fired(b,i),25)
 owner=time.monotonic();say('holding',i,states());setto(a,i)
 if other:setto(c,i)
 if side=='head':
  try:wait(lambda:dict(waiters()).get('a') and (not other or dict(waiters()).get('c')),6)
  except RuntimeError as err:say('no sample',err)
 else:time.sleep(2)
 say('claims',waiters(),states(),[(t.name,(keyrows(t).get(last) or '-')[:10],len(fired(t,i))) for t in trees]);
def release(i):(B/('go'+str(i))).touch()
def settled(ts):
 return all(len(rows:=curr(t))==N and all(k!=old[t].get(f) for f,k in rows.items()) for t in ts)
def facts(t,store):
 with contextlib.closing(sqlite3.connect(f'file:{store}?mode=ro',uri=True)) as conn:
  return {p:(k,v,o) for p,k,v,o in conn.execute('select k.path,k.key,s.validity,s.outcome from test_file_keys k join worktrees w on w.id=k.worktree_id join checks c on c.project=k.project and c.test_path=k.path join known_states s on s.check_id=c.id and s.worktree_id=w.id where w.root=? and c.kind="test"', [str(t)])}
def cold(t):
 d=Path(tempfile.mkdtemp(dir=B))/'fresh';git(B,'clone','-q','--no-local',t,d);modules(d)
 assert (d/'src.mjs').read_bytes()==(t/'src.mjs').read_bytes()
 call(d,cli,'start');rc,txt=call(d,cli,'run','--all','--force','--wait','30000',ok=False);r=facts(d,d/'.git/squeal/store.sqlite');call(d,cli,'stop',ok=False)
 if len(r)!=N or any(v!='current' for k,v,o in r.values()):raise RuntimeError(('cold',r,rc,txt[-500:]))
 return r
def diff(got,want):return [(f,got.get(f),want.get(f)) for f in set(got)|set(want) if got.get(f)!=want.get(f)]
def judge(ts,seed):
 wait(lambda:settled(ts),48); time.sleep(.65);say('settled',states());runs();seen={}
 for t in ts:
  src=(t/'src.mjs').read_text();i=int(src.split('= ')[1][:-2]);got=facts(t,db)
  if src not in seen:seen[src]=cold(t)
  want=seen[src];delta=diff(got,want)
  say('cold',seed,t.name,i,len(got),got[last],want[last],'starts',len(fired(t,i)),'differences',len(delta),delta[:1]);
  if want[last][2]=='fail':
   injected=dict(got);injected[last]=(want[last][0],'current','pass');say('PLANT waiter took a pass',diff(injected,want)[:1]);assert any(r[0]==last for r in diff(injected,want))
  if delta:say('DISAGREEMENT',seed,t.name,delta)
  if got[last][2]=='fail' and not fired(t,i):say('NO LOCAL WITNESS',t.name,i)
log=collections.defaultdict(list)
def hook(t,name):
 ev={'open':'SessionStart','edit':'PostToolBatch','read':'PostToolBatch','stop':'Stop'}[name];cmd={'SessionStart':'session-start','PostToolBatch':'post-tool-batch','Stop':'stop'}[ev]
 data=dict(cwd=str(t),session_id='11111111-1111-4111-8111-11111111111'+str(trees.index(t)),hook_event_name=ev)
 if name=='open':data.update(source='startup')
 elif name=='stop':data.update(stop_hook_active=False,last_assistant_message='Done.')
 else:data.update(tool_calls=[dict(tool_name='Edit' if name=='edit' else 'Read',tool_use_id='t'+str(time.monotonic_ns()),tool_input=dict(file_path=str(t/'src.mjs')),tool_output='ok',tool_output_error=False)])
 rc,s=call(t,cli,'hook','claude-code',cmd,text=json.dumps(data),ok=False,timeout=22)
 if s or rc or name!='read':say('hook',t.name,name,rc,s[:1800 if name!='open' else 300])
 log[t].append(s)
def deliver(ts):
 for _ in range(5):
  for t in ts:hook(t,'read')
  time.sleep(.45)
 for t in ts:
  say('delivery',t.name,[(s.count('PASS -> FAIL'),s.count('FAIL -> PASS')) for s in log[t] if s],sql("select t.revision,t.from_outcome,t.to_outcome from transitions t join worktrees w on w.id=t.worktree_id join checks c on c.id=t.check_id where w.root=? and c.test_path=? and c.kind='test'",str(t),last))
cfg();setup(12,body,dict(stop=dict(waitMs=800)))
for t in trees:hook(t,'open')
stage(31)
for t in trees:hook(t,'edit')
say('before',waiters(),states());setto(b,34);hook(b,'edit');time.sleep(.4);say('during',waiters(),states());release(31)
wait(lambda:settled([a,c]),48);time.sleep(2);say('after',waiters(),states());runs();deliver(trees)
for t in trees:
 hook(t,'stop');say('red',t.name,fired(t,31),facts(t,db)[last],call(t,cli,'status','--wait','9000',last,ok=False))
old={t:curr(t) for t in trees};at=time.time()*1000
for t in trees:setto(t,37);hook(t,'edit')
wait(lambda:settled(trees),48);say('green',states());runs();deliver(trees)
for t in trees:hook(t,'stop')
finish();say('END')

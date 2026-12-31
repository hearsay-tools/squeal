from w import *
import uuid, traceback,collections
N=300; side=sys.argv[1]; A='src/shared.mjs';B='src/special.mjs'
shared="export function hard(n){return 1;}\n"; special="export const value=1;\n"
hard="export function hard(n){\n"+''.join(f' if(n==={i}) return 2;\n' for i in range(23))+" return 2;\n}\n"
never=special+'export function never(x){return x?2:1;}\n'
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=True,include=['src/**']),coverage=dict(enabled=True,untested=True))
def project(fresh=False):
 f={A:hard if fresh else shared,B:never if fresh else special}
 for i in range(N):
  f[f'test/t{i}.test.mjs']=T+"import {hard} from '../src/shared.mjs';"+("import {value} from '../src/special.mjs';" if i==1 else '')+f"it('case{i}',()=>{{expect(hard({i})).toBeGreaterThan(0);"+("expect(value).toBe(1);" if i==1 else "expect(hard(0)).toBe(1);" if i==0 else '')+"});\n"
 s=World('fresh' if fresh else 'wide',f,conf,trees=2,label=side)
 for r in s.trees:
  q=r/'node_modules/@vitest';q.mkdir();(q/'coverage-v8').symlink_to(Path.cwd()/'node_modules/@vitest/coverage-v8')
 return s
sessions=[str(uuid.uuid4()),str(uuid.uuid4())];heard=[[],[]]
def hook(i,name='PostToolBatch',**data):
 r=s.trees[i];payload=dict(cwd=str(r),session_id=sessions[i],hook_event_name=name,**data)
 command={'SessionStart':'session-start','PostToolBatch':'post-tool-batch','Stop':'stop','PreToolUse':'pre-tool-use'}[name];p=sp.run([s.bin,'hook','claude-code',command],cwd=r,env=dict(s.env,CLAUDE_PROJECT_DIR=str(r)),input=json.dumps(payload),capture_output=True,text=True,timeout=25)
 msg=(p.stdout+'\n'+p.stderr).strip().replace('\\n','\n').replace('\\"','"');heard[i].append(msg)
 if msg or p.returncode or name!='PostToolBatch':log('HOOK',i,name,p.returncode,msg[:2200]);
def edit(path,old,new):
 for i,r in enumerate(s.trees):
  info=dict(file_path=str(r/path),old_string=old,new_string=new);hook(i,'PreToolUse',tool_name='Edit',tool_input=info);s.put(path,new,i);hook(i,tool_calls=[dict(tool_name='Edit',tool_use_id=str(uuid.uuid4()),tool_input=info)])
def scores(i):
 with contextlib.closing(sqlite3.connect(f'file:{s.state}/code.sqlite?mode=ro',uri=True)) as db:return db.execute('select c.path,c.qualified_name,s.measure,s.outcome,s.value,s.threshold from states s join checks c on s.check_id=c.id where s.worktree_id=? order by 1,2,3',(s.id(i),)).fetchall()
def monitor(label,count,middle=False):
 t=time.time();last=0;edited=False;final=False
 while time.time()-t<235:
  states=[s.store(i) for i in range(2)];totals=[dict(collections.Counter(v.values())) for v in states];cur=[sum(x in ('pass','fail') for x in v.values()) for v in states];ready=all(x.get('fail',0)==count and x.get('pass',0)==N-count for x in totals)
  if time.time()-last>4:log('WAIT',label,totals);last=time.time()
  if middle:
   for i in range(2):hook(i,tool_calls=[dict(tool_name='Read',tool_use_id=str(uuid.uuid4()),tool_input=dict(file_path=str(s.trees[i]/A)))])
   if not edited and time.time()-t>2 and all(0<x<N for x in cur):
    log('SECOND',totals);edit(B,special,never);edited=True
  if ready and (not middle or edited):
   sc=[scores(i) for i in range(2)]
   if all(len(x)>0 and all(r[3]!='pending' for r in x) for x in sc):final=True;break
  time.sleep(.65)
 time.sleep(2);log('FINAL',label,totals,scores(0),scores(1));check(final,label+' settled');
 if not final:log('STATUS',s.sq('status')[:3]);s.dump()
 if middle:check(edited,'second while both running')
 return [scores(i) for i in range(2)]
def start():
 for i in range(2):s.start(i)
def stop():
 for i in (1,0):log('STOP',s.sq('stop',w=i)[:3])
s=project();start()
try:
 monitor('initial',0)
 for i in range(2):hook(i,'SessionStart',source='startup')
 edit(A,shared,hard);actual=monitor('edited',1,True)
 for i in range(2):
  hook(i,'Stop',stop_hook_active=False);hook(i,tool_calls=[dict(tool_name='Read',tool_use_id=str(uuid.uuid4()),tool_input=dict(file_path=str(s.trees[i]/A)))])
  text='\n'.join(heard[i]);log('LINES',i,[l for l in text.splitlines() if 'FAIL' in l][:20]);log('STATUS',i,s.sq('status',w=i)[:3]);log('CODE',i,s.sq('code',w=i)[:3]);check(sum(r[3]=='fail' for r in actual[i])>=2,'score fails '+str(i))
finally:stop()
s=project(True);start()
try:
 fresh=monitor('fresh',1);check(fresh==actual,'same rows and scores as fresh',len(fresh[0]))
finally:stop()
end()


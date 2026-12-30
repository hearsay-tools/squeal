import os,sys,json,sqlite3,subprocess as sp,time,shutil,tempfile,contextlib
from pathlib import Path
D=Path(os.environ['TMPDIR']); W=Path.cwd(); side=sys.argv[1]
cmd=['node',D/'stable/dist/cli/squeal.mjs'] if side=='stable' else [D/(side+'-bin')]
print(side,cmd)
def init(name):
 global H,env,A,B,C
 H=D/name; H.mkdir(mode=0o700); A,B,C=[H/n for n in 'abc']
 env=dict(PATH=os.environ['PATH'],HOME=str(H),TMPDIR=str(H),XDG_RUNTIME_DIR=str(H),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',**{f'GIT_{a}_{b}':'t@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
 if side!='stable':env['SQUEAL_RUNNER_HOST']=str(W/'plugins/claude-code/dist/cli/squeal.mjs')
 A.mkdir();git(A,'init','-q','-b','main')
def git(t,*args):sp.run(['git',*args],cwd=t,env=env,check=True)
def put(t,f,s):
 p=H/'put';p.write_text(s);p.replace(t/f)
def sq(t,*args,raw=False):
 p=sp.run([*cmd,*args],cwd=t,env=env,capture_output=True,text=True,timeout=50)
 out=(p.stdout+' '+p.stderr).strip(); j={}
 if '--json' in args:
  try:j=json.loads(p.stdout)
  except ValueError:pass
 if 'selection' in j:out=json.dumps(j['selection'],separators=(',',':'))
 elif 'named' in j:out=str((j.get('stale'),j.get('named')))
 elif 'why' in args and j:out=str((list(j),j.get('state'),j.get('changesInClosure'),j.get('check')))
 print(t.name,*args,'=>',p.returncode,out[:1600])
 return p.returncode,j
def hook(t,ev):
 info={'cwd':str(t),'session_id':'11111111-1111-4111-8111-111111111111','hook_event_name':{'session-start':'SessionStart','post-tool-batch':'PostToolBatch'}[ev], 'source':'startup','tool_calls':[dict(tool_name='Edit',tool_use_id='edit1',tool_input=dict(file_path=str(t/'u.test.mjs')))]}
 call=[*cmd,'hook','claude-code',ev] if side!='stable' else ['node',D/'stable/dist'/(ev+'.mjs')]
 p=sp.run(call,cwd=t,input=json.dumps(info),env=dict(env,CLAUDE_PROJECT_DIR=str(t),CLAUDE_PLUGIN_ROOT=str(W/'plugins/claude-code' if side!='stable' else D/'stable')),capture_output=True,text=True,timeout=15);print(ev,p.returncode,(p.stdout+p.stderr)[:850])
def sql(q,*a):
 with contextlib.closing(sqlite3.connect(f'file:{A}/.git/squeal/store.sqlite?mode=ro',uri=True)) as db:return db.execute(q,a).fetchall()
def rows(label):
 r=sql('''select t.path,t.project,substr(w.root,-1),t.updated_at,length(t.closure_paths),substr(k.key,1,10),substr(p.key,1,10), k.revision,substr(t.closure_paths,-140) from test_files t left join worktrees w on w.id=t.updated_by join test_file_keys k using(project,path) join worktrees a on a.id=k.worktree_id left join test_file_keys p on p.worktree_id=t.updated_by and p.project=t.project and p.path=t.path where a.root=? order by 1,2''',str(A));print('ROWS',label,*r,sep='\n');print('bytes',sum(x[4] for x in r));return r
def modules(t):
 (t/'node_modules').mkdir();(t/'node_modules/vitest').symlink_to(W/'node_modules/vitest');(t/'node_modules/@vitest').symlink_to(W/'node_modules/@vitest')
def make(n=2,kind='multi'):
 init(kind);put(A,'.gitignore','node_modules/\n');put(A,'package.json','{"type":"module"}')
 deep='/'.join(['d'*210]*10);d=A/'data'/deep;d.mkdir(parents=True)
 for i in range(1040):(d/str(i)).touch()
 put(A,'squeal.config.json',json.dumps({'coverage':{'enabled':False},'inputs':{'t.test.mjs':['data/**','signal.txt'],'v.test.mjs':['data/**']}}))
 put(A,'signal.txt','ok');put(A,'left.mjs',"export default 'good'");put(A,'right.mjs',"export default 'bad'");put(A,'other.mjs',"export default 'other'")
 put(A,'u.test.mjs',"test('u',()=>{});")
 if kind=='multi':
  put(A,'vitest.config.mjs',"import {fileURLToPath} from 'node:url'; const at=name=>fileURLToPath(new URL(`./${name}.mjs`,import.meta.url)); export default {test:{cache:false,projects:['left','right'].map(name=>({resolve:{alias:{'#who':at(name)}},test:{globals:true,name,include:[name==='left'?'*.test.mjs':'t.test.mjs']}}))}};")
  put(A,'t.test.mjs',"import who from '#who';test('works',()=>{if(who!=='good')throw Error('wrong '+who)});")
 else:
  put(A,'vitest.config.mjs',"export default {resolve:{preserveSymlinks:true},test:{globals:true,cache:false,include:['*.test.mjs']}};")
  put(A,'v.test.mjs',"test('pad',()=>{});");(A/'real').mkdir();put(A,'real/x.mjs','export default 1;');(A/'sub').symlink_to('real');put(A,'t.test.mjs',body('left',kind=='null'))
 git(A,'add','.');git(A,'commit','-qm','seed');modules(A)
 for t in (B,C)[:n-1]:
  git(A,'worktree','add','-qb',t.name,str(t));modules(t)
  if kind=='multi':put(t,'right.mjs',"export default 'bad'; //peer")
  elif kind!='equal':put(t,'t.test.mjs',body('other' if t==C else 'right',kind=='null'))
def body(name,null=False):return ("import x from './sub/x.mjs';" if null else '')+"import who from './"+name+".mjs';test('works',()=>{if(who!=='good')throw Error('wrong '+who)});"
def wait(t,f):return sq(t,'status','--wait=12000',f,'--json')
def read(kind,n):
 make(n,kind);sq(A,'warmup');rows('initial');wait(A,'left.mjs');hook(A,'session-start')
 for t in (B,C)[:n-1]:sq(t,'start');wait(t,'t.test.mjs');rows('peer '+t.name)
 put(A,'u.test.mjs',"test('u',()=>{});//edited");wait(A,'u.test.mjs');r=rows('relisted');assert sum(x[4] for x in r)>4<<20
 for f in ('left.mjs','right.mjs','signal.txt'):
  sq(A,'status',f,'--json');code,v=wait(A,f)
  if f=='signal.txt' and kind=='multi':
   def check(files):return sorted((x['project'],x['verdict']) for x in files)==[('left','pass'),('right','fail')]
   files=v['selection']['testFiles']; bad=[x for x in files if x['project']!='right']
   print('oracle actual',check(files),'planted omission of right',bad,'caught',not check(bad))
 rows('verdict');hook(A,'post-tool-batch');sq(A,'why','t.test.mjs > works','--json');sq(A,'impact','left.mjs','right.mjs','--json');sq(A,'run','left.mjs','--wait=5000');sq(A,'run','tests','left.mjs','--wait=8000');sq(A,'run','--fast','--wait=12000');rows('end')
 if kind=='null':
  for flag in (False,True,False):
   put(A,'t.test.mjs',body('left',flag));wait(A,'t.test.mjs');rows('null '+str(flag));wait(A,'left.mjs')
 for t in (A,B,C)[:n]:sq(t,'stop')
if __name__=='__main__':
 for k,n in [('multi',2),('null',3),('equal',3),('different',3)]:
  try:read(k,n)
  except Exception:
   import traceback;traceback.print_exc()

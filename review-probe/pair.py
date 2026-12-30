import json, os, subprocess as sp, tempfile, sqlite3, zlib, hashlib
from pathlib import Path
import time,sys
bad=[]
mode=sys.argv[1];stable=os.environ['REV'].startswith('ace8');mixed=os.environ['TYPE']=='mixed'
dist=Path('plugins/claude-code/dist').resolve();node=['node','--disable-warning=ExperimentalWarning']
exe=[*node,dist/'cli/squeal.mjs'] if stable else [Path('rust/target/debug/squeal').resolve()]
home=Path(tempfile.mkdtemp())
A=home/'a';B=home/'b';A.mkdir()
env={'HOME':str(home),'XDG_RUNTIME_DIR':str(home),'TMPDIR':str(home),'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1'}
def run(root,*argv):
 return sp.run(argv,env=env,cwd=root,capture_output=True,text=True,timeout=100)
def git(root,*argv):
 p=run(root,'git','-c','user.name=T','-c','user.email=t@example.org',*argv);assert p.returncode==0,p.stderr
def cli(root,*argv):
 p=run(root,*exe,*argv)
 print(root.name,*argv,'exit',p.returncode, p.stderr[:300]);assert p.returncode in (0,1,2,3),p
 if '--json' in argv:
  if root==A and 'signal.txt' in argv:
   n=len(json.loads(p.stdout).get('selection',{}).get('testFiles',[]));print('VERDICT',mode,os.environ['TYPE'],' '.join(argv),'selected',n,'exit',p.returncode,'OK' if (n,p.returncode)==(2,1) else 'WRONG');bad.append((n,p.returncode)!=(2,1))
  out=json.loads(p.stdout);sel=out.get('selection',{}); print('CUT', {k:sel.get(k) for k in ['result','code','complete','reason','paths','testFiles']},'known',[(f['check'].get('project'),f['check'].get('testPath'),f.get('validity')) for f in out.get('knownFailures',[])][:4]);return p.returncode
 print(p.stdout[:700]);return p.returncode
def put(p,text):p.write_text(text)
def summary():
 db=sqlite3.connect('file:'+str(A/'.git/squeal/store.sqlite')+'?mode=ro',uri=True)
 print('LIST SIZE',db.execute('SELECT count(*),sum(json_array_length(closure_paths)),sum(length(closure_paths)) FROM test_files').fetchone())
 for row in db.execute("""SELECT k.worktree_id,k.project,substr(k.key,1,8),t.updated_by,t.closure_paths,w.key=k.key,i.imports FROM test_file_keys k JOIN test_files t USING(project,path) LEFT JOIN test_file_list_walks w USING(project,path) LEFT JOIN test_file_imports i ON i.path=k.path AND i.project=k.project AND i.key=k.key WHERE k.path='t.test.mjs' ORDER BY k.worktree_id,k.project"""):
  who=lambda id:'A' if id==hashlib.sha256(str(A).encode()).hexdigest()[:16] else 'B'
  print('ROW',who(row[0]),row[1:3], 'owner',who(row[3]),row[4][:450], 'matching binding',row[5],'imports',zlib.decompress(row[6],-15)[:250] if row[6] else None)
 db.close()
git(A,'init','-q')
put(A/'package.json','{"type":"module","private":true}');put(A/'package-lock.json','{"lockfileVersion":3}')
put(A/'.gitignore','node_modules/\n')
put(A/'squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-only'},'inputs':{'t.test.mjs':['signal.txt'],'pad*.test.mjs':['inputs/*.txt']},'observe':{'runtimeInputs':True},'lint':{'enabled':False},'coverage':{'enabled':False},'complexity':{'enabled':False}}))
put(A/'vitest.config.mjs',"""export default {test:{cache:false,projects:['left','right'].map(name=>({define:{__RIGHT__:name==='right'},test:{name,include:['*.test.mjs']}}))}};""")
put(A/'t.test.mjs',"""import {test} from 'vitest';import fs from 'node:fs';test('works',()=>{if(__RIGHT__ && fs.readFileSync('flag.txt','utf8')==='bad')throw Error('wrong flag')})""")
config=json.loads((A/'squeal.config.json').read_text())
if mode=='retired': config['daemon']={'idleExitMinutes':0.12,'unusedExitMinutes':0.12}
if mode=='quiet': config['runner']={'hostIdleMinutes':1}
if mixed:
 config['nodeTest']=[{'name':'right','include':['t.test.mjs']}]
 put(A/'vitest.config.mjs',"export default {test:{cache:false,name:'left',include:['*.test.mjs']}};")
 put(A/'t.test.mjs',"""import fs from 'node:fs'; const vt=!!process.env.VITEST;const {test}=vt ? await import('vitest') : await import('node:test');test('works',()=>{if(!vt && fs.readFileSync('flag.txt','utf8')==='bad')throw Error('wrong flag')})""")
put(A/'squeal.config.json',json.dumps(config))
put(A/'signal.txt','ok');put(A/'flag.txt','bad')
(A/'inputs').mkdir()
for i in range(820):put(A/'inputs'/('v'*65+str(i)+'.txt'),'x')
for i in range(43):put(A/('pad%d.test.mjs'%i),"import {test} from 'vitest';test('pad',()=>{});")
git(A,'add','.');git(A,'commit','-qm','tests');git(A,'worktree','add','-q','--detach','../b')
put(B/'vitest.config.mjs',(A/'vitest.config.mjs').read_text().replace("['left','right']","['right']"));put(B/'flag.txt','good');git(B,'add','flag.txt','vitest.config.mjs');git(B,'commit','-qm','different')
config.pop('daemon',None);config.pop('runner',None)
put(B/'squeal.config.json',json.dumps(config))
if mixed:put(B/'vitest.config.mjs',"export default {test:{cache:false,name:'left',include:['pad*.test.mjs']}};")
for root in (A,B):
 (root/'node_modules').mkdir()
 for mod in ['vitest','@vitest']:(root/'node_modules'/mod).symlink_to(Path('node_modules',mod).resolve())
def hook(name,event):
 args=[*node,dist/(name+'.mjs')] if stable else [*exe,'hook','claude-code',name]
 data={'cwd':str(A),'session_id':'s','hook_event_name':event,'source':'startup','turn_id':'t1','tool_name':'Edit','tool_calls':[{'tool_name':'Edit','tool_input':{'file_path':str(A/'signal.txt')}}]}
 p=sp.run(args,cwd=A,env=env,input=json.dumps(data),capture_output=True,text=True,timeout=30)
 print('HOOK',event,p.returncode,p.stdout[:1500],p.stderr[:400])
def states():
 db=sqlite3.connect('file:'+str(A/'.git/squeal/store.sqlite')+'?mode=ro',uri=True)
 print('STATES',list(db.execute("SELECT c.project,c.kind,s.outcome,s.validity FROM known_states s JOIN checks c ON s.check_id=c.id WHERE c.test_path='t.test.mjs' AND s.worktree_id=? ORDER BY 1,2",(hashlib.sha256(str(A).encode()).hexdigest()[:16],))))
 db.close()
def rest():
 p=run(A,*exe,'status','--json');d=json.loads(p.stdout);print('REST', {k:v for k,v in d.items() if any(s in k.lower() for s in ['daemon','quiet','host','idle','rest','alive'])})
print('VERSION',run(A,*exe,'--version').stdout[:100])
plain=run(A,'node','node_modules/vitest/vitest.mjs','run','t.test.mjs');print('PLAIN',plain.returncode,plain.stdout[:550],plain.stderr[:250])
if mixed:print('PLAIN NODE',run(A,'node','--test','t.test.mjs').returncode)
hook('session-start','SessionStart'); hook('user-prompt-submit','UserPromptSubmit')
cli(A,'run','tests','t.test.mjs','--wait','30000');summary();states()
cli(A,'status','--wait','20000','--json','signal.txt')
if mode in ('retired','quiet'):
 time.sleep(13 if mode=='retired' else 68);rest()
if stable:cli(B,'start')
cli(B,'run','tests','t.test.mjs','--wait','30000')
if mode=='peer-stopped':cli(B,'stop','--until-start')
print('BEFORE ASK');summary(); states()
answer=cli(A,'status','--wait','20000','--json','signal.txt');print('FINAL EXIT',answer);summary()
cli(A,'status');cli(A,'status','--json','signal.txt');summary()
put(A/'signal.txt','changed'); hook('post-tool-batch','PostToolBatch');time.sleep(5); hook('post-tool-batch','PostToolBatch');states();summary()
cli(A,'status','--wait','20000','--json','signal.txt')
if mode!='peer-stopped':cli(B,'stop')
cli(A,'stop')
sys.exit(any(bad))

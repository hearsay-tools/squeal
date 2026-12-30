# Both worktrees have the same two projects of the same file. argv: scenario.
import json, os, subprocess as sp, tempfile, sqlite3, hashlib, sys, time
from pathlib import Path
mode=sys.argv[1];stable=os.environ['REV'].startswith('ace8');mixed=os.environ['TYPE']=='mixed'
dist=Path('plugins/claude-code/dist').resolve();node=['node','--disable-warning=ExperimentalWarning']
exe=[*node,dist/'cli/squeal.mjs'] if stable else [Path('rust/target/debug/squeal').resolve()]
home=Path(tempfile.mkdtemp());A=home/'a';B=home/'b';A.mkdir()
env={'HOME':str(home),'XDG_RUNTIME_DIR':str(home),'TMPDIR':str(home),'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1'}
def run(root,*argv,**kw):return sp.run(argv,env=env,cwd=root,capture_output=True,text=True,timeout=100,**kw)
def git(root,*argv):
 p=run(root,'git','-c','user.name=T','-c','user.email=t@example.org',*argv);assert p.returncode==0,p.stderr
def put(p,text):p.write_text(text)
wid=lambda r:hashlib.sha256(str(r).encode()).hexdigest()[:16]
def sql(q,*a):
 db=sqlite3.connect('file:'+str(A/'.git/squeal/store.sqlite')+'?mode=ro',uri=True,timeout=10)
 try:return list(db.execute(q,a))
 finally:db.close()
name={wid(A):'A',wid(B):'B'}
def rows(tag):
 print('ROWS',tag,[(name.get(w,w),p,(k or 'none')[:6],'list by',name.get(u,u)) for w,p,k,u in sql("SELECT k.worktree_id,k.project,k.key,t.updated_by FROM test_file_keys k LEFT JOIN test_files t USING(project,path) WHERE k.path='t.test.mjs' ORDER BY 1,2")])
def states(root):return dict(((p,k),(o,v)) for p,k,o,v in sql("SELECT c.project,c.kind,s.outcome,s.validity FROM known_states s JOIN checks c ON s.check_id=c.id WHERE c.test_path='t.test.mjs' AND s.worktree_id=?",wid(root)))
def until(what,f,limit=60):
 end=time.time()+limit
 while time.time()<end:
  try:
   if f():return print('REACHED',what)
  except sqlite3.Error as e:pass
  time.sleep(.1)
 print('NOT REACHED',what,states(A),states(B))
def settled(root,right):
 s=states(root)
 return s.get(('right','test'))==(right,'current') and s.get(('left','test'),(0,0))[1]=='current'
def hook(root,script,event,**more):
 args=[*node,dist/(script+'.mjs')] if stable else [*exe,'hook','claude-code',script]
 p=run(root,*args,input=json.dumps({'cwd':str(root),'session_id':'s'+root.name,'hook_event_name':event,**more}))
 print('HOOK',root.name,event,p.returncode,p.stdout[:1300],p.stderr[:300]);return p.stdout+p.stderr
def edited(root,file):return hook(root,'post-tool-batch','PostToolBatch',tool_calls=[{'tool_name':'Edit','tool_input':{'file_path':str(root/file)}}])
def answer(p):
 try:sel=json.loads(p.stdout).get('selection',{})
 except ValueError:return ['no json',p.stdout[:200]],None
 return sorted(f['project'] for f in sel.get('testFiles',[])),sel.get('complete')
def judge(tag,q,p,want,code=1):
 got,complete=answer(p)
 ok=set(want)<=set(got) and p.returncode==code
 print('ANSWER','OK' if ok else 'WRONG',mode,tag,q,'selected',got,'exit',p.returncode,'complete',complete,'want',want,code)
def ask(tag):
 rows(tag)
 for wait in ([],['--wait','20000']):
  judge(tag,('wait ' if wait else 'snapshot ')+'signal.txt',run(A,*exe,'status',*wait,'--json','signal.txt'),['left','right'])
 for f,want in (('flag.txt',['left','right']),('shared.mjs',['left','right']),('t.test.mjs',['left','right']),('right.mjs',['right'])):
  judge(tag,'wait '+f,run(A,*exe,'status','--wait','20000','--json',f),want)
 judge(tag,'wait left.mjs (passes)',run(A,*exe,'status','--wait','20000','--json','left.mjs'),['left'],0)
 for argv in (['impact','signal.txt'],['impact','--json','signal.txt'],['why','[right] t.test.mjs > works']):
  p=run(A,*exe,*argv);print('READER',tag,argv,p.returncode,p.stdout[:900].replace('\n',' | '),p.stderr[:200])
 rows(tag+' after')
def plain(root):
 p=[run(root,'node','node_modules/vitest/vitest.mjs','run','t.test.mjs').returncode]
 if mixed:p.append(run(root,'node','--test','t.test.mjs').returncode)
 print('PLAIN',root.name,p)
slow="await new Promise(r=>setTimeout(r,4000));" if mode=='race' else ''
load="const {test}=process.env.VITEST?await import('vitest'):await import('node:test');" if mixed else "import {test} from 'vitest';"
git(A,'init','-q')
put(A/'package.json',json.dumps({'type':'module','private':True,'imports':{'#who':'./right.mjs'}}));put(A/'package-lock.json','{"lockfileVersion":3}')
put(A/'.gitignore','node_modules/\n')
config={'baseline':{'onStart':'lookup-only'},'inputs':{'t.test.mjs':['signal.txt']},'observe':{'runtimeInputs':True},'lint':{'enabled':False},'coverage':{'enabled':False},'complexity':{'enabled':False}}
if mixed:config['nodeTest']=[{'name':'right','include':['t.test.mjs']}]
put(A/'squeal.config.json',json.dumps(config))
head="import {fileURLToPath} from 'node:url';const at=n=>fileURLToPath(new URL(`./${n}.mjs`,import.meta.url));const project=name=>({resolve:{alias:{'#who':at(name)}},test:{name,include:['*.test.mjs']}});"
put(A/'vitest.config.mjs',head+("export default {...project('left')};" if mixed else "export default {test:{cache:false,projects:['left','right'].map(project)}};"))
put(A/'t.test.mjs',"import fs from 'node:fs';import who from '#who';import './shared.mjs';"+load+"test('works',async()=>{const s=fs.readFileSync('signal.txt','utf8').trim();fs.readFileSync('flag.txt');"+slow+"if(who==='right-bad'||who.startsWith('right')&&s==='broken')throw Error('right is broken')});")
for f,t in {'left.mjs':"export default 'left';",'right.mjs':"export default 'right';",'shared.mjs':'export default 1;','signal.txt':'ok','flag.txt':'x'}.items():put(A/f,t)
git(A,'add','.');git(A,'commit','-qm','tests');git(A,'worktree','add','-q','--detach','../b')
for root in (A,B):
 (root/'node_modules').mkdir()
 for mod in ['vitest','@vitest']:(root/'node_modules'/mod).symlink_to(Path('node_modules',mod).resolve())
def begin(root):
 print('START',root.name,run(root,*exe,'start').returncode)
 hook(root,'session-start','SessionStart',source='startup');hook(root,'user-prompt-submit','UserPromptSubmit',prompt='x')
def named(root):
 p=run(root,*exe,'run','tests','t.test.mjs','--wait','40000');print('RUN BY NAME',root.name,p.returncode,p.stdout[:200],p.stderr[:200])
def change(root,file,text):put(root/file,text);return edited(root,file)
def news(tag):
 out=edited(A,'t-nothing')+hook(A,'stop','Stop',stop_hook_active=False)
 print('ANSWER','OK' if '[right]' in out else 'NO NEWS',mode,tag,'hook text names the failing project:', '[right]' in out)
print('VERSION',run(A,*exe,'--version').stdout[:60])
R2="export default 'right2';"
if mode=='name':
 # (a) and (c): A broke a file of one project. B is at the base, left is stored.
 begin(A);named(A);until('A passes',lambda:settled(A,'pass'))
 change(A,'right.mjs',"export default 'right-bad';");until('A fails',lambda:settled(A,'fail'));plain(A);ask('before')
 begin(B);named(B);rows('B ran');ask('after');news('after')
elif mode in('edit','stored'):
 # (b): both sessions live. A breaks the source it asks about; B edits another file.
 first,second=(A,B) if mode=='edit' else (B,A)
 begin(first);named(first);begin(second);named(second);rows('both ran')
 if mode=='edit':change(A,'signal.txt','broken')
 else:change(A,'right.mjs',"export default 'right-bad';")
 until('A fails',lambda:settled(A,'fail'));plain(A);rows('A edited')
 change(B,'right.mjs',R2);until('B settled',lambda:settled(B,'pass'));rows('B edited')
 news('after');ask('after')
elif mode=='same-edit':
 # Both have the same changed source, and B also another file of one project.
 begin(A);named(A);begin(B);named(B)
 change(A,'signal.txt','broken');until('A fails',lambda:settled(A,'fail'));plain(A)
 change(B,'signal.txt','broken');until('B fails',lambda:settled(B,'fail'))
 change(B,'right.mjs',"export default 'other';");until('B settled',lambda:settled(B,'pass'));rows('B edited')
 news('after');ask('after')
elif mode=='race':
 begin(A);named(A);begin(B);named(B)
 for i in range(3):
  change(A,'signal.txt','broken'+'\n'*i)
  p=sp.Popen([*map(str,exe),'status','--wait','40000','--json','signal.txt'],env=env,cwd=A,stdout=sp.PIPE,stderr=sp.PIPE,text=True)
  time.sleep(1+i*.7);change(B,'right.mjs',f"export default 'right-{i}';")
  out,err=p.communicate(timeout=90)
  judge('race %d'%i,'wait signal.txt',sp.CompletedProcess([],p.returncode,out,err),['left','right']);rows('race %d'%i)
 plain(A);until('A fails',lambda:settled(A,'fail'));ask('after')
for root in (B,A):run(root,*exe,'stop')

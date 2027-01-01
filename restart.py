from pathlib import Path
import concurrent.futures as cf,contextlib,json,os,sqlite3,subprocess as sp,sys,time,uuid,tempfile,re,shutil,threading
now=time.monotonic
sleep=time.sleep
code=Path.cwd();plugin=code/'plugins/claude-code'; stable=sys.argv[1]=='stable';sq=plugin/'bin/squeal' if stable else code/'rust/target/debug/squeal'
work=Path(tempfile.mkdtemp());root=work/'fixture';home=work/'home';tmp=work/'tmp';runtime=work/'run';gate=work/'gate';mark=work/'mark'
for p in (root,home,tmp,runtime,root/'.build',root/'node_modules'):p.mkdir(mode=0o700)
env=dict(HOME=str(home),TMPDIR=str(tmp),XDG_RUNTIME_DIR=str(runtime),GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8',PATH=str(Path(shutil.which('node')).parent)+':/usr/bin:/bin',CLAUDE_PLUGIN_ROOT=str(plugin),CLAUDE_PROJECT_DIR=str(root))
def call(*a,timeout=40,**kw):return sp.run(a,cwd=root,env=env,capture_output=True,text=True,timeout=timeout,**kw)
def cmd(*a):
 p=call(*a);assert not p.returncode,(p.stdout,p.stderr);return p.stdout
store=root/'.git/squeal/store.sqlite'
def state():
 try:
  with contextlib.closing(sqlite3.connect(f'file:{store}?mode=ro',uri=True,timeout=.1)) as db:return db.execute("select s.validity,s.outcome,substr(k.key,1,9),k.revision,(select count(*) from meta where key like '%.unlooked') from known_states s join checks c on s.check_id=c.id join test_file_keys k on k.path=c.test_path where c.kind='test' and c.test_path='out.test.mjs'").fetchall()
 except sqlite3.OperationalError as e:return str(e)
def put(path,text): (root/path).write_text(text)
(root/'node_modules/vitest').symlink_to((code/'node_modules/vitest').resolve())
put('package.json',json.dumps({'private':True,'type':'module'}));put('package-lock.json','{"lockfileVersion":3}')
put('squeal.config.json',json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'),**{k:dict(enabled=False) for k in ['lint','coverage','complexity']})))
put('.gitignore','node_modules\n.build/\n');put('.build/out.txt','2')
put('vitest.config.mjs',f'''import fs from 'node:fs';
export default async function() {{
 if(fs.existsSync('{gate}')) {{
   const until=Number(fs.readFileSync('{gate}','utf8'));
   if(Date.now()<until) {{fs.appendFileSync('{mark}',Date.now()+'\\n');await new Promise(r=>setTimeout(r,Math.max(0,until-Date.now())))}}
 }}
 return {{test:{{cache:false,include:['*.test.mjs']}}}};
}}''')
name='out.test.mjs'
put(name,"""import {test} from 'vitest';import fs from 'node:fs';
test('even',()=>{const v=fs.readFileSync('.build/out.txt','utf8');if(Number(v)%2)throw Error('odd '+v)});""")
cmd('git','init','-q','-b','main');cmd('git','add','.');cmd('git','-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','initial')
clock=now();phase='baseline';wall=0
args={'all':['status'],'named':['status',name],'wait':['status','--wait','20000',name],'json':['status','--json',name],'start':['start'],'stop':['stop']}
def elapsed():return round(now()-clock,3)
def read(k):
 at=elapsed();st=state()
 if k=='hook':
  arg=['node','--disable-warning=ExperimentalWarning',plugin/'dist/session-start.mjs'] if stable else [sq,'hook','claude-code','session-start']
  p=call(*arg,input=json.dumps(dict(cwd=str(root),session_id=str(uuid.uuid4()),hook_event_name='SessionStart',source='startup')))
 else:p=call(sq,*args[k])
 out=(p.stdout+' '+p.stderr).strip().replace(str(work),'FIX').replace(str(code),'CODE').replace('\\n',' ').replace('\\"','"');out=' '.join(out.split());done=elapsed()
 if k=='json':
  try:
   data=json.loads(p.stdout);out=str({key:data.get(key) for key in ['revision','daemon','selection']})
  except ValueError:pass
 print('OBS',phase,k,at,done,p.returncode,st,state(),out[:2000],flush=True)
 return p.returncode

def until(t):sleep(max(0,t-elapsed()))
def run(case):
 global clock,phase,wall
 phase=case;wall=time.time();clock=now();gate.write_text(str(int(wall*1000)+3500))
 if case=='offline':put('.build/out.txt','3')
 with cf.ThreadPoolExecutor(12) as pool:
  boot=pool.submit(read,'start')
  if case=='gap':
   while not mark.exists() and elapsed()<2.4:sleep(.005)
   print('AT GAP',elapsed(),mark.exists(),state());put('.build/out.txt','5')
  else:until(.08)
  print('EDIT',phase,elapsed(),state());futs=[boot]
  for i,t in enumerate([0,.6,1.8,3,4,5.5,8,11]):
   until(t);futs.extend(pool.submit(read,k) for k in ['all','named','hook']+(['json'] if i in (0,2,5,7) else [])+(['wait'] if i in (0,7) else []))
  for f in futs:f.result()
 print('MARK',phase, [round(int(x)/1000-wall,3) for x in mark.read_text().splitlines()] if mark.exists() else 'none');print('END',phase,elapsed(),state());read('stop')
try:
 print('VERSION',cmd(sq,'--version').strip());read('start');assert read('wait')==0;assert 'pass' in str(state()),state();sleep(1);read('stop');sleep(.3)
 run(sys.argv[2])
finally:
 print('STOP',call(sq,'stop').returncode)

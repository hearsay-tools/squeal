import os,subprocess as sp,sys,tempfile,time,sqlite3,collections
from pathlib import Path as Path
side=sys.argv[1]; root=Path.cwd(); home=Path(tempfile.mkdtemp()); repo=home/'p'; repo.mkdir(); (repo/'node_modules').mkdir()
for dep in ('vitest','@vitest'): (repo/'node_modules'/dep).symlink_to(root/'node_modules'/dep)
env=dict(HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),PATH=os.environ['PATH'])
cli=[str(root/'rust/target/debug/squeal')] if side!='stable' else ['node',str(home.parent/'stable/plugins/claude-code/dist/cli/squeal.mjs')]
def run(*args): return sp.run(args,cwd=repo,env=env,capture_output=True,text=True,timeout=60)
def put(name,text):
 p=repo/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
put('.gitignore','node_modules/\nout/\n');put('package.json','{"type":"module"}');put('vitest.config.mjs',"export default {test:{globals:true,include:['*.test.mjs']}};");put('squeal.config.json','{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}');put('src.mjs','export const tick=1;')
for form,code in [('sync','fs.rmSync(d,o)'),('promise','await fs.promises.rm(d,o)'),('callback','await new Promise((ok,no)=>fs.rm(d,o,e=>e?no(e):ok()))')]:
 put(f'out/{form}/old','old');put(form+'.test.mjs',"import fs from 'node:fs';import{tick}from'./src.mjs';it('readback',async()=>{const d='out/"+form+"',o={recursive:true,force:true};fs.appendFileSync('../counts','"+form+"'+tick+'\\n');"+code+";fs.mkdirSync(d);const s=''+Date.now();fs.writeFileSync(d+'/s',s);if(fs.readFileSync(d+'/s','utf8')!==s)throw Error('wrong')});")
run('git','init','-q').check_returncode();run('git','add','-A').check_returncode();run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','setup').check_returncode()
def count(): return collections.Counter((home/'counts').read_text().split()) if (home/'counts').exists() else {}
try:
 a=run(*cli,'start');print(side,run(*cli,'--version').stdout,run('node','-v').stdout,a.returncode,a.stdout[:240],a.stderr[:240])
 for edit in (1,2):
  if edit==2:put('src.mjs','export const tick=2;')
  last=count();t=q=time.time()
  while time.time()-q<8 and time.time()-t<40:
   time.sleep(.5);n=count()
   if n!=last:last=n;q=time.time()
  print('CASE',side,edit,count());db=sqlite3.connect('file:'+str(repo/'.git/squeal/store.sqlite')+'?mode=ro',uri=True)
  for rec in db.execute("select c.test_path,s.outcome,s.validity,substr(s.summary,1,135) from known_states s join checks c on c.id=s.check_id where c.kind='file' or s.outcome='fail'"):print('STATE',*rec)
  print(run(*cli,'status').stdout[:550]);db.close()
finally:run(*cli,'stop')

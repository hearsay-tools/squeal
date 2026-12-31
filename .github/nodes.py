import os,sys,shutil,json,subprocess as sp,time,tempfile,pty,select,threading,traceback,hashlib,signal
from pathlib import Path as P
T=P(os.environ['TMPDIR']); src=P.cwd(); wh=os.environ['WH']; native=src/'rust/target/debug/squeal'; stable=src/'plugins/pi/dist/cli/squeal.mjs'
now=time.monotonic
class Case:
 def __init__(self):
  self.h=h=P(tempfile.mkdtemp(dir=T,prefix='s'))
  self.e={'HOME':str(h),'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1','SQUEAL_RELEASE_SOURCE':str(T/'assets'),'SQUEAL_RUNNER_HOST':str(src/'plugins/claude-code/dist/cli/squeal.mjs')}
  for key,d in dict(TMPDIR='t',XDG_RUNTIME_DIR='r',XDG_CONFIG_HOME='cfg',XDG_CACHE_HOME='c',XDG_STATE_HOME='state',XDG_DATA_HOME='data',SQUEAL_NATIVE_HOME='native',SQUEAL_BIN_DIR='bin',CLAUDE_CONFIG_DIR='claude',CODEX_HOME='codex').items():
   self.e[key]=str(h/d)
   if d in ('r','t','bin'): (h/d).mkdir(mode=0o700)
  assert len(str(h/'r/squeal/squeal-1234567890123456.sock'))<104
  self.launch=h/'bin/squeal';self.link=h/'native/current';shutil.copy2(src/'plugins/claude-code/bin/squeal-launcher',self.launch)
  self.ver=['--version','0.1.812'];self.sh=['sh',src/'install.sh','--native',*self.ver,'--antigravity'];self.rs=[native,'update',*self.ver]
 def run(self,*a,cwd=None,inp=b'',check=True,timeout=30):
  x=sp.run(a,cwd=cwd or self.h,env=self.e,input=inp,capture_output=True,timeout=timeout)
  if check and x.returncode:raise Exception(a,x.returncode,x.stdout[-500:],x.stderr[-1000:])
  return x
 def repo(self,name):
  p=self.h/name;p.mkdir();(p/'node_modules').mkdir();(p/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'interrupt':{'onRegression':True}}));(p/'a.test.mjs').write_text("import test from 'node:test';test('transition',()=>{});")
  self.run('git','init','-q',cwd=p);self.run('git','add','.',cwd=p);self.run('git','-c','user.name=Review','-c','user.email=test@example.org','commit','-qm','setup',cwd=p);return p

import sqlite3
for mode in (['real','closure','bad-dir','bad-flat'] if wh=='head' else ['real','bad-dir','bad-flat']) if 'nodes' in __file__ else ['real','closure']:
 f=Case();repo=f.repo('test');b=repo/'b.test.mjs';b.write_text("import test from 'node:test';test('sibling',()=>{});")
 (repo/'dir').mkdir();(repo/'dir/seed').write_text('ok');
 body="""import test from 'node:test';import fs from 'node:fs';test('read',()=>{let entries=fs.readdirSync('dir',{recursive:true});let names=fs.readdirSync('.git');let ref=fs.readFileSync('.git/HEAD','utf8');if(entries.includes('broken')||ref.includes('badbranch'))throw Error('BROKE '+ref+entries);});"""
 if 'nodes' not in __file__:
  (repo/'node_modules/vitest').symlink_to(src/'node_modules/vitest');(repo/'.gitignore').write_text('node_modules/\n');(repo/'package.json').write_text('{"type":"module"}');(repo/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['*.test.mjs']}};");conf=json.loads((repo/'squeal.config.json').read_text());del conf['nodeTest'];(repo/'squeal.config.json').write_text(json.dumps(conf));body=body.replace("import test from 'node:test'","import {test} from 'vitest'")
 (repo/'a.test.mjs').write_text(body);b.write_text(body);f.run('git','add','.',cwd=repo);f.run('git','-c','user.name=Review','-c','user.email=test@example.org','commit','-qm','inputs',cwd=repo);f.run('git','branch','badbranch',cwd=repo);branch=f.run('git','branch','--show-current',cwd=repo).stdout.decode().strip()
 host=f.h/'host.mjs';marker=f.h/'hits';real=src/'plugins/claude-code/dist/cli/squeal.mjs'
 host.write_text(r'''import fs from 'node:fs';
 const say=process.stdout.write.bind(process.stdout), mode='%s', real='%s', marker='%s', prefix='\u0001squeal-runner-host ';
 function change(obj){
  if(!obj||typeof obj!=='object')return;
  if(obj.testFile?.path==='a.test.mjs' && Array.isArray(obj.paths)){
    fs.appendFileSync(marker,'closure:'+JSON.stringify(Object.keys(obj))+'\n');
    if(mode==='closure' && !obj.directories)obj.paths.push('../outside.mjs');
    if(Array.isArray(obj.directories)){
     fs.appendFileSync(marker,'observed:'+JSON.stringify([obj.directories,obj.recursive,obj.paths])+'\\n');
     if(mode==='bad-flat')obj.directories.push('../badfolder');if(mode==='bad-dir'){obj.directories.push('../badfolder');obj.recursive=[...(obj.recursive||[]),'../badfolder'];}
    }
  }
  if(obj.testFile?.path==='b.test.mjs' && Array.isArray(obj.directories)){fs.appendFileSync(marker,'B obs:'+JSON.stringify([obj.directories,obj.recursive,obj.paths])+'\n');}if(false){
    fs.appendFileSync(marker,'runner:'+JSON.stringify(Object.keys(obj))+'\n');
    if(mode==='runner')obj.files.push('/not-a-file','bad//name','nul\0');
    if(mode==='roots')obj.roots=['../outside.mjs'];
  }
  for(const item of Object.values(obj))change(item);
 }
 process.stdout.write=(line,...args)=>{
  const text=line.toString(),i=text.indexOf(prefix);
  if(i>=0){const v=JSON.parse(text.slice(i+prefix.length));change(v);line=text.slice(0,i)+prefix+JSON.stringify(v)+'\n';}
  return say(line,...args);
 };
 process.argv[1]=real;await import(real);
 '''%(mode,real,marker));f.e['SQUEAL_RUNNER_HOST']=str(host)
 def status(label,name):
  x=f.run(native,'status','--wait','6000','--json',name,cwd=repo,check=False);v=json.loads(x.stdout);sel=v.get('selection',{});print('FILE',mode,label,name,x.returncode,sel.get('result'),sel.get('reason'),str(sel.get('testFiles'))[:350],str(v.get('failedRunners'))[:320],x.stderr[:160]);return x.returncode
 try:
  x=f.run(native,'start',cwd=repo,check=False);print('START',mode,x.returncode,x.stderr[:180]);time.sleep(1.7)
  s=status('initial','b.test.mjs');status('initial','a.test.mjs');print('PLANT',mode,marker.exists(),marker.read_text()[:380] if marker.exists() else '-')
  def read(step):
   time.sleep(1.4);direct=f.run('node','--test','b.test.mjs',cwd=repo,check=False) if 'nodes' in __file__ else None;print('DIRECT',mode,step,direct.returncode if direct else '-');status(step,'a.test.mjs');status(step,'b.test.mjs');
   with sqlite3.connect('file:'+str(repo/'.git/squeal/store.sqlite')+'?mode=ro',uri=True) as db:print('KEYS',mode,step,db.execute('select path,substr(key,1,16) from test_file_keys order by path').fetchall())
  if mode.startswith('bad-') or (mode=='closure' and wh=='base'):continue
  read('plain');d=repo/'dir/broken';d.write_text('broken');read('add');d.rename(f.h/'removed');read('remove');f.run('git','switch','badbranch',cwd=repo);read('switch');f.run('git','switch',branch,cwd=repo);read('back');print('SEEN',mode,list(set(marker.read_text().splitlines()))[:8]);
 finally:f.run(native,'stop',cwd=repo,check=False)

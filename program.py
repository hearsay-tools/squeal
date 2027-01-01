import json,os,uuid,time,subprocess as sp,sqlite3,sys,contextlib,re,tempfile,shutil,collections,concurrent.futures,traceback
from pathlib import Path
T=Path(os.environ['TMPDIR']); root=Path.cwd(); label=sys.argv[1]; binary=root/'rust/target/debug/squeal'; host=root/'plugins/claude-code/dist/cli/squeal.mjs'; now=time.monotonic
class Fixture:
 def __init__(self,id):
  self.base=Path(tempfile.mkdtemp(prefix=id)); self.path=self.base/'r'; self.path.mkdir(); self.log=self.base/'count'; self.session=str(uuid.uuid4()); self.heard=[]
  self.env=dict(HOME=str(self.base),TMPDIR=str(self.base),XDG_RUNTIME_DIR=str(self.base),PATH=os.environ['PATH'],SQUEAL_NO_UPDATE='1',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(host),SQUEAL_BIN=str(binary),CLAUDE_PROJECT_DIR=str(self.path),CLAUDE_PLUGIN_ROOT=str(root/'plugins/claude-code'),LANG='C.UTF-8')
  self.git('init','-qb','main');self.git('config','user.email','probe@example.org');self.git('config','user.name','probe')
  (self.path/'node_modules').mkdir();(self.path/'node_modules/vitest').symlink_to(root/'node_modules/vitest');(self.path/'gen').mkdir();self.put('.gitignore','node_modules/\n');self.put('squeal.config.json','{"coverage":{"enabled":false}}');self.put('package.json','{"type":"module"}')
 def run(self,*args,stdin=None,check=True,timeout=45):
  z=sp.run(args,cwd=self.path,input=stdin,env=self.env,text=True,capture_output=True,timeout=timeout)
  if check and z.returncode:raise RuntimeError(args,z.returncode,z.stdout[-800:],z.stderr[-800:])
  return z
 def put(self,p,s): (self.path/p).write_text(s)
 def git(self,*a):return self.run('/usr/bin/git',*a)
 def hook(self,start=False):
  attrs=dict(session_id=self.session,cwd=str(self.path),hook_event_name='SessionStart' if start else 'PostToolBatch')
  if start:attrs.update(source='startup')
  else:attrs.update(tool_calls=[dict(tool_name='Read',tool_use_id=str(uuid.uuid4()),tool_input=dict(file_path=str(self.path/'src.mjs')))])
  z=self.run(binary,'hook','claude-code','session-start' if start else 'post-tool-batch',stdin=json.dumps(attrs),check=False)
  text=(z.stdout+'\n'+z.stderr).replace('\\n','\n');self.heard.extend(re.findall(r'^\s*(FAIL|PASS)\s\s+(.*)',text,re.M));return text
 def sql(self,q):
  try:
   with contextlib.closing(sqlite3.connect(f'file:{self.path}/.git/squeal/store.sqlite?mode=ro',uri=True)) as db:return db.execute(q).fetchall()
  except sqlite3.OperationalError as e:
   if 'no such table' in str(e) or 'unable to open' in str(e):return []
   raise
 def start(self,n):
  self.run(binary,'start');self.hook(True);self.idle(n,0,initial=True)
 def idle(self,n,atleast,initial=False):
  t=now();last=None;since=t
  while now()-t<40:
   keys=self.sql('select project,path,revision,pending from test_file_keys order by project,path');counts=self.counts();s=(keys,counts)
   if last!=s:last=s;since=now()
   if len(keys)==n and sum(counts.values())>=atleast and all(not k[-1] for k in keys) and now()-since>(.8 if initial else 2):return
   time.sleep(.25)
  print('IDLE LIMIT',last,flush=True)
 def counts(self):return collections.Counter(self.log.read_text().splitlines()) if self.log.exists() else collections.Counter()
 def snapshot(self):
  z=self.run(binary,'status','--json','.',check=False);j=json.loads(z.stdout);files=j.get('selection',{}).get('testFiles',[])
  return dict(exec=dict(self.counts()),runs=self.sql('select count(*) from runs')[0][0],states=self.sql("select c.project,test_path,outcome,validity,substr(summary,1,80) from known_states k join checks c on k.check_id=c.id where kind='test' order by 1,2"),saved=self.sql("select c.project,test_path,outcome,r.key=t.key from results r join checks c on r.check_id=c.id join test_file_keys t on c.project=t.project and c.test_path=t.path where kind='test'"),status=[(x['project'],x['path'],x['state'],x.get('verdict')) for x in files],trans=self.sql("select project,test_path,to_outcome from transitions t join checks c on c.id=t.check_id where c.kind='test'"),heard=list(self.heard))
 def stop(self): self.run(binary,'stop',timeout=100)

def primary(pair):
 n,new=pair;id=f'{label}-{n}-'+('new' if new else 'fixed'); f=Fixture(id); N=2*n
 cfg=dict(cache=False,include=['*.test.mjs']);
 if n==2:cfg['projects']=[dict(test=dict(name=k,include=['*.test.mjs'],env=dict(ID=k))) for k in ['one','two']]
 f.put('vitest.config.mjs','export default '+json.dumps(dict(test=cfg)));f.put('src.mjs','export default 0');
 for name in ['broken','works']:
  f.put(name+'.test.mjs', '''import {it,expect} from 'vitest';import fs from 'node:fs';import x from './src.mjs';
it('checkNAME',async()=>{const id='NAME'+(process.env.ID||''); fs.appendFileSync(LOG,id+'\\n');
const p=process.cwd()+'/gen/'+id+SUFFIX+'.mjs'; fs.writeFileSync(p,'export default '+x+'; // '+process.hrtime.bigint());
const {default:y}=await import(/* @vite-ignore */ p);expect(y).not.toBe(BAD)})'''.replace('NAME',name).replace('LOG',json.dumps(str(f.log))).replace('SUFFIX','process.hrtime.bigint()' if new else "''").replace('BAD','1' if name=='broken' else '42'))
 f.git('add','-A');f.git('commit','-qm','before');
 try:
  f.start(N);print(id,'initial',f.counts(),flush=True);f.put('src.mjs','export default 1');f.hook();f.idle(N,N);f.hook();a=f.snapshot();print(id,'edit',json.dumps(a),flush=True)
  time.sleep(60);f.hook();b=f.snapshot();print(id,'quiet',json.dumps(b),flush=True)
  f.put('src.mjs','export default 2');f.hook();f.idle(N,sum(b['exec'].values())+N);f.hook();time.sleep(3);f.hook();c=f.snapshot();print(id,'fixed',json.dumps(c),flush=True)
  return dict(id=id,quietRuns=b['runs']-a['runs'],told=len([x for x in b['heard'] if x[0]=='FAIL']),saved=sum(len(x['saved']) for x in [a,b,c]),left=[x for x in c['states'] if x[2]=='fail'])
 finally:f.stop()
if __name__=='__main__':
 with concurrent.futures.ThreadPoolExecutor(4) as pool:
  for z in pool.map(primary,[(1,False),(1,True),(2,False),(2,True)]):print('SUMMARY',z,flush=True)

"""Private two-file shipping-CLI fixtures, store snapshots and plain oracles."""
import collections,hashlib,json,os,pathlib,shutil,signal,sqlite3,subprocess,tempfile,time,zlib
W=pathlib.Path.cwd();RUNNER=os.environ['REVIEW_RUNNER'];OUT=W/'evidence'/RUNNER;OUT.mkdir(parents=True,exist_ok=True);ROWS=[]
SOURCE="export const stamp='OLD';\nexport function score(x){\nif(x===0)return 0;\nif(x===1)return 1;\nif(x===2)return 2;\nreturn 3;\n}\n"
def blob(s):return hashlib.sha1(b'blob '+str(len(s.encode())).encode()+b'\0'+s.encode()).hexdigest()
def call(args,cwd,env,timeout=90):
 at=time.monotonic()
 try:
  p=subprocess.run(list(map(str,args)),cwd=cwd,env=env,capture_output=True,text=True,timeout=timeout);code,out,err=p.returncode,p.stdout,p.stderr
 except subprocess.TimeoutExpired:code,out,err=124,'','probe deadline'
 return dict(args=list(map(str,args)),code=code,out=out,err=err,seconds=time.monotonic()-at)
def save(row):
 row['runner']=RUNNER;ROWS.append(row);(OUT/f'{len(ROWS):04d}.json').write_text(json.dumps(row,indent=2));print(json.dumps({k:v for k,v in row.items()if k not in ['calls','before','after','reference','plain']}),flush=True)
def inflate(b):return json.loads(zlib.decompressobj(-15).decompress(b))
def open_db(p):
 d=sqlite3.connect('file:'+str(p)+'?mode=ro',uri=True,timeout=1);d.row_factory=sqlite3.Row;return d

def snapshot(root):
 result=dict(results=[],runs=[],keys=[],coverage=[],parts=[],states=[],meta=[],record_errors=[])
 with open_db(root/'.git/squeal/store.sqlite')as db:
  result['results']=[dict(r)for r in db.execute('SELECT c.test_path,c.kind,c.full_name,r.key,r.run_id,r.outcome,r.recorded_at FROM results r JOIN checks c ON c.id=r.check_id')]
  result['runs']=[dict(r)for r in db.execute('SELECT id,test_files,started_at,ended_at,end_state,log_dir FROM runs ORDER BY started_at')]
  result['keys']=[dict(r)for r in db.execute('SELECT project,path,key,pending FROM test_file_keys')]
 with open_db(root/'.git/squeal/code.sqlite')as db:
  result['states']=[dict(r)for r in db.execute('SELECT c.path,c.qualified_name,s.measure,s.outcome,s.value,s.threshold,s.blob FROM states s JOIN checks c ON c.id=s.check_id')]
  result['meta']=[dict(r)for r in db.execute("SELECT key,value FROM meta WHERE key LIKE 'coverage:%'")]
  for r in db.execute('SELECT result_key,provider_version,record,recorded_at FROM coverage'):
   data=dict(key=r[0],version=r[1],recorded_at=r[3],record=None,sources=[])
   try:
    record=inflate(r[2]);data['record']=record
    if record.get('sources'):data['sources']=record['sources']
    else:
     at=ident=0;pairs=record['parts']
     for i in range(0,len(pairs),2):
      at+=pairs[i];ident+=pairs[i+1]
      part=db.execute('SELECT part FROM coverage_parts WHERE id=?',[ident]).fetchone();source=inflate(part[0]);assert source['path']==record['unread'][at];data['sources'].append(source);result['parts'].append(dict(id=ident,source=source))
   except Exception as e:result['record_errors'].append(str(e))
   result['coverage'].append(data)
 return result

def current_key(s,path):return next((r['key']for r in s['keys']if r['path']==path),None)
def record(s,key):return next((r for r in s['coverage']if r['key']==key),None)
def integrity(s,executions):
 saved={r['key']for r in s['results']};bad=[dict(reason='record-decode-error',error=e)for e in s['record_errors']]
 for r in s['coverage']:
  if r['key']not in saved:bad.append(dict(reason='record-without-result',key=r['key']))
  for src in r['sources']:
   if src['path']=='subject.js'and src['blob']not in [blob(SOURCE.replace('OLD',mark))for mark in ['WARM','OLD','NEW']]:bad.append(dict(reason='wrong-source-blob',key=r['key'],source=src))
  producers=[x for x in s['results']if x['key']==r['key']and x['test_path']=='a.test.mjs']
  for producer in producers:
   run=next((x for x in s['runs']if x['id']==producer['run_id']),None)
   if not run:continue
   seen=[x for x in executions if x.get('file')=='a.test.mjs'and run['started_at']<=x['at']<=(run['ended_at']or producer['recorded_at'])+100]
   expected={blob(SOURCE.replace('OLD',x['stamp']))for x in seen}
   for src in r['sources']:
    if src['path']=='subject.js'and expected and src['blob']not in expected:bad.append(dict(reason='blob-not-executed-by-producer',key=r['key'],blob=src['blob'],expected=sorted(expected)))
 return bad

class Fixture:
 def __init__(self,side):
  self.side=side;self.dir=pathlib.Path(tempfile.mkdtemp(prefix='r1061-'+side+'-'));self.root=self.dir/'repo';self.root.mkdir();self.home=self.dir/'home';self.home.mkdir(mode=0o700);self.tmp=self.dir/'tmp';self.tmp.mkdir();self.calls=[];self.process=None
  self.bin=W/'releases'/side/'squeal';self.host=W/'releases'/side/'host/cli/squeal.mjs';self.env=dict(os.environ,HOME=str(self.home),TMPDIR=str(self.tmp),XDG_CONFIG_HOME=str(self.home/'.config'),XDG_STATE_HOME=str(self.home/'.state'),XDG_CACHE_HOME=str(self.home/'.cache'),XDG_RUNTIME_DIR=str(self.home),SQUEAL_RUNNER_HOST=str(self.host),GIT_NO_REPLACE_OBJECTS='1')
  for k in ['GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN']:self.env.pop(k,None)
  (self.root/'node_modules').symlink_to(W/'subject/node_modules',target_is_directory=True)
  self.put('package.json','{"type":"module","devDependencies":{"vitest":"*"}}');self.put('.gitignore','node_modules\n');self.put('subject.js',SOURCE.replace('OLD','WARM'))
  cfg=dict(baseline=dict(onStart='lookup-only'),observe=dict(runtimeInputs=False),coverage=dict(enabled=True,untested=False),lint=dict(enabled=False),complexity=dict(enabled=True,threshold=20,include=['subject.js']),crap=dict(enabled=True,threshold=4),interrupt=dict(onRegression=False),runner=dict(timeoutMs=30000,tierSize=4))
  if RUNNER=='nodeTest':cfg.update(nodeTest=[dict(name='app',argv=['--test-concurrency=2'],include=['*.test.mjs'])],vitest=dict(exclude=['**/*']))
  self.put('squeal.config.json',json.dumps(cfg));self.put('vitest.config.mjs',"export default{test:{include:['*.test.mjs'],fileParallelism:true,maxWorkers:2,watch:false}}")
  self.put('a.test.mjs',self.test('a',False));self.put('b.test.mjs',self.test('b',True));(self.dir/'hold').touch();(self.dir/'executions.jsonl').write_text('')
  for args in [['git','init','-q'],['git','add','.']]:assert call(args,self.root,self.env)['code']==0
 def put(self,p,s):(self.root/p).write_text(s)
 def test(self,name,hold):
  prefix="import test from'node:test';"if RUNNER=='nodeTest'else"import{test}from'vitest';"
  return prefix+"import fs from'node:fs';import{score,stamp}from'./subject.js';const dir=process.cwd()+'/..';const file="+json.dumps(name+'.test.mjs')+";function say(phase){fs.appendFileSync(dir+'/executions.jsonl',JSON.stringify({file,phase,stamp,pid:process.pid,at:Date.now(),values:[0,1,2,3].map(score)})+'\\n');fs.writeFileSync(dir+'/'+file+'-'+phase,'')}test('works',async()=>{say('open');"+("while(fs.existsSync(dir+'/hold')&&!process.env.REVIEW_PLAIN)await new Promise(r=>setTimeout(r,5));"if hold else'')+"say('end')});\n"
 def cli(self,*args,timeout=90):
  r=call([self.bin,*args],self.root,self.env,timeout);self.calls.append(r);return r
 def executions(self):return [json.loads(l)for l in (self.dir/'executions.jsonl').read_text().splitlines()]
 def until(self,fn,seconds=20):
  by=time.monotonic()+seconds
  while time.monotonic()<by:
   if fn():return True
   time.sleep(.005)
  return False
 def full(self):
  self.process=subprocess.Popen([str(self.bin),'run','--all','--wait','60000'],cwd=self.root,env=self.env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 def collect(self):
  if not self.process:return None
  try:out,err=self.process.communicate(timeout=70);code=self.process.returncode
  except subprocess.TimeoutExpired:self.process.kill();out,err=self.process.communicate();code=124
  r=dict(args=['run','--all','--wait','60000'],code=code,out=out,err=err);self.calls.append(r);self.process=None;return r
 def snap(self):return snapshot(self.root)
 def plain(self):
  args=['node','--test','a.test.mjs','b.test.mjs']if RUNNER=='nodeTest'else['node',str(W/'subject/node_modules/vitest/vitest.mjs'),'run','--maxWorkers=2']
  r=call(args,self.root,dict(self.env,REVIEW_PLAIN='1'),timeout=40);self.calls.append(r);return r
 def daemon_pid(self):
  for p in pathlib.Path('/proc').iterdir():
   if not p.name.isdigit():continue
   try:args=(p/'cmdline').read_bytes().split(b'\0')
   except OSError:continue
   if str(self.root/'.git').encode()in args and any(x in args for x in [b'--serve-live',b'--serve-live-inherited']):return int(p.name)
  return None
 def close(self):
  (self.dir/'hold').unlink(missing_ok=True)
  if self.process:self.collect()
  self.cli('stop',timeout=15);shutil.rmtree(self.dir,ignore_errors=True)

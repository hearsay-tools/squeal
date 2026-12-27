import os,sys,json,time,pathlib as P,tempfile,subprocess as sp,threading,http.server,re,uuid,traceback
W=P.Path.cwd(); OUT=W/'evidence';OUT.mkdir(exist_ok=True)
def emit(**x):print(json.dumps(x),flush=True)
def cmd(a,cwd,env,stdin=None,timeout=80):
 t=time.monotonic()
 try:
  r=sp.run([str(x) for x in a],cwd=cwd,env=env,input=stdin,text=True,stdout=sp.PIPE,stderr=sp.PIPE,timeout=timeout)
  return dict(code=r.returncode,out=r.stdout,err=r.stderr,ms=round(1000*(time.monotonic()-t)))
 except sp.TimeoutExpired:return dict(code=124,out='',err='harness timeout',ms=round(1000*(time.monotonic()-t)))
def parsed(r):
 try:return json.loads(r['out'])
 except:return {}
def strings(x):
 if isinstance(x,str):return [x]
 if isinstance(x,dict):return sum([strings(v) for v in x.values()],[])
 if isinstance(x,list):return sum([strings(v) for v in x],[])
 return []
class Fixture:
 def __init__(self,tag):
  self.tag=tag;self.d=P.Path(tempfile.mkdtemp(prefix='mixed-review-1038-'));self.root=self.d/'repo';self.root.mkdir();self.home=self.d/'home';self.home.mkdir(mode=0o700);self.calls=[];self.session=str(uuid.uuid4());self.gate=threading.Event();self.connections=0
  f=self
  class Handler(http.server.BaseHTTPRequestHandler):
   def do_GET(me):
    f.connections+=1;f.gate.wait(2700);me.send_response(200);me.end_headers();me.wfile.write(b'ok')
   def log_message(me,*a):pass
  self.server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=self.server.serve_forever,daemon=True).start()
  self.env={'PATH':os.environ['PATH'],'HOME':str(self.home),'XDG_CONFIG_HOME':str(self.home/'config'),'XDG_CACHE_HOME':str(self.home/'cache'),'XDG_RUNTIME_DIR':str(self.home),'TMPDIR':str(self.home),'SQUEAL_RUNNER_HOST':str(W/'plugins/claude-code/dist/cli/squeal.mjs'),'CI':'1','GIT_NO_REPLACE_OBJECTS':'1'}
  (self.home/'config/squeal').mkdir(parents=True);(self.home/'config/squeal/config.json').write_text(json.dumps({'capacity':{'hostSlots':1,'backgroundShare':1}}))
  (self.root/'node_modules').symlink_to(W/'node_modules',target_is_directory=True)
  (self.root/'v').mkdir();(self.root/'n').mkdir()
  self.write('.gitignore','node_modules/\n');self.write('package.json','{"type":"module"}')
  self.write('squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'interrupt':{'onRegression':False},'runner':{'tierSize':4,'backlogTierSize':200,'timeoutMs':2700000},'nodeTest':[{'name':'native','include':['n/*.test.mjs'],'env':{'GATE_PORT':str(self.server.server_address[1])}}]}))
  self.write('vitest.config.mjs',"export default {test:{include:['v/*.test.mjs'],maxWorkers:1,fileParallelism:false,testTimeout:10000}};")
  self.value(True,-1);self.write('n-input.mjs','export const value=1;\n')
  for i in range(12):self.write(f'v/t{i}.test.mjs',"import {test,expect} from 'vitest';import {value} from '../v-input.mjs';test('value',()=>expect(value).toBe(1));\n")
  self.git(['init','-q']);self.git(['add','.']);self.git(['-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'])
 def write(self,p,s):(self.root/p).write_text(s)
 def git(self,a):return cmd(['git']+a,self.root,self.env)
 def value(self,good,step):self.write('v-input.mjs',f'export const value={1 if good else 0}; // edit {step}\n')
 def cli(self,a,stdin=None,timeout=80):
  r=cmd([W/'bins'/self.tag]+a,self.root,self.env,stdin,timeout);self.calls.append(dict(args=a,**r));return r
 def hook(self,event):
  data={'cwd':str(self.root),'session_id':self.session,'hook_event_name':{'session-start':'SessionStart','post-tool-use':'PostToolUse','session-end':'SessionEnd'}[event],'tool_name':'Bash','tool_input':{'command':'review edit'},'tool_response':{'stdout':''}}
  return self.cli(['hook','codex',event],json.dumps(data),10)
 def status(self,part='v'):
  r=self.cli(['status',part,'--json'],timeout=8);x=parsed(r);sel=x.get('selection',{});return x,{f['path']:f for f in sel.get('testFiles',[])},r
 def matches(self,files,good):return len(files)==12 and all(f.get('state')=='current' and f.get('verdict')==('pass' if good else 'fail') for f in files.values())
 def logs(self):
  found={}
  for base in [self.home,self.root/'.git']:
   for p in base.rglob('*.log'):
    try:found[str(p.relative_to(self.d))]=p.read_text(errors='replace')
    except:pass
  return found
 def judge(self,step):
  p=self.d/f'plain-v-{step}.json';r=cmd(['node',W/'node_modules/vitest/vitest.mjs','run','--config','vitest.config.mjs','--reporter=json','--outputFile',p],self.root,self.env,timeout=40)
  data=json.loads(p.read_text()) if p.exists() else {};states={P.Path(x['name']).name:('pass' if x['status']=='passed' else 'fail') for x in data.get('testResults',[])};return states,r
 def begin(self):
  r=self.cli(['start']);self.hook('session-start');warm=self.cli(['status','--wait','60000','v','--json'])
  x,files,_=self.status();emit(type='warm',tag=self.tag,start=r,baseline=warm,files=files)
  if not self.matches(files,True):raise Exception('Vitest baseline failed')
  self.cli(['stop','--until-start']);
  for i in range(12):
   self.write(f'n/t{i}.test.mjs',"import {test} from 'node:test';import assert from 'node:assert/strict';import http from 'node:http';import {value} from '../n-input.mjs';test('value',async()=>{await new Promise((ok,no)=>{http.get('http://127.0.0.1:'+process.env.GATE_PORT,r=>{r.resume();r.on('end',ok)}).on('error',no)});assert.equal(value,1)});\n")
  self.git(['add','n']);self.git(['-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','background files'])
  self.cli(['start']);self.hook('session-start');time.sleep(.4)
  self.status('n');emit(type='background',tag=self.tag,connections=self.connections,ps=self.cli(['ps','--repo','--json']))
 def phase(self,step):
  good=step%2==1;self.value(good,step);started=time.monotonic();hooks=[self.hook('post-tool-use')];gone=False;before=None;recoveries=[];last={};files={};seen_gone=set()
  # Read-only snapshots first: never promote a blocked test to make the probe green.
  while time.monotonic()-started<(65 if self.tag=='head' else 12):
   last,files,raw=self.status()
   if self.matches(files,good):break
   state=last.get('daemon',{}).get('state');reason=last.get('selection',{}).get('reason')
   if state not in [None,'alive'] or reason=='no-daemon':
    gone=True;before=raw;key=json.dumps(last.get('daemon',{}),sort_keys=True)
    if key not in seen_gone and len(recoveries)<5:
     seen_gone.add(key);recovery=self.hook('post-tool-use');hooks.append(recovery);recoveries.append(recovery)
   time.sleep(.15)
  elapsed=round(1000*(time.monotonic()-started));plain,judge=self.judge(step)
  actual={P.Path(p).name:f.get('verdict') if f.get('state')=='current' else f.get('state') for p,f in files.items()};wrong={p:[v,plain.get(p)] for p,v in actual.items() if v in ['pass','fail'] and v!=plain.get(p)};unknown=12-sum(v in ['pass','fail'] for v in actual.values())
  for _ in range(3):hooks.append(self.hook('post-tool-use'));time.sleep(.05)
  text='\n'.join(('\n'.join(strings(parsed(h))) if parsed(h) else h['out'])+'\n'+h['err'] for h in hooks)
  rows=[line for line in text.splitlines() if re.search(r'\b(FAIL|PASS)\b.*v/t\d+\.test\.mjs',line)]
  result=dict(type='edit',tag=self.tag,step=step,good=good,ms=elapsed,engine_ended=gone,recovery_hooks=len(recoveries),right=self.matches(files,good),actual=actual,plain=plain,wrong=wrong,unknown=unknown,gate_connections=self.connections,notification_rows=rows,recovery_counts=[int(n) for n in re.findall(r'PASS\s+(\d+) checks recovered',text)],hooks=hooks,before_recovery=before,last_status=last,judge=judge)
  emit(**result);return result
 def end(self):
  self.gate.set();self.hook('post-tool-use');r=self.cli(['status','--wait','60000','n','--json']);x,files,_=self.status('n');plain=cmd(['node','--test','--test-concurrency=1']+sorted((self.root/'n').glob('*.test.mjs')),self.root,dict(self.env,GATE_PORT=str(self.server.server_address[1])),timeout=40);emit(type='native_final',tag=self.tag,right=self.matches(files,True),status=r,files=files,plain=plain,gate_connections=self.connections)
  # Once the delayed lane is free, check its own source failure and recovery too.
  for good in [False,True]:
   self.write('n-input.mjs',f'export const value={1 if good else 0}; // node transition {good}\n');hooks=[self.hook('post-tool-use')];started=time.monotonic()
   while time.monotonic()-started<40:
    last,files,_=self.status('n')
    if self.matches(files,good):break
    time.sleep(.15)
   plain=cmd(['node','--test','--test-concurrency=1']+sorted((self.root/'n').glob('*.test.mjs')),self.root,dict(self.env,GATE_PORT=str(self.server.server_address[1])),timeout=40)
   for _ in range(3):hooks.append(self.hook('post-tool-use'));time.sleep(.05)
   text='\n'.join('\n'.join(strings(parsed(h))) if parsed(h) else h['out'] for h in hooks)
   emit(type='native_edit',tag=self.tag,good=good,right=self.matches(files,good),files=files,plain=plain,ms=round(1000*(time.monotonic()-started)),hooks=hooks,notification_rows=[line for line in text.splitlines() if re.search(r'\b(FAIL|PASS)\b.*n/t\d+\.test\.mjs',line)],recovery_counts=[int(n) for n in re.findall(r'PASS\s+(\d+) checks recovered',text)])
 def close(self):
  self.gate.set();self.hook('session-end');self.cli(['stop','--until-start']);out=OUT/f'mixed-{self.tag}';out.mkdir(exist_ok=True);(out/'calls.json').write_text(json.dumps(self.calls,indent=2));(out/'logs.json').write_text(json.dumps(self.logs(),indent=2));self.server.shutdown()
def run(tag,count):
 f=Fixture(tag);results=[]
 try:
  f.begin()
  for step in range(count):
   try:results.append(f.phase(step))
   except Exception as e:emit(type='phase_error',tag=tag,step=step,error=repr(e),trace=traceback.format_exc())
  f.end();emit(type='mixed_summary',tag=tag,edits=len(results),expected=count,engine_ended=sum(x['engine_ended'] for x in results),right=sum(x['right'] for x in results),wrong=sum(len(x['wrong']) for x in results),unknown=sum(x['unknown'] for x in results),slow=[x['step'] for x in results if x['ms']>30000])
 finally:f.close()
if __name__=='__main__':
 count=int(sys.argv[1]) if len(sys.argv)>1 else 30
 for tag in ['base','head']:
  try:run(tag,count)
  except Exception as e:emit(type='fixture_error',tag=tag,error=repr(e),trace=traceback.format_exc())

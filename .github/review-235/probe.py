import os,sys,json,time,pathlib as P,tempfile,subprocess as sp,threading,uuid,traceback,re,shutil,concurrent.futures as cf,xml.etree.ElementTree as ET,sqlite3,signal
W=P.Path.cwd();OUT=W/'evidence/probes';OUT.mkdir(parents=True,exist_ok=True);LOCK=threading.Lock()
def emit(**x):
 with LOCK:print(json.dumps(x),flush=True)
def command(args,cwd=None,env=None,timeout=90,stdin=None):
 t=time.monotonic()
 try:
  r=sp.run(list(map(str,args)),cwd=cwd,env=env,text=True,input=stdin,stdout=sp.PIPE,stderr=sp.PIPE,timeout=timeout)
  return dict(code=r.returncode,out=r.stdout,err=r.stderr,ms=round(1000*(time.monotonic()-t)))
 except OSError as e:return dict(code=127,out='',err=str(e),ms=round(1000*(time.monotonic()-t)))
 except sp.TimeoutExpired:return dict(code=124,out='',err='harness deadline',ms=round(1000*(time.monotonic()-t)))
def data(r):
 try:return json.loads(r['out'])
 except:return {}
def strings(x):
 if isinstance(x,str):return [x]
 if isinstance(x,dict):return sum((strings(v) for v in x.values()),[])
 if isinstance(x,list):return sum((strings(v) for v in x),[])
 return []
def messages(hooks):
 text='\n'.join('\n'.join(strings(data(h))) if data(h) else h['out'] for h in hooks)
 return dict(failures=[l for l in text.splitlines() if re.match(r'^FAIL\s+',l)],recoveries=[int(n) for n in re.findall(r'PASS\s+(\d+) checks recovered',text)],individual_passes=[l for l in text.splitlines() if re.match(r'^PASS\s+[^\d]',l)],text=text)
def py_results(out):
 expected={}
 if out.exists():
  for t in ET.parse(out).iter('testcase'):
   m=re.match(r'test_value_(\d+)',t.get('name',''))
   if m:expected[f'p/test_t{m[1]}.py']='fail' if t.find('failure') is not None or t.find('error') is not None else 'pass'
 return expected
class Pair:
 def __init__(self,tag,runner='node',pair=True):
  self.tag=tag;self.runner=runner;self.d=P.Path(tempfile.mkdtemp(prefix='joint235-'));self.home=self.d/'home';self.home.mkdir(mode=0o700);self.roots=[self.d/'a'];self.roots[0].mkdir();self.sessions=[str(uuid.uuid4()),str(uuid.uuid4())];self.calls=[];self.env=dict(PATH=os.environ['PATH'],HOME=str(self.home),TMPDIR=str(self.home),XDG_CONFIG_HOME=str(self.home/'.config'),XDG_CACHE_HOME=str(self.home/'.cache'),XDG_DATA_HOME=str(self.home/'.local/share'),XDG_RUNTIME_DIR=str(self.home),PYTHONDONTWRITEBYTECODE='1',CI='1',GIT_NO_REPLACE_OBJECTS='1');self.switch(tag)
  self.py=W/'.review-venv/bin/python';self.cfg={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'complexity':{'enabled':False},'interrupt':{'onRegression':False},'runner':{'tierSize':4,'backlogTierSize':200,'timeoutMs':30000}}
  self.write(0,'.gitignore','node_modules/\n.control/\n__pycache__/\n.pytest_cache/\n');self.write(0,'package.json','{"type":"module"}');self.write(0,'vitest.config.mjs',"export default {test:{include:['v/*.test.mjs'],maxWorkers:1,fileParallelism:false}};")
  self.write(0,'pyproject.toml','[tool.pytest.ini_options]\npythonpath=["."]\n');self.write(0,'conftest.py','VALUE=1\n')
  self.write(0,'v-input.mjs',"export const value=1;\n")
  for n in range(3):self.write(0,f'extra{n}.txt','1\n')
  if runner=='node':self.cfg['nodeTest']=[{'name':'native','include':['n/*.test.mjs']}];self.write(0,'n-input.mjs','export const value=1;\n')
  elif runner in ['pytest','container']:
   py='/usr/local/bin/python3' if runner=='container' else str(self.py)
   self.cfg['pytest']=[{'name':'py','include':['p/test_*.py'],'python':py}];self.write(0,'p_input.py','value=1\n')
   if runner=='container':self.cfg['pytest'][0]['container']='api';self.cfg['containers']={'api':{'image':'joint235-python:local','keyMode':'image-id'}};self.write(0,'vitest.config.mjs','export default {test:{include:[]}};')
  elif runner=='jest':
   self.cfg['jest']=[{'name':'jest','include':['j/*.test.cjs'],'config':'jest.config.cjs'}];self.write(0,'vitest.config.mjs','export default {test:{include:[]}};');self.write(0,'j-input.cjs','exports.value=1;\n');self.write(0,'setup.cjs',"require('node:fs').readFileSync('setup-input.txt','utf8');\n");self.write(0,'setup-input.txt','1\n');self.write(0,'jest.config.cjs',"module.exports={testMatch:['<rootDir>/j/*.test.cjs'],maxWorkers:1,setupFiles:['<rootDir>/setup.cjs']};\n")
  for i in range(12):
   if runner not in ['container','jest']:self.write(0,f'v/t{i}.test.mjs',f"import {{test,expect}} from 'vitest';import {{value}} from '../v-input.mjs';test('value{i}',()=>expect(value).toBe(1));\n")
   if runner=='node':self.write(0,f'n/t{i}.test.mjs',f"import {{test}} from 'node:test';import assert from 'node:assert/strict';import {{value}} from '../n-input.mjs';test('value{i}',()=>assert.equal(value,1));\n")
   if runner in ['pytest','container']:self.write(0,f'p/test_t{i}.py',f'from p_input import value\ndef test_value_{i}():\n    assert value==1\n')
   if runner=='jest':self.write(0,f'j/t{i}.test.cjs',f"const {{value}}=require('../j-input.cjs');test('value{i}',()=>expect(value).toBe(1));\n")
  self.write(0,'squeal.config.json',json.dumps(self.cfg));self.git(0,'init','-q');self.git(0,'add','.');self.git(0,'-c','user.name=Review','-c','user.email=review@example.invalid','commit','-qm','fixture')
  if pair:self.git(0,'worktree','add','-q','--detach',str(self.d/'b'));self.roots.append(self.d/'b')
  for i,root in enumerate(self.roots):
   if runner!='container':(root/'node_modules').symlink_to(W/('jest-deps/node_modules' if runner=='jest' else 'node_modules'),target_is_directory=True)
   (root/'.control').mkdir(exist_ok=True)
 def switch(self,tag):self.tag=tag;self.env['SQUEAL_RUNNER_HOST']=str(W/'hosts'/tag/'cli/squeal.mjs')
 def write(self,i,p,text):
  p=self.roots[i]/p;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
 def git(self,i,*args):return command(['git',*args],self.roots[i],self.env)
 def cli(self,i,*args,stdin=None,timeout=80):
  r=command([W/'bins'/self.tag,*args],self.roots[i],self.env,timeout,stdin);self.calls.append(dict(side=i,args=args,**r));return r
 def hook(self,i,event='post-tool-use'):
  payload={'cwd':str(self.roots[i]),'session_id':self.sessions[i],'hook_event_name':{'session-start':'SessionStart','post-tool-use':'PostToolUse','session-end':'SessionEnd'}[event],'tool_name':'Edit','tool_input':{'file_path':str(self.roots[i]/'v-input.mjs')},'tool_response':{'ok':True}}
  return self.cli(i,'hook','codex',event,stdin=json.dumps(payload),timeout=15)
 def snapshot(self,i,path='.'):
  r=self.cli(i,'status',path,'--json',timeout=10);x=data(r);return x,{f['path']:f for f in x.get('selection',{}).get('testFiles',[])},r
 def pids(self):
  found=[]
  for p in P.Path('/proc').glob('[0-9]*/cmdline'):
   try:
    s=p.read_bytes().replace(b'\0',b' ').decode(errors='replace')
    if '--serve-live' in s and str(self.roots[0]) in s and str(W/'bins') in s:found.append(int(p.parent.name))
   except:pass
  return sorted(found)
 def boot(self):
  for i in range(len(self.roots)):
   self.cli(i,'start');self.hook(i,'session-start');r=self.cli(i,'status','--wait','60000','.','--json');emit(type='baseline',tag=self.tag,runner=self.runner,side=i,result=r,pids=self.pids())
 def edits(self,i,step,good):
  v=1 if good else 0;extra=step%3
  if self.runner not in ['container','jest']:self.write(i,'v-input.mjs',f"import fs from 'node:fs';fs.readFileSync('extra{extra}.txt','utf8');export const value={v}; // {step}\n")
  if self.runner=='node':self.write(i,'n-input.mjs',f"import fs from 'node:fs';fs.readFileSync('extra{extra}.txt','utf8');export const value={v}; // {step}\n")
  if self.runner in ['pytest','container']:self.write(i,'p_input.py',f"from pathlib import Path\nPath('extra{extra}.txt').read_text()\nvalue={v} # {step}\n")
  if self.runner=='jest':self.write(i,'j-input.cjs',f"require('node:fs').readFileSync('extra{extra}.txt','utf8');exports.value={v}; // {step}\n")
 def wait(self,i,good,count,limit=60,path='.'):
  start=time.monotonic();last={};files={}
  while time.monotonic()-start<limit:
   last,files,_=self.snapshot(i,path)
   if len(files)==count and all(x.get('state')=='current' and x.get('verdict')==('pass' if good else 'fail') for x in files.values()):return True,last,files,round(1000*(time.monotonic()-start))
   time.sleep(.15)
  return False,last,files,round(1000*(time.monotonic()-start))
 def judge(self,i,step,cid=None):
  root=self.roots[i];expected={};runs=[]
  if self.runner not in ['container','jest']:
   out=root/'.control'/f'v{step}.json';r=command(['node',W/'node_modules/vitest/vitest.mjs','run','--config','vitest.config.mjs','--reporter=json','--outputFile',out],root,self.env,45);runs.append(r)
   if out.exists():expected.update({f"v/{P.Path(x['name']).name}":'pass' if x['status']=='passed' else 'fail' for x in json.loads(out.read_text()).get('testResults',[])})
  if self.runner=='node':
   r=command(['node','--test','--test-concurrency=1','--test-reporter=tap',*sorted(root.glob('n/*.test.mjs'))],root,self.env,35);runs.append(r)
   for outcome,n in re.findall(r'^(not ok|ok) \d+ - value(\d+)\s*$',r['out'],re.M):expected[f'n/t{n}.test.mjs']='pass' if outcome=='ok' else 'fail'
  if self.runner in ['pytest','container']:
   out=root/'.control'/f'p{step}.xml';args=[str(self.py),'-m','pytest','-q','p',f'--junitxml={out}']
   if self.runner=='container' and not cid:
    live=command(['docker','ps','-q','--filter','ancestor=joint235-python:local'])['out'].splitlines();cid=live[0] if live else None
   if cid:args=['docker','exec','--workdir',str(root),'--env','PYTHONDONTWRITEBYTECODE=1',cid,'/usr/local/bin/python3','-m','pytest','-q','p',f'--junitxml={out}']
   r=command(args,root,self.env,45);runs.append(r)
   expected.update(py_results(out))
  if self.runner=='jest':
   out=root/'.control'/f'j{step}.json';r=command(['node',W/'jest-deps/node_modules/jest/bin/jest.js','--runInBand','--config','jest.config.cjs','--json','--outputFile',out],root,self.env,45);runs.append(r)
   if out.exists():expected.update({f"j/{P.Path(x['name']).name}":'pass' if x['status']=='passed' else 'fail' for x in json.loads(out.read_text()).get('testResults',[])})
  return expected,runs
 def phase(self,i,step,good,cid=None):
  self.edits(i,step,good);hooks=[self.hook(i)];count=24 if self.runner in ['node','pytest'] else 12;ok,last,files,ms=self.wait(i,good,count,limit=45 if self.tag=='head' else 16)
  expected,runs=self.judge(i,step,cid)
  for _ in range(3):hooks.append(self.hook(i));time.sleep(.06)
  actual={p:f.get('verdict') if f.get('state')=='current' else f.get('state') for p,f in files.items()};wrong={p:[v,expected.get(p)] for p,v in actual.items() if v in ['pass','fail'] and v!=expected.get(p)}
  row=dict(type='edit',tag=self.tag,runner=self.runner,side=i,step=step,good=good,right=ok,ms=ms,pids=self.pids(),actual=actual,plain=expected,plain_runs=runs,wrong=wrong,judge_count=len(expected),expected_count=count,messages=messages(hooks),daemon=last.get('daemon'),hooks=hooks);emit(**row);return row
 def stop(self):
  for i in range(len(self.roots)):self.hook(i,'session-end');self.cli(i,'stop','--until-start')
 def save(self,name):
  out=OUT/name;out.mkdir(parents=True,exist_ok=True);(out/'calls.json').write_text(json.dumps(self.calls));logs={}
  for p in self.d.rglob('*.log'):
   try:logs[str(p.relative_to(self.d))]=p.read_text(errors='replace')
   except:pass
  (out/'logs.json').write_text(json.dumps(logs))
  dbs={}
  for p in self.d.rglob('*.sqlite*'):
   if p.suffix in ['.sqlite','.sqlite3']:
    try:
     c=sqlite3.connect(f'file:{p}?mode=ro',uri=True);dbs[str(p.relative_to(self.d))]={'bytes':p.stat().st_size,'tables':{r[0]:c.execute('select count(*) from "'+r[0]+'"').fetchone()[0] for r in c.execute("select name from sqlite_master where type='table'")}};c.close()
    except:pass
  (out/'db-summary.json').write_text(json.dumps(dbs))
def mixed(tag,count):
 for runner in ['node','pytest']:
  f=Pair(tag,runner);results=[]
  try:
   f.boot();initial=f.pids()
   def side(i):
    res=[]
    for step in range(count):
     try:res.append(f.phase(i,step,step%2==1))
     except Exception as e:emit(type='phase_error',tag=tag,runner=runner,side=i,step=step,error=repr(e),trace=traceback.format_exc())
    return res
   with cf.ThreadPoolExecutor(2) as pool:
    futures=[pool.submit(side,i) for i in range(2)]
    for r in futures:results+=r.result()
   emit(type='mixed_summary',tag=tag,runner=runner,executed=len(results),expected=2*count,right=sum(x['right'] for x in results),wrong=sum(len(x['wrong']) for x in results),initial_pids=initial,final_pids=f.pids(),pid_changes=sum(x['pids']!=initial for x in results))
  finally:f.stop();f.save(f'mixed-{tag}-{runner}')
def container(tag):
 d=P.Path(tempfile.mkdtemp(prefix='joint235-image-'));(d/'Dockerfile').write_text('FROM python:3.12-slim\nRUN pip install --no-cache-dir pytest==8.4.2\n')
 emit(type='image',result=command(['docker','build','-t','joint235-python:local',d],timeout=300))
 f=Pair(tag,'container',False);count=0
 def cid():return command(['docker','ps','-q','--filter','ancestor=joint235-python:local'])['out'].strip().splitlines()[0] if command(['docker','ps','-q','--filter','ancestor=joint235-python:local'])['out'].strip() else None
 try:
  allow=f.cli(0,'setup','--allow-container','api',timeout=45);emit(type='allow',tag=tag,result=allow);f.boot();c=cid();emit(type='first_pass',tag=tag,cid=c,judge=f.judge(0,'first',c));count+=1
  for step in [0,1]:f.phase(0,step,step%2==1,cid());count+=1
  f.write(0,'conftest.py',"raise RuntimeError('review conftest failure')\n");hooks=[f.hook(0)];time.sleep(2);last,files,raw=f.snapshot(0);plain=f.judge(0,'conftest-bad',cid());emit(type='conftest_broken',tag=tag,files=files,status=raw,plain=plain,hooks=hooks);count+=1
  f.write(0,'conftest.py','VALUE=1 # repaired\n');f.hook(0);ok,last,files,ms=f.wait(0,True,12);emit(type='conftest_repaired',tag=tag,right=ok,files=files,ms=ms,plain=f.judge(0,'conftest-fixed',cid()));count+=1
  c=cid();stopped=command(['docker','stop','--time','1',c]);started=command(['docker','start',c]);emit(type='restart_container',tag=tag,cid=c,stop=stopped,start=started)
  f.phase(0,2,False,cid());count+=1;f.phase(0,3,True,cid());count+=1
  # Kill the fixture's own daemon while its container tests are held.
  for i in range(12):f.write(0,f'p/test_t{i}.py',f"from p_input import value\nfrom pathlib import Path\nimport time\ndef test_value_{i}():\n    while Path('.control/hold').exists(): time.sleep(.1)\n    assert value==1\n")
  f.write(0,'.control/hold','1');f.edits(0,4,False);f.hook(0);time.sleep(2);c=cid();before=command(['docker','top',c,'-eo','pid,args']);pids=f.pids();emit(type='before_kill',tag=tag,pids=pids,container=c,processes=before)
  for pid in pids:os.kill(pid,signal.SIGKILL)
  time.sleep(.3);(f.roots[0]/'.control/hold').unlink();f.hook(0);ok,last,files,ms=f.wait(0,False,12);emit(type='after_kill',tag=tag,right=ok,files=files,ms=ms,plain=f.judge(0,'kill',cid()),pids=f.pids());count+=1
  f.phase(0,5,True,cid());count+=1
 finally:
  f.stop();time.sleep(2);containers=command(['docker','ps','-a','--filter','ancestor=joint235-python:local','--format','{{.ID}} {{.Status}}']);scratch=[str(p.relative_to(f.d)) for p in f.d.rglob('docker-*') if p.is_dir()];emit(type='container_summary',tag=tag,executed=count,expected=9,containers=containers,scratch=scratch,pids=f.pids());f.save(f'container-{tag}')
def store():
 f=Pair('base','jest');total=0
 try:
  f.boot()
  for step in range(6):
   for i in range(2):f.phase(i,step,step%2==1);total+=1
  f.stop()
  for turn,tag in enumerate(['head','base']):
   f.switch(tag)
   # Read the prior store before any new edit, then alter code while stopped.
   for i in range(2):emit(type='saved_read',tag=tag,turn=turn,side=i,status=f.snapshot(i)[2])
   for i in range(2):f.edits(i,100+turn,False)
   f.boot()
   for i in range(2):
    ok,last,files,ms=f.wait(i,False,12);plain=f.judge(i,f'switch-{turn}');emit(type='changed_while_stopped',tag=tag,turn=turn,side=i,right=ok,files=files,plain=plain,ms=ms);total+=1
    f.write(i,'setup.cjs',"require('node:fs').readFileSync('setup-input.txt','utf8');throw new Error('review setup failure');\n");f.hook(i);time.sleep(2);last,files,raw=f.snapshot(i);plain=f.judge(i,f'setup-{turn}');emit(type='jest_setup_broken',tag=tag,turn=turn,side=i,files=files,plain=plain,status=raw);total+=1
    f.write(i,'setup.cjs',"require('node:fs').readFileSync('setup-input.txt','utf8');\n");f.phase(i,200+turn,True);total+=1
   f.stop()
  emit(type='store_summary',executed=total,expected=24,versions=['base','head','base'])
 finally:f.stop();f.save('used-store')
if __name__=='__main__':
 try:
  if sys.argv[1]=='mixed':mixed(sys.argv[2],int(sys.argv[3]))
  elif sys.argv[1]=='container':container(sys.argv[2])
  else:store()
 except Exception as e:emit(type='fixture_error',error=repr(e),trace=traceback.format_exc())

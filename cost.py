import os,sys,json,subprocess,shutil,tempfile,time,pathlib,sqlite3,statistics,traceback
P=pathlib.Path
BIN,HEAD,STABLE=map(P,sys.argv[1:]); TMP=P(os.environ['TMPDIR']); NODE=shutil.which('node')
COMMANDS={'head':[str(BIN/'head')],'base':[str(BIN/'base')],'stable':[NODE,'--disable-warning=ExperimentalWarning',str(STABLE/'plugins/claude-code/dist/cli/squeal.mjs')]}
PASS="import test from 'node:test';import {appendFileSync} from 'node:fs';test('works',()=>appendFileSync('./calls','x'));\n"
DEP="import 'example';\n"+PASS
CONFIG={'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}
def emit(**k): print(json.dumps(k),flush=True)
def write(root,name,text):
 p=root/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text if isinstance(text,str) else json.dumps(text))
def sh(cmd,cwd=None,env=None,timeout=60):
 try:
  r=subprocess.run(cmd,cwd=cwd,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=timeout);return r.returncode,r.stdout
 except subprocess.TimeoutExpired as e:return 124,str(e.stdout)
class Repo:
 def __init__(self,version,name,manifest=None,source=PASS):
  self.version=version;self.name=name;self.home=P(tempfile.mkdtemp(prefix='r-',dir=TMP));self.root=self.home/'repo';self.root.mkdir()
  self.env=dict(os.environ,HOME=str(self.home),TMPDIR=str(self.home),XDG_RUNTIME_DIR=str(self.home),SQUEAL_RUNNER_HOST=str(HEAD/'plugins/claude-code/dist/cli/squeal.mjs'))
  sh(['git','init','-q',str(self.root)],env=self.env)
  write(self.root,'.gitignore','node_modules\ncalls\n*.log\n')
  write(self.root,'squeal.config.json',CONFIG);write(self.root,'x.test.mjs',source)
  if manifest is not None:write(self.root,'package.json',manifest)
 def commit(self):
  sh(['git','add','.'],self.root,self.env);sh(['git','-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'],self.root,self.env)
 def cli(self,*args,timeout=25):
  code,out=sh(COMMANDS[self.version]+list(args),self.root,self.env,timeout)
  with (self.home/'commands.log').open('a') as f:f.write(json.dumps([args,code,out])+'\n')
  return code,out
 def install(self,where='',lock='node_modules/.package-lock.json'):
  d=self.root/where;write(d,lock,{'lockfileVersion':3,'packages':{}})
  write(d,'node_modules/example/package.json',{'name':'example','version':'1.0.0','main':'index.js'})
  write(d,'node_modules/example/index.js','module.exports=1;')
 def calls(self):return len((self.root/'calls').read_text()) if (self.root/'calls').exists() else 0
 def summary(self):
  code,out=self.cli('status','--json');
  try:j=json.loads(out)
  except:j={'parseError':out[:800]}
  return {'code':code,'awaitingInstall':j.get('awaitingInstall'), 'calls':self.calls(),'status':j}
 def run(self):
  self.commit();self.cli('start');code,out=self.cli('run','tests','--wait','4000',timeout=12)
  return {'code':code,'calls':self.calls(),'output':out[-2500:],'status':self.summary()}
 def close(self):
  self.cli('stop','--until-start',timeout=12)
  # Only processes started in this isolated home, never shared installations.
  for p in (self.root/'.git/squeal').glob('*pid*'):pass
  shutil.rmtree(self.home,ignore_errors=True)
f=sys.modules[__name__];OUT=P(os.environ["RUNNER_TEMP"])
def wait(pred,seconds=15):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  if pred():return True
  time.sleep(.01)
 return False
def processes(r):
 code,out=f.sh(['ps','-ax','-o','pid=,ppid=,time=,command='])
 found=[]
 for line in out.splitlines():
  cols=line.strip().split(None,3)
  if len(cols)==4 and str(r.home) in cols[3]:
   found.append(int(cols[0]))
 return found
def cpu(pids):
 total=0
 for pid in pids:
  try:
   if sys.platform=='linux':
    s=(P('/proc')/str(pid)/'stat').read_text().rsplit(')',1)[1].split();total+=(int(s[11])+int(s[12]))/os.sysconf('SC_CLK_TCK')
   else:
    code,out=f.sh(['ps','-p',str(pid),'-o','time=']);parts=out.strip().replace('-',':').split(':');total+=sum(float(p)*60**i for i,p in enumerate(reversed(parts)))
  except:pass
 return total
def trace(pids,name):
 if sys.platform!='linux' or not pids:return None
 path=OUT/(name+'.trace')
 cmd=['sudo','strace','-qq','-f','-c','-e','trace=%file','-o',str(path)]
 for pid in pids:cmd+=['-p',str(pid)]
 try:return subprocess.Popen(cmd,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
 except:return None
def trace_end(proc):
 if proc:
  subprocess.run(['sudo','kill','-INT',str(proc.pid)],check=False);proc.wait(timeout=10)
import struct

def stats(r,pids):
 names=json.loads((OUT/(r.version+'.names')).read_text())
 paths=[OUT/f'{r.version}-{p}.counts' for p in pids]; paths=[p for p in paths if p.exists()]
 assert len(paths)==1,(pids,paths,list(OUT.glob('*.counts')))
 return dict(zip(names,struct.unpack('<64Q',paths[0].read_bytes().ljust(512,b'\0'))))
def sample(g):return [(cpu(pids),r.calls(),stats(r,pids)) for r,pids,times in g]
def diff(g,a,b,phase):
 for (r,ps,ts),(c,n,counts),(cc,nn,end) in zip(g,a,b):
  print('PHASE',phase,r.version,round(cc-c,3),nn-n,{k:v-counts[k] for k,v in end.items() if v!=counts[k]},flush=True)
def check(r):
 code,out=r.cli('status','--wait','30000','x.test.mjs',timeout=40)
 print('STATUS',r.version,code,out[-550:]);assert code==0 and 'each with a current result' in out and r.calls()==21

def series(pair,trace_tail=False):
 group=[]
 try:
  for version in (['head','base'] if (pair + int(os.environ.get('REVERSE',0)))%2==0 else ['base','head']):
   r=Repo(version,'cost',{'dependencies':{'example':'1'}});r.install();conf=dict(CONFIG);conf['baseline']={'onStart':'lookup-only'};write(r.root,'squeal.config.json',conf)
   write(r.root,'x.test.mjs',"import './source.mjs';\n"+PASS);write(r.root,'source.mjs','export const value=0;\n')
   for i in range(2999):write(r.root,f't{i:04}.test.mjs',"import test from 'node:test';test('t',()=>{});\n")
   for i in range(5000):write(r.root,f'node_modules/filler{i:04}/package.json',{'name':f'filler{i:04}','version':'1.0.0'})
   r.commit();print('START',version,r.cli('start'));initial=r.cli('run','tests','x.test.mjs','--wait','30000',timeout=40);pids=processes(r);group.append((r,pids,[]));print('INITIAL',version,initial,pids);assert initial[0]==0
  time.sleep(3); start_counts=sample(group);print('AT START',start_counts)
  for i in range(20):
   for r,pids,times in (group if i%2==0 else list(reversed(group))):
    acks=stats(r,pids)['run_accept_results'];n=r.calls();c=cpu(pids);start=time.monotonic();write(r.root,'source.mjs',f'export const value={i+1};\n');assert wait(lambda:r.calls()>n,30);body=time.monotonic()-start
    if not trace_tail:
     assert wait(lambda:stats(r,pids)['run_accept_results']>acks,30)
    elapsed=time.monotonic()-start;times.append((elapsed,body,elapsed-body,cpu(pids)-c));print('EDIT',pair,i,r.version,*times[-1]);
    time.sleep(.5)
  end=sample(group);diff(group,start_counts,end,'edits')
  if trace_tail:
   traces=[trace(ps,r.version+'-tail') for r,ps,ts in group];time.sleep(20)
   for (r,ps,ts),t in zip(group,traces):
    trace_end(t);print('TRACE',r.version,(OUT/(r.version+'-tail.trace')).read_text())
  diff(group,end,sample(group),'prebarrier')
  for r,ps,ts in group:check(r)
  # Already current, no new runs or observations or busy process for at least 3s. Count idle planner calls separately.
  for _ in range(20):
   before=sample(group);time.sleep(3);quiet=sample(group)
   if all(cc-c<.18 and n==nn and all(counts[k]==v for k,v in after.items() if k not in ('drive_step_with_load','quiet_plan','plan_uncached')) for (c,n,counts),(cc,nn,after) in zip(before,quiet)):break
   diff(group,before,quiet,'await')
  else:raise Exception('not quiet')
  diff(group,end,quiet,'tail');diff(group,before,quiet,'last3s')
  start=time.monotonic();time.sleep(60);after=sample(group);print('IDLE DURATION',time.monotonic()-start);diff(group,quiet,after,'idle')
  for (r,ps,ts),(c,n,_),(cc,nn,_) in zip(group,quiet,after):
   print('PAIR',pair,r.version,'result body tail cpu idle runs',*[round(statistics.median(t),4) for t in zip(*ts)],round(cc-c,3),nn-n);assert n==nn and cpu(ps)>=c
 finally:
  for r,pids,times in group:r.close()
for p in range(int(os.environ['PAIRS'])):series(p,os.environ.get('TRACE')=='1')

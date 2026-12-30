import sys,os,importlib.util,time,json,subprocess,shutil,statistics,sqlite3,signal,traceback
from pathlib import Path as P
spec=importlib.util.spec_from_file_location('fixture',P(__file__).with_name('probe.py'));f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
OUT=P(os.environ['RUNNER_TEMP'])/'extended';OUT.mkdir(exist_ok=True)
def emit(**k):f.emit(**k)
def wait(pred,seconds=15):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  if pred():return True
  time.sleep(.025)
 return False
def rows(r):
 try:
  p=r.root/'.git/squeal/store.sqlite'
  if not p.exists():return []
  with sqlite3.connect('file:'+str(p)+'?mode=ro',uri=True) as db:return db.execute('select outcome,count(*) from results group by outcome').fetchall()
 except Exception:return []
def dynamic():
 for version in f.COMMANDS:
  for scenario in ['flight-remove','wait-install','expired-wait','branch-switch','cache','saved-store']:
   r=f.Repo(version,scenario,{'dependencies':{'example':'1'}},f.DEP)
   try:
    if scenario in ['wait-install','expired-wait']:
     conf=dict(f.CONFIG);conf['checks']=[{'name':'suite','runner':'nodeTest','tests':['**/*.test.mjs'],'at':'manual'}];conf['baseline']={'onStart':'lookup-only'}
     f.write(r.root,'squeal.config.json',conf);r.commit();r.cli('start')
     args=f.COMMANDS[version]+['run','suite','--wait',('15000' if scenario=='wait-install' else '1500')]
     proc=subprocess.Popen(args,cwd=r.root,env=r.env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
     time.sleep(2.5)
     r.install();out=proc.communicate(timeout=20)[0]
     wait(lambda:r.calls()>0,3);time.sleep(2)
     emit(kind='dynamic',scenario=scenario,version=version,code=proc.returncode,calls=r.calls(),output=out,status=r.summary())
    elif scenario=='flight-remove':
     source="import test from 'node:test';import {appendFileSync,existsSync} from 'node:fs';test('read',async()=>{appendFileSync('./started','x');while(!existsSync('./go'))await new Promise(r=>setTimeout(r,10));await import('example');appendFileSync('./calls','x');});"
     f.write(r.root,'x.test.mjs',source);f.write(r.root,'.gitignore','node_modules\ncalls\nstarted\ngo\n');r.install();r.commit();r.cli('start')
     started=wait(lambda:(r.root/'started').exists());(r.root/'node_modules').rename(r.home/'gone');f.write(r.root,'go','')
     time.sleep(2);missingRows=rows(r);missing=r.summary();(r.home/'gone').rename(r.root/'node_modules')
     resumed=wait(lambda:r.calls()>0);time.sleep(1)
     emit(kind='dynamic',scenario=scenario,version=version,started=started,missingRows=missingRows,missing=missing,resumed=resumed,after=r.summary())
    elif scenario=='branch-switch':
     r.install();first=r.run();f.write(r.root,'package.json',{'dependencies':{'example':'2','other':'1'}})
     f.write(r.root,'x.test.mjs',f.DEP+'\n// branch with other dependencies\n')
     switched=r.cli('status','--wait','5000','x.test.mjs');emit(kind='dynamic',scenario=scenario,version=version,first=first,switched=switched,status=r.summary())
    elif scenario=='cache':
     r.install();first=r.run();n=r.calls()
     for cache in ['.vite','.cache','.vitest']:f.write(r.root,'node_modules/'+cache+'/cache','x')
     time.sleep(3);emit(kind='dynamic',scenario=scenario,version=version,first=first,callsBefore=n,callsAfter=r.calls(),status=r.summary())
    else:
     r.install();first=r.run();n=r.calls();r.cli('stop','--until-start');old=r.version;r.version='head';r.cli('start');time.sleep(2)
     emit(kind='dynamic',scenario=scenario,version=version,first=first,callsBefore=n,callsAfter=r.calls(),status=r.summary());r.version=old
   except:emit(kind='error',scenario=scenario,version=version,error=traceback.format_exc())
   finally:r.close()
def actual_extra():
 for name in ['pnpm-hoisted-real','pnpm-global-real','npm-optional-real','yarn-pnp-real','bun-real']:
  for v in f.COMMANDS:
   r=f.Repo(v,name,{'name':'fixture','private':True,'dependencies':{'example':'file:./vendor/example'}})
   try:
    f.write(r.root,'vendor/example/package.json',{'name':'example','version':'1.0.0','main':'index.js'});f.write(r.root,'vendor/example/index.js','module.exports=1;')
    if name.startswith('pnpm'):
     f.write(r.root,'.npmrc','node-linker=hoisted\n' if 'hoisted' in name else 'enable-global-virtual-store=true\n');cmd=['pnpm','install','--ignore-scripts']
    elif name.startswith('npm'):
     f.write(r.root,'package.json',{'optionalDependencies':{'example':'file:./vendor/example'}});f.write(r.root,'vendor/example/package.json',{'name':'example','version':'1.0.0','os':['!linux','!darwin']});cmd=['npm','install','--ignore-scripts']
    elif name.startswith('yarn'):
     # pnpm exec tool installed outside the fixture; real install state and loader.
     cmd=[shutil.which('yarn') or 'yarn','install'];f.write(r.root,'.yarnrc.yml','enableTelemetry: false\nenableGlobalCache: false\nenableImmutableInstalls: false\n')
    else:cmd=['bun','install','--ignore-scripts']
    code,out=f.sh(cmd,r.root,r.env,90);ans=r.run();emit(kind='actual-extra',layout=name,version=v,installCode=code,installLog=out[-1000:],files=sorted(str(p.relative_to(r.root)) for p in r.root.rglob('*') if p.is_file() and ('lock' in p.name or p.name.startswith('.modules'))),**ans)
   except:emit(kind='error',layout=name,version=v,error=traceback.format_exc())
   finally:r.close()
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
def cost():
 for count in [1000,3000]:
  group=[]
  try:
   for version in f.COMMANDS:
    r=f.Repo(version,'cost',{'dependencies':{'example':'1'}});r.install();conf=dict(f.CONFIG);conf['baseline']={'onStart':'lookup-only'};f.write(r.root,'squeal.config.json',conf)
    f.write(r.root,'x.test.mjs',"import './source.mjs';\n"+f.PASS);f.write(r.root,'source.mjs','export const value=0;\n')
    for i in range(count-1):f.write(r.root,f't{i:04}.test.mjs',"import test from 'node:test';test('t',()=>{});\n")
    for i in range(5000):f.write(r.root,f'node_modules/filler{i:04}/package.json',{'name':f'filler{i:04}','version':'1.0.0'})
    r.commit();r.cli('start');initial=r.cli('run','tests','x.test.mjs','--wait','30000',timeout=40);pids=processes(r);group.append((r,pids,[]))
    emit(kind='cost-start',count=count,version=version,initial=initial,pids=pids)
   for i in range(20):
    for r,pids,times in (group if i%2==0 else list(reversed(group))):
     before=r.calls();c=cpu(pids);start=time.monotonic();f.write(r.root,'source.mjs',f'export const value={i+1};\n');finished=wait(lambda:r.calls()>before,30);elapsed=time.monotonic()-start
     times.append((elapsed,cpu(pids)-c,finished));emit(kind='edit',count=count,version=r.version,pair=i,seconds=elapsed,cpuSeconds=times[-1][1],ran=finished)
   traces=[trace(pids,f'{count}-{r.version}-idle') for r,pids,times in group];before=[cpu(pids) for r,pids,times in group];runs=[r.calls() for r,pids,times in group];time.sleep(60)
   for (r,pids,times),t,c,n in zip(group,traces,before,runs):
    trace_end(t);emit(kind='cost',count=count,version=r.version,editMedianSeconds=statistics.median(x[0] for x in times),editMedianCpu=statistics.median(x[1] for x in times),idleCpuSeconds=cpu(pids)-c,idleExtraRuns=r.calls()-n,successfulEdits=sum(x[2] for x in times))
  except:emit(kind='error',scenario='cost',count=count,error=traceback.format_exc())
  finally:
   for r,pids,times in group:r.close()
def runners():
 for runner in ['vitest','jest','pytest']:
  for v in f.COMMANDS:
   r=f.Repo(v,'runner-'+runner,{'dependencies':{'example':'1'}})
   try:
    conf={'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}
    if runner=='vitest':
     f.write(r.root,'vitest.config.mjs',"export default {test:{include:['x.test.mjs']}};")
     f.write(r.root,'x.test.mjs',"import {test} from 'vitest';import {appendFileSync} from 'node:fs';test('works',()=>appendFileSync('./calls','x'));\n")
    elif runner=='jest':
     (r.root/'x.test.mjs').unlink();conf['jest']=[{'name':'app','config':'jest.config.cjs'}]
     f.write(r.root,'jest.config.cjs',"module.exports={testMatch:['**/x.test.cjs'],maxWorkers:1};")
     f.write(r.root,'x.test.cjs',"test('works',()=>require('node:fs').appendFileSync('./calls','x'));\n")
    else:
     (r.root/'x.test.mjs').unlink();conf['pytest']=[{'name':'app','include':['test_*.py'],'python':str(P(os.environ['RUNNER_TEMP'])/'tools/py/bin/python')}]
     f.write(r.root,'test_ok.py',"def test_ok():\n    with open('calls','a') as f: f.write('x')\n")
    f.write(r.root,'squeal.config.json',conf);r.commit();r.cli('start');time.sleep(2);before=r.calls();status=r.summary()
    r.install()
    if runner in ['vitest','jest']:
     package=f.HEAD/'node_modules/vitest' if runner=='vitest' else P(os.environ['RUNNER_TEMP'])/'tools/node_modules/jest'
     os.symlink(package,r.root/'node_modules'/runner)
    settled=wait(lambda:r.calls()>0,25);time.sleep(2)
    emit(kind='runner',runner=runner,version=v,beforeInstall=before,missing=status,settled=settled,afterInstall=r.calls(),status=r.summary())
   except:emit(kind='error',scenario='runner-'+runner,version=v,error=traceback.format_exc())
   finally:r.close()
if __name__=='__main__':
 emit(kind='identity',platform=sys.platform,node=f.sh([f.NODE,'--version']))
 runners();dynamic();actual_extra();cost()

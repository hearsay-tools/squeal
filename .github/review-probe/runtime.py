import os,sys,pathlib,tempfile,subprocess,json,time,shutil,traceback,random,sqlite3,statistics,threading
P=pathlib.Path; OUT=P(sys.argv[1]); REPO=P(sys.argv[2]); NODE=shutil.which('node'); VT=str(REPO/'node_modules/vitest/vitest.mjs'); rows=[]; errors=[]
def sh(cmd,cwd,env,check=True,timeout=60):
 p=subprocess.run(list(map(str,cmd)),cwd=cwd,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
 if check and p.returncode:raise RuntimeError(f'{cmd} => {p.returncode}\n{p.stdout}\n{p.stderr}')
 return p
def write(cwd,path,data):
 p=cwd/path;p.parent.mkdir(parents=True,exist_ok=True);q=p.with_name(p.name+'.new');q.write_text(data);q.replace(p)
def git(cwd,env,*args):return sh(['git',*args],cwd,env).stdout.strip()
def commit(cwd,env):
 git(cwd,env,'add','.');git(cwd,env,'-c','user.name=Review','-c','user.email=review@example.invalid','commit','--allow-empty','-qm','fixture')
def command(label):return [NODE,str(OUT/'stable/dist/cli/squeal.mjs')] if label=='stable' else [str(OUT/label/'squeal')]
class Fixture:
 def __init__(self,label,runner='vitest'):
  self.td=tempfile.TemporaryDirectory(prefix='r-',dir=os.environ['TMPDIR']);self.t=P(self.td.name).resolve();self.cwd=self.t/'r';self.cwd.mkdir();self.label=label;self.runner=runner;self.opened=[self.cwd]
  self.env={'PATH':os.environ['PATH'],'HOME':str(self.t),'TMPDIR':str(self.t),'XDG_RUNTIME_DIR':str(self.t),'GIT_NO_REPLACE_OBJECTS':'1','CI':'true','SQUEAL_RUNNER_HOST':str(OUT/label/'dist/cli/squeal.mjs')}
  git(self.cwd,self.env,'init','-q');write(self.cwd,'.gitignore','node_modules/\n');write(self.cwd,'package.json','{"type":"module"}')
  self.modules(self.cwd)
 def modules(self,cwd):
  (cwd/'node_modules').mkdir(exist_ok=True)
  for name in ['vitest','@vitest']:
   p=cwd/'node_modules'/name
   if not p.exists():p.symlink_to(REPO/'node_modules'/name,target_is_directory=True)
 def call(self,*args,check=False):return sh(command(self.label)+list(args),self.cwd,self.env,check)
 def config(self,paths=['data.json'],created=False,tests=['**/a.test.mjs'],project=None):
  project=('app' if self.runner=='node' else '') if project is None else project
  c={'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'complexity':{'enabled':False},'observe':{'runtimeInputs':True},'checks':[{'name':'browser','runner':{'vitest':'vitest','node':'nodeTest','pytest':'pytest'}[self.runner],'at':'manual'}],'runtimeFiles':([] if paths is None else [{'project':project,'tests':tests,'paths':paths,'createdByRun':created}])}
  if self.runner=='node':c['nodeTest']=[{'name':'app','include':['**/*.test.mjs']}]
  if self.runner=='pytest':c['pytest']=[{'name':'app','include':['test_*.py'],'python':str(OUT/'venv/bin/python')}]
  write(self.cwd,'squeal.config.json',json.dumps(c))
 def test(self,body='',path='a.test.mjs',imports=''):
  frm='node:test' if self.runner=='node' else 'vitest'
  write(self.cwd,path,f"import {{test}} from '{frm}'; import fs from 'node:fs'; {imports}\ntest('works',async()=>{{fs.appendFileSync('../runs','x'); {body}}});")
 def setup(self):commit(self.cwd,self.env);self.call('start',check=True)
 def run(self,path='a.test.mjs'):return self.call('run','browser',path,'--wait','15000')
 def count(self):return len((self.t/'runs').read_text()) if (self.t/'runs').exists() else 0
 def oracle(self,path):
  clean=self.t/'o'
  if clean.exists():shutil.rmtree(clean)
  shutil.copytree(self.cwd,clean,ignore=shutil.ignore_patterns('.git','node_modules','.squeal'))
  self.modules(clean)
  if self.runner=='node':cmd=[NODE,'--test',path]
  elif self.runner=='pytest':cmd=[str(OUT/'venv/bin/python'),'-m','pytest','-q',path]
  else:cmd=[NODE,VT,'run',path,'--maxWorkers=1']
  return sh(cmd,clean,self.env,False).returncode
 def close(self):
  for cwd in self.opened:
   if cwd.exists():sh(command(self.label)+['stop','--until-start'],cwd,self.env,False)
  self.td.cleanup()
def record(row):rows.append(row);print(json.dumps(row),flush=True)
def catch(name,fn):
 try:fn()
 except Exception as e:errors.append({'case':name,'error':str(e),'trace':traceback.format_exc()});print(traceback.format_exc(),flush=True)

WRITE="fs.writeFileSync('data.json',String(Date.now()));fs.readFileSync('data.json');"
def neighbour(label,kind,runner='vitest'):
 f=Fixture(label,runner)
 try:
  created=kind in ['absent','unmade'];paths=['dep.mjs'] if kind in ['import','helper'] else ['data.json']
  if kind=='unnamed':paths=['other.json']
  if kind=='mixed':paths=['data.json']
  if kind=='folder':tests=['unit/*.test.mjs'];path='unit/a.test.mjs'
  else:tests=['**/a.test.mjs'];path='a.test.mjs'
  f.config(paths,created,tests)
  write(f.cwd,'vitest.config.mjs',"export default {test:{include:['**/*.test.mjs'],maxWorkers:1}};")
  write(f.cwd,'dep.mjs','export const value=true;');write(f.cwd,'helper.mjs',"export {value} from './dep.mjs';")
  if not created:write(f.cwd,'data.json','0')
  body=WRITE;imports=''
  if kind in ['import','helper']:
   imports=f"import {{value}} from './{'helper' if kind=='helper' else 'dep'}.mjs';";body="if(!value)throw Error('wrong');"
  if kind=='unmade':body=''
  if kind=='mixed':write(f.cwd,'plain.txt','0');body+= "fs.writeFileSync('plain.txt',String(Date.now()));fs.readFileSync('plain.txt');"
  f.test(body,path,imports);f.setup();p=f.run(path);count=f.count();text=f.call('status','--full').stdout
  result={'label':label,'kind':kind,'runner':runner,'exit':p.returncode,'runs':count,'text':text,'runText':p.stdout,'oracle':f.oracle(path)}
  if label=='head':
   expected=(3 if kind in ['unnamed','mixed'] else 1);code=(3 if kind in ['unnamed','mixed','unmade'] else 0)
   assert (count,p.returncode)==(expected,code),result
   if kind in ['import','helper']:
    assert 'Runtime file conflict: dep.mjs' in text,result
    write(f.cwd,'dep.mjs','export const value=false;');q=f.run(path);assert q.returncode==1,(result,q.stdout,q.stderr)
   elif kind not in ['unnamed','mixed','unmade']:
    write(f.cwd,'data.json','123');q=f.run(path);assert q.returncode==0,(result,q.stdout,q.stderr)
  record(result)
 finally:f.close()

def random_series(label,seed,steps=100):
 f=Fixture(label);rnd=random.Random(seed);passes=0;bad=[];events=[]
 try:
  write(f.cwd,'vitest.config.mjs',"export default {test:{maxWorkers:1,projects:[{test:{name:'left',include:['a.test.mjs']}},{test:{name:'right',include:['b.test.mjs']}}]}};")
  mode=0
  def policy():
   paths=[['shared.txt','tick.txt'],['tick.txt'],['shared.txt','tick.txt','new.txt'],None][mode%4]
   f.config(paths,mode>=4,project='left')
  policy();write(f.cwd,'strict.txt','OK');write(f.cwd,'shared.txt','OK');write(f.cwd,'tick.txt','0');write(f.cwd,'new.txt','new');write(f.cwd,'mode.json','false')
  f.test("const x=fs.readFileSync('strict.txt','utf8');try{fs.readFileSync('shared.txt')}catch{};fs.writeFileSync('tick.txt',String(Date.now()));fs.readFileSync('tick.txt');if(JSON.parse(fs.readFileSync('mode.json','utf8'))){fs.writeFileSync('../ready','1');await new Promise(r=>setTimeout(r,350));}if(x!=='OK')throw Error('strict');")
  f.test("if(fs.readFileSync('shared.txt','utf8')!=='OK')throw Error('shared');",'b.test.mjs')
  f.setup();hook(f,'session-start') if label=='head' else None;origin=git(f.cwd,f.env,'branch','--show-current')
  for step in range(steps):
   action=rnd.choice(['strict','shared','new','rename','delete','policy','during','steady'])
   path='a.test.mjs' if rnd.randrange(2)==0 else 'b.test.mjs'
   if step==31:
    f.call('stop','--until-start');f.call('start',check=True);action='restart'
   elif step==52:
    commit(f.cwd,f.env);git(f.cwd,f.env,'switch','-qc',f'other-{seed}');write(f.cwd,'strict.txt','BAD');commit(f.cwd,f.env);git(f.cwd,f.env,'switch','-q',origin);action='branch-switch'
   elif step==73:
    commit(f.cwd,f.env);peer=f.t/'w';git(f.cwd,f.env,'worktree','add','-q','--detach',str(peer));f.modules(peer);f.cwd=peer;f.opened.append(peer);f.call('start',check=True);action='second-worktree'
   elif action in ['strict','shared']:write(f.cwd,action+'.txt','OK' if rnd.randrange(2)==0 else 'BAD')
   elif action=='new':write(f.cwd,'new.txt',str(step))
   elif action=='rename':
    p=f.cwd/'shared.txt';q=f.cwd/'shared.old'
    if p.exists():p.replace(q)
    else:write(f.cwd,'shared.txt','OK')
   elif action=='delete':
    p=f.cwd/rnd.choice(['shared.txt','tick.txt','new.txt']);p.unlink(missing_ok=True)
   elif action=='policy':mode=rnd.randrange(8);policy()
   if action=='during':
    path='a.test.mjs';write(f.cwd,'strict.txt','OK');write(f.cwd,'mode.json','true');ready=f.t/'ready';ready.unlink(missing_ok=True)
    p=subprocess.Popen(command(label)+['run','browser',path,'--wait','15000'],cwd=f.cwd,env=f.env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    deadline=time.monotonic()+8
    while not ready.exists() and p.poll() is None and time.monotonic()<deadline:time.sleep(.02)
    changed=ready.exists()
    if changed:write(f.cwd,'strict.txt','BAD')
    out,err=p.communicate(timeout=30);code=p.returncode
   else:
    p=f.run(path);code=p.returncode;out=p.stdout;err=p.stderr;changed=None
   oracle=f.oracle(path)
   if code==0:
    passes+=1
    if oracle:bad.append({'step':step,'action':action,'path':path,'output':out,'oracle':oracle})
   events.append({'step':step,'action':action,'path':path,'code':code,'changedDuring':changed,'oracle':oracle,'output':out,'error':err,'policy':json.loads((f.cwd/'squeal.config.json').read_text())['runtimeFiles'],'strict':(f.cwd/'strict.txt').read_text(),'shared':((f.cwd/'shared.txt').read_text() if (f.cwd/'shared.txt').exists() else None)})
   if label=='head' and step==steps-1:
    proof={'delivery':label,'seed':seed,'step':step,'code':code,'run':out,'status':f.call('status','--full').stdout,'hook':hook(f,'post-tool-use'),'strict':(f.cwd/'strict.txt').read_text(),'tickPresent':(f.cwd/'tick.txt').exists(),'policy':json.loads((f.cwd/'squeal.config.json').read_text())['runtimeFiles']}
    time.sleep(180);proof['laterStatus']=f.call('status','--full').stdout;proof['laterHook']=hook(f,'post-tool-use');write(f.cwd,'strict.txt','BAD next');time.sleep(3);proof['editedStatus']=f.call('status','--full').stdout;proof['editedHook']=hook(f,'post-tool-use');q=f.run();proof['explicitAfterEdit']={'code':q.returncode,'text':q.stdout};proof['finalHook']=hook(f,'post-tool-use');record(proof)
   if step%20==0:print(json.dumps({'progress':label,'seed':seed,'step':step,'passes':passes}),flush=True)
   if code not in [0,1,3]:print(json.dumps({'refusal':label,'step':step,'code':code,'stdout':out,'stderr':err}),flush=True)
  record({'random':label,'seed':seed,'steps':steps,'passesCompared':passes,'wrongPasses':bad,'events':events})
  if label=='head':assert not bad,('WRONG PASS',bad)
 finally:f.close()

def compatibility(producer):
 f=Fixture(producer,'node')
 try:
  f.config(None);f.test('');f.setup();p=f.run();assert p.returncode==0,(p.stdout,p.stderr)
  f.call('stop','--until-start');db=f.cwd/'.git/squeal/store.sqlite'
  def facts():
   with sqlite3.connect(db) as c:return c.execute('PRAGMA user_version').fetchone()[0],[(n,sql) for n,sql in c.execute("SELECT name,sql FROM sqlite_master WHERE type='table' ORDER BY name")],c.execute('SELECT count(*) FROM results').fetchone()[0]
  before=facts();f.label='head';f.env['SQUEAL_RUNNER_HOST']=str(OUT/'head/dist/cli/squeal.mjs');p=f.call('status','--json');after=facts();assert before==after,(before,after)
  record({'storeProducer':producer,'headStatusExit':p.returncode,'schemaAndResultsUnchanged':True})
 finally:f.close()

if os.environ.get('PART','').startswith('cost'):
 def cpu(f):
  p=sh(['ps','-eo','pid,ppid,time,args'],f.cwd,f.env)
  total=0
  for l in p.stdout.splitlines()[1:]:
   parts=l.split(None,3)
   if len(parts)<4 or str(f.t) not in parts[3]:continue
   tm=parts[2].split(':');total+=sum(float(v)*60**i for i,v in enumerate(reversed(tm)))
  return total
 for rules in [0,20]:
  samples={'base':[],'head':[]}
  for pair in range(5):
   for label in (['base','head'] if pair%2==0 else ['head','base']):
    f=Fixture(label)
    try:
     write(f.cwd,'vitest.config.mjs',"export default {test:{maxWorkers:1,include:['tests/*.test.mjs']}};")
     f.config(None)
     if rules:
      c=json.loads((f.cwd/'squeal.config.json').read_text());c['runtimeFiles']=[{'project':'','tests':[f'tests/t{i}*.test.mjs'],'paths':[f'data{i}.txt']} for i in range(20)];write(f.cwd,'squeal.config.json',json.dumps(c))
      for i in range(20):write(f.cwd,f'data{i}.txt','0')
     for i in range(3000):write(f.cwd,f'tests/t{i}.test.mjs',"import {test} from 'vitest';test('works',()=>{});")
     f.setup();p=f.call('status','--json');time.sleep(2)
     start=time.monotonic();write(f.cwd,'tests/t111.test.mjs',"import {test} from 'vitest';test('changed',()=>{});");p=f.call('status','--json','tests/t111.test.mjs');elapsed=time.monotonic()-start
     # Sum fixture daemon plus its descendants, including runner host.
     ps=sh(['ps','-eo','pid,ppid,time,args'],f.cwd,f.env).stdout
     roots=[]
     for l in ps.splitlines()[1:]:
      v=l.split(None,3)
      if len(v)==4 and (str(f.t) in v[3] or (str(OUT/label/'squeal') in v[3] and 'daemon' in v[3])):roots.append(int(v[0]))
     def total():
      data=[l.split(None,3) for l in sh(['ps','-eo','pid,ppid,time,args'],f.cwd,f.env).stdout.splitlines()[1:]];ids=set(roots)
      for _ in range(5):ids.update(int(v[0]) for v in data if len(v)==4 and int(v[1]) in ids)
      n=0
      for v in data:
       if len(v)==4 and int(v[0]) in ids:n+=sum(float(x)*60**i for i,x in enumerate(reversed(v[2].split(':'))))
      return n
     before=total();time.sleep(60);used=total()-before
     sample={'pair':pair,'editMs':elapsed*1000,'idleCpuSeconds':used,'statusExit':p.returncode};samples[label].append(sample);record({'cost':rules,'label':label,**sample})
    finally:f.close()
  record({'costSummary':rules,'samples':samples})
else:
 for label in ['head','base','stable']:
  for seed in [1173,5927,8101]:catch(f'random-{label}-{seed}',lambda l=label,s=seed:random_series(l,s))
  for kind in ['timestamp','absent','unmade','folder','import','helper','unnamed','mixed']:
   catch(f'{label}-{kind}',lambda l=label,k=kind:neighbour(l,k))
  catch(f'{label}-node',lambda l=label:neighbour(l,'timestamp','node'))
 for producer in ['legacy','stable']:catch(f'compatibility-{producer}',lambda p=producer:compatibility(p))
(OUT/'runtime-results.json').write_text(json.dumps({'node':sh([NODE,'--version'],REPO,os.environ).stdout.strip(),'platform':sys.platform,'rows':rows,'errors':errors},indent=2));print('SUMMARY',len(rows),'rows',len(errors),'errors',flush=True)
sys.exit(bool(errors))

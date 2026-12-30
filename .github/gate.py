# Synthetic large Vitest worktree; never run against an existing worktree.
import os,sys,pathlib as pl,subprocess as sp,tempfile,time,json,collections,shutil
P=pl.Path; version=sys.argv[1]; base=P.cwd(); out=P(os.environ['RUNNER_TEMP'])/'out';out.mkdir(exist_ok=True)
home=P(tempfile.mkdtemp(prefix='gate-')).resolve(); root=home/'app';root.mkdir()
env=dict(HOME=str(home),XDG_RUNTIME_DIR=str(home),TMPDIR=str(home),GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',PATH=os.environ['PATH'],CI='true')
cmd=[sys.argv[2]] if version!='stable' else ['node','--disable-warning=ExperimentalWarning',sys.argv[2]]
def emit(case,**vals):
 row=dict(version=version,case=case,**vals);text=json.dumps(row);print('ROW',text,flush=True)
 with (out/'rows.jsonl').open('a') as f:f.write(text+'\n')
def call(args,timeout=140):
 return sp.run(args,cwd=root,env=env,capture_output=True,text=True,timeout=timeout)
def git(*args):
 p=call(['git',*args]);assert not p.returncode,p.stderr;return p.stdout.strip()
def sq(*args):
 t=time.monotonic();p=call([*cmd,*args]);return p,round(time.monotonic()-t,3)
def action(*args):
 p,elapsed=sq(*args);emit(' '.join(args),code=p.returncode,sec=elapsed,out=p.stdout[:280],err=p.stderr[:300]);return p

def write(path,text):
 f=root/path; f.parent.mkdir(exist_ok=True,parents=True); f.write_text(text)
def save(label):
 git('add','.');git('commit','-qm',label);return git('rev-parse','HEAD')
inputs='stuff/rules.txt'; sources=[f'lib/{i}.mjs' for i in range(3)]; other=['.github/workflows/test.yml','README.md','unused.txt']
reader=lambda i:f'z/{i:03}.test.mjs'; filler=lambda i:f'a/{i:03}.test.mjs'
readers=[reader(i) for i in range(128)]; named=readers[-17:]; matched=named+sources+[inputs]; paths=matched+other
assert len(paths)==24

def body(name,epoch,i=None):
 imp=f"import {{x}} from '../lib/{i%3}.mjs';" if i is not None else 'const x=1;'
 delay=25 if i is not None else 145
 return f"""import {{it}} from 'vitest';import {{appendFileSync}} from 'node:fs';{imp}
it('gate',async()=>{{appendFileSync(new URL('../../order',import.meta.url),'{name} {epoch} '+Date.now()+'\\n');if(x!==1)throw Error('wrong input');await new Promise(r=>setTimeout(r,{delay}));}});
"""
def project():
 git('init','-qb','main');git('config','user.name','Probe');git('config','user.email','probe@example.invalid')
 write('.gitignore','node_modules/\n');write('package.json',json.dumps({'name':'gate','type':'module','devDependencies':{'vitest':'5.0.3'}}))
 (root/'node_modules').mkdir();(root/'node_modules/vitest').symlink_to((base/'node_modules/vitest').resolve())
 write('vitest.config.mjs',"export default {test:{cache:false,isolate:false,maxWorkers:2,include:['**/*.test.mjs']}};\n")
 write('squeal.config.json',json.dumps(dict(coverage=dict(enabled=False),baseline=dict(onStart='lookup-only'),runner=dict(tierSize=12),inputs={'z/*.test.mjs':[inputs]})))
 for i in range(2872):write(filler(i),body(filler(i),0))
 for i,p in enumerate(readers):write(p,body(p,0,i))
 def pr(epoch):
  for i,p in enumerate(readers):
   if p in named:write(p,body(p,epoch,i))
  for src in sources:write(src,f'export const x=1; // {epoch}\n')
  for p in [inputs]+other:write(p,f'# {epoch}\n')
 pr(0);first=save('root');pairs=[]
 for epoch in range(1,6):
  git('checkout','-q','--detach',first)
  for i in range(372):write(filler(i),body(filler(i),epoch))
  parent=save(f'base {epoch}');pr(epoch);head=save(f'change {epoch}')
  assert sorted(paths)==sorted(git('diff','--name-only',parent,head).splitlines())
  pairs.append(head)
 git('checkout','-q','--detach',first);return pairs

def order():
 try:return (home/'order').read_text().splitlines()
 except FileNotFoundError:return []
def snap(p):
 try:return json.loads(p.stdout)
 except ValueError:return {}
def global_state(v):return {k:v.get(k) for k in ['revision','refinedRevision','testFilesListed','testFileCounts','testFilesByPhase','runnerPartPending']}
def listed(minrev=0,queue=False):
 t=time.monotonic();p=None
 while True:
  p,elapsed=sq('status','--json');v=snap(p);phase=v.get('testFilesByPhase') or {};c=v.get('testFileCounts') or {}
  if v.get('testFilesListed') and v.get('revision',0)>=minrev and sum(c.values())>=3000 and (not queue or c.get('pending',0)>=400):break
  if time.monotonic()-t>(12 if queue else 25):break
  time.sleep(.4)
 if not v.get('testFilesListed') or sum(c.values())<3000:
  print('NOT LISTED',p.stdout[:3500]);print('CHECK',sq('setup','--check','--json')[0].stdout[:3500]);print('files',[str(p.relative_to(home)) for p in home.rglob('*.log')]);raise ValueError('not listed')
 emit('listed',sec=round(time.monotonic()-t,3),code=p.returncode,**global_state(v),notes=str(v.get('notes'))[:250],err=p.stderr[:250]);return v

def named_call(case,names,limit=0):
 args=['status','--json']+(['--wait',str(limit)] if limit else [])+names
 before=len(order());p,elapsed=sq(*args);after=len(order());v=snap(p);sel=v.get('selection',{});pp=sel.get('paths',[]);tests=sel.get('testFiles',[])
 by=collections.Counter(t['state'] for t in tests);row=dict(sec=elapsed,wait=limit,names=len(names),code=p.returncode,reason=sel.get('reason'),outcome=sel.get('outcome'),complete=sel.get('complete'),counts=dict(by),unmatched=sel.get('unmatched'),input=next((x for x in pp if x['path']==inputs),None),ran=after-before,err=p.stderr[-300:],**global_state(v))
 emit(case,**row);(out/(case+'.json')).write_text(json.dumps(dict(row=row,paths=pp,verdict=sel.get('verdict'),files=tests)))
 expected=set(readers if inputs in names else names)
 if p.returncode==0 and (case=='red-sentinel' or sel.get('complete')==False or set(t['path'] for t in tests)!=expected or any(t['state']!='current' or t.get('verdict')!='pass' for t in tests) or other[-1] in names):raise AssertionError(('WRONG PASS',case,row))
 return sel

def ranking(epoch,begin,offset):
 seen={}
 for line in order()[offset:]:
  path,e,ts=line.split();seen.setdefault(path,int(ts)-begin)
 slots=[i for i,name in enumerate(seen,1) if name in named];gate=[i for i,name in enumerate(seen,1) if name in readers]
 emit('rank'+str(epoch),total=len(seen),first=list(seen)[:6],own=slots,gate=(len(gate),min(gate,default=None),max(gate,default=None)),t_ms=[seen[name] for name in named if name in seen])

def main():
 commits=project(); action('--version');action('start');time.sleep(2);write('README.md','# wake\n');v=listed()
 prime=named_call('prime',readers,30000)
 if prime.get('complete')!=True or len(order())<128:
  print('PRIME',sq('status','--json')[0].stdout[:3500]);raise ValueError('not primed')
 for ms in [0,20000,60000]:named_call('idle'+str(ms),paths,ms)
 named_call('idle-matched',matched,20000)
 for epoch,head in enumerate(commits,1):
  if epoch==4:action('stop','--until-start')
  offset=len(order());begin=round(time.time()*1000);git('checkout','-q','--detach',head)
  if epoch==4:action('start')
  previous=v.get('revision',0);v=listed(previous+1,queue=True)
  if epoch==5:
   target=filler(371);named_call('promote',[target],20000);recorded=[l.split()[0] for l in order()[offset:]];emit('slot',sec=0,code=0,names=len(recorded),slot=recorded.index(target)+1 if target in recorded else None);break
  if epoch>1:named_call('list'+str(epoch),paths)
  ms=[0,20000,60000,20000][epoch-1];case=f'busy{epoch}'
  named_call(case,paths,ms)
  if epoch==1:
   named_call('one',[named[-1]],20000);named_call('pair',[named[-1],inputs],20000)
  named_call(case+'-matched',matched,60000)
  ranking(epoch,begin,offset)
  (out/'order.txt').write_text('\n'.join(order()))
  # Return to a baseline with no queued work before changing another base.
  if epoch<5:action('stop','--until-start');action('start');v=listed()
 write(named[-1],"import {it} from 'vitest';it('gate',()=>{throw Error('RED SENTINEL')});")
 named_call('red-sentinel',[named[-1]],60000)
try:main()
finally:
 try:action('stop','--until-start')
 finally:
  for f in home.rglob('*.log'):
   if f.is_file() and f.stat().st_size<10000000:(out/f.name).write_bytes(f.read_bytes())

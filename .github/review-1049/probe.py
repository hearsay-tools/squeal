import os,sys,json,time,sqlite3,subprocess as sp,shutil,signal,hashlib,random,traceback,re
from pathlib import Path
from wal import Wal
R=Path(os.environ['GITHUB_WORKSPACE']);OUT=R/'evidence';OUT.mkdir(exist_ok=True)
RUNNER,VERSION,MODE=sys.argv[1:4];NODE=shutil.which('node');VITEST=R/'node_modules/vitest/vitest.mjs';BINS=R/'binaries'/VERSION
os.environ.update(GIT_NO_REPLACE_OBJECTS='1',GIT_AUTHOR_NAME='Independent reviewer',GIT_AUTHOR_EMAIL='review@example.test',GIT_COMMITTER_NAME='Independent reviewer',GIT_COMMITTER_EMAIL='review@example.test')

def put(p,s):p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest() if p.exists() else None
def jsonlines(p):
 try:return [json.loads(l) for l in p.read_text().splitlines() if l]
 except FileNotFoundError:return []
def execute(args,cwd,env,timeout=120):
 t=time.monotonic();p=sp.run(list(map(str,args)),cwd=cwd,env=env,capture_output=True,text=True,timeout=timeout)
 return dict(args=list(map(str,args)),exit=p.returncode,out=p.stdout,err=p.stderr,seconds=time.monotonic()-t)

class Project:
 def __init__(self,name,fallback=False,proxy=False):
  self.d=OUT/f'{RUNNER}-{VERSION}-{name}';self.w=Path(os.environ['RUNNER_TEMP'])/f'fixture-{RUNNER}-{VERSION}-{name}'/'w';self.w.mkdir(parents=True);self.control=self.d/'control';self.control.mkdir(parents=True);self.env=os.environ.copy();self.env.update(PROBE_CONTROL=str(self.control),SQUEAL_RUNNER_HOST=str(BINS/'dist/cli/squeal.mjs'),XDG_RUNTIME_DIR=str(self.d/'runtime'));(self.d/'runtime').mkdir(mode=0o700)
  if proxy:self.env.update(SQUEAL_RUNNER_HOST=str(R/'.github/review-1049/proxy.mjs'),REAL_RUNNER_HOST=str(BINS/'dist/cli/squeal.mjs'))
  self.fallback=fallback;self.epoch=0;self.commands=[];self.audit=[];self.violations=[];self.key_signatures={};self.new_import=False;self.shadow=False;self.holder=None
  self.fixture();self.db=self.w/'.git/squeal/store.sqlite'
  for cmd in [['git','init','-q'],['git','add','-A'],['git','commit','-qm','fixture']]:assert self.run(cmd)['exit']==0
  self.cli('start');self.wait(self.settled,'initial verdicts',120);time.sleep(1);self.cli('status','--json');self.cli('impact','common-target.mjs','--json')
  self.oracle=self.plain();self.signatures=self.sigs()
  pinargs=[BINS/'squeal','run','--all','--force','--wait','60000'];pinrun=sp.Popen(list(map(str,pinargs)),cwd=self.w,env=self.env,stdout=sp.PIPE,stderr=sp.PIPE,text=True)
  self.holder=Wal(self.db,self.d/'wal',self.pid());out,err=pinrun.communicate(timeout=80);self.commands.append(dict(args=list(map(str,pinargs)),exit=pinrun.returncode,out=out,err=err));assert pinrun.returncode==0,(out,err)
  self.wait(self.settled,'pin baseline');self.initialize(self.holder.previous);self.audit_commits('pin-baseline',self.oracle,self.signatures)
 def run(self,args,**kw):
  x=execute(args,self.w,self.env,**kw);self.commands.append(x);return x
 def cli(self,*args,**kw):return self.run([BINS/'squeal',*args],**kw)
 def path(self,n):return f't{n:02}.test.mjs'
 def write(self,name,data):put(self.w/name,data)
 def fixture(self):
  self.write('.gitignore','node_modules\n');(self.w/'node_modules').mkdir()
  package={'name':'lazy-review-fixture','private':True,'type':'module'}
  if RUNNER=='vitest':
   package['devDependencies']={'vitest':json.loads((R/'node_modules/vitest/package.json').read_text())['version']};package['packageManager']=json.loads((R/'package.json').read_text())['packageManager']
  self.write('package.json',json.dumps(package))
  if RUNNER=='vitest':
   installed=self.run(['pnpm','install','--ignore-scripts','--prefer-offline']);assert installed['exit']==0,installed
   self.install_lock=(self.w/'pnpm-lock.yaml').read_text()
  else:self.write('package-lock.json','{"name":"lazy-review-fixture","lockfileVersion":3,"packages":{}}')
  self.write('common.mjs',"export const unused=()=>import('./common-target.mjs');")
  self.write('common-target.mjs','export const value=1;')
  self.write('setup.mjs',"globalThis.reviewSetup=()=>import('./setup-target.mjs');" if MODE=='setup' else "globalThis.reviewSetup=()=>Promise.resolve({value:1});");self.write('setup-loader.mjs',"export const get=async()=>(await import('./setup-target.mjs')).value;")
  self.write('setup-target.mjs','export const value=1;')
  self.write('leaf-static.mjs','export const value=1;');self.write('entry-static.mjs',"export {value} from './leaf-static.mjs';")
  self.write('leaf-lazy.mjs','export const value=1;');self.write('entry-lazy.mjs',"export const get=async()=>(await import('./leaf-lazy.mjs')).value;")
  self.write('leaf-nested.mjs','export const value=1;');self.write('middle.mjs',"export const get=async()=>(await import('./leaf-nested.mjs')).value;");self.write('entry-nested.mjs',"export const get=async()=>(await import('./middle.mjs')).get();")
  self.write('barrel.mjs',"export * from './leaf-barrel.mjs';");self.write('leaf-barrel.mjs','export const value=1;')
  self.write('data.json','{"value":1}');self.write('shared.mjs','export const value=1;');self.write('conditional.mjs','export const value=1;');self.write('flag.mjs','export const flag=false;')
  self.write('missing.mjs','export const value=1;');self.write('new.mjs','export const value=1;');self.write('rename-a.txt','rename fixture')
  self.write('resolver.cjs',"module.exports=require('./choices/value');");self.write('choices/package.json','{"type":"commonjs"}');self.write('choices/value.json','{"value":1}')
  self.expressions=["(await import('./entry-static.mjs')).value","await (await import('./entry-lazy.mjs')).get()","await (await import('./entry-nested.mjs')).get()","(await import('./barrel.mjs')).value","(await import('./data.json',{with:{type:'json'}})).default.value","(await import('./shared.mjs')).value","(await import('./shared.mjs')).value",("(await globalThis.reviewSetup()).value" if MODE=='setup' else "await (await import('./setup-loader.mjs')).get()"),"(await import('./flag.mjs')).flag?(await import('./conditional.mjs')).value:1","(await import('./missing.mjs').catch(()=>({value:1}))).value","(await import('./resolver.cjs')).default.value","1"]+['1']*12
  self.deps=[['entry-static.mjs','leaf-static.mjs'],['entry-lazy.mjs','leaf-lazy.mjs'],['entry-nested.mjs','middle.mjs','leaf-nested.mjs'],['barrel.mjs','leaf-barrel.mjs'],['data.json'],['shared.mjs'],['shared.mjs'],['setup-loader.mjs','setup-target.mjs'],['flag.mjs','conditional.mjs'],['missing.mjs'],['resolver.cjs','choices/package.json','choices/value.json','choices/value.js'],[]]+[[] for _ in range(12)]
  cfg={'coverage':{'enabled':False},'lint':{'enabled':False},'runner':{'tierSize':3},'observe':{'runtimeInputs':True},'baseline':{'onStart':'lookup-then-run-missing'}}
  if RUNNER=='node':cfg.update(vitest={'exclude':['**/*']},nodeTest=[{'name':'app','node':NODE,'argv':(['--import','./setup.mjs'] if MODE=='setup' else []),'include':['*.test.mjs']}])
  self.write('squeal.config.json',json.dumps(cfg));self.config=cfg
  vite="export default {test:{include:['*.test.mjs'],setupFiles:['./setup.mjs'],maxWorkers:2,minWorkers:1,fileParallelism:true,isolate:true}};"
  if MODE!='setup':vite=vite.replace("setupFiles:['./setup.mjs'],",'')
  self.write('vitest.config.mjs',vite)
  if self.fallback:
   self.write('hidden.mjs','export const value=1;');self.write('hidden.cjs','module.exports={value:1};');self.write('hidden.txt','1')
   self.expressions[:4]=["(await import(/* @vite-ignore */ './'+['hidden','mjs'].join('.'))).value","(await import('node:module')).createRequire(import.meta.url)('./hidden.cjs').value","(await import('redirected')).value","(await import('virtual:fixture')).value"]
   self.deps[:4]=[['hidden.mjs'],['hidden.cjs'],['hidden.mjs'],['hidden.txt']]
   if RUNNER=='vitest':
    vite="""import fs from 'node:fs';import path from 'node:path';
export default {plugins:[{name:'review-hidden',enforce:'pre',resolveId(id){if(id==='redirected')return path.resolve('hidden.mjs');if(id==='virtual:fixture')return '\\0review-virtual'},load(id){if(id==='\\0review-virtual')return 'export const value='+fs.readFileSync('hidden.txt','utf8')+';'}}],test:{include:['*.test.mjs'],setupFiles:['./setup.mjs'],maxWorkers:2,minWorkers:1,fileParallelism:true,isolate:true}};
"""
    self.write('vitest.config.mjs',vite)
   else:
    self.write('loader.mjs',"""import {registerHooks} from 'node:module';import fs from 'node:fs';
registerHooks({resolve(s,c,next){if(s==='redirected')return {url:new URL('./hidden.mjs',import.meta.url).href,shortCircuit:true};if(s==='virtual:fixture')return {url:'review:virtual',shortCircuit:true};return next(s,c)},load(u,c,next){if(u==='review:virtual')return {format:'module',source:'export const value='+fs.readFileSync(new URL('./hidden.txt',import.meta.url),'utf8')+';',shortCircuit:true};return next(u,c)}});
""")
    cfg['nodeTest'][0]['argv']=['--import','./loader.mjs','--import','./setup.mjs'];self.write('squeal.config.json',json.dumps(cfg))
  for n in range(24):self.write_test(n,self.expressions[n])
 def write_test(self,n,expression,stamp=0):
  imp="import test from 'node:test';" if RUNNER=='node' else "import {test} from 'vitest';"
  self.write(self.path(n),imp+"import './common.mjs';\n"+f"test('value',async()=>{{let ok=false,error='';try{{ok=({expression})===1}}catch(e){{error=String(e)}};console.log('REVIEW_ORACLE '+JSON.stringify({{file:'{self.path(n)}',ok,error}}));if(!ok)throw Error('wrong value '+error);}});\n// revision {stamp}\n")
 def query(self,q,args=()):
  if not self.db.exists():return []
  with sqlite3.connect(f'file:{self.db}?mode=ro',uri=True,timeout=3) as db:
   try:return db.execute(q,args).fetchall()
   except sqlite3.Error:return []
 def wid(self):
  rows=self.query('select id from worktrees where root=?',(str(self.w),));return rows[0][0] if rows else None
 def live(self):
  wid=self.wid();keys=self.query('select path,key,pending,revision from test_file_keys where worktree_id=?',(wid,));states=self.query("select c.test_path,k.outcome,k.validity,k.observed_at from known_states k join checks c on c.id=k.check_id where k.worktree_id=? and c.kind='test'",(wid,));reruns=self.query('select value from meta where key=?',('reruns:'+str(wid),));pending=any(x.get('pending') for x in json.loads(reruns[0][0])) if reruns else False
  return dict(wid=wid,keys=keys,states=states,second=pending,revision=self.query('select coalesce(max(number),-1) from revisions where worktree_id=?',(wid,))[0][0],head_move=self.query('select value from meta where key=?',('head-move:'+str(wid),)))
 def settled(self):
  s=self.live();return len(s['keys'])==24 and len({r[0] for r in s['states']})==24 and all(r[1] is not None and r[2] is None for r in s['keys']) and all(r[2]=='current' for r in s['states']) and not s['second']
 def wait(self,pred,label,timeout=80):
  end=time.monotonic()+timeout
  while time.monotonic()<end:
   if pred():return
   time.sleep(.025)
  raise TimeoutError(label+' '+str(self.live()))
 def pid(self):
  found=[];git=str(self.db.parent.parent).encode()
  for p in Path('/proc').glob('[0-9]*'):
   try:
    args=(p/'cmdline').read_bytes().split(b'\0')
    if os.readlink(p/'exe')==str(BINS/'squeal') and git in args and any(a.startswith(b'--serve-live') for a in args):found.append(int(p.name))
   except OSError:pass
  assert len(found)==1,found;return found[0]
 def sigs(self):
  common=['package.json','common.mjs','common-target.mjs','setup.mjs']+(['setup-target.mjs'] if MODE=='setup' else [])+(['vitest.config.mjs'] if RUNNER=='vitest' else [])+(['loader.mjs'] if self.fallback and RUNNER=='node' else [])
  result={}
  for n in range(24):
   deps=common+[self.path(n)]+self.deps[n]+(['new.mjs'] if n==11 and self.new_import else [])
   result[self.path(n)]={name:digest(self.w/name) for name in sorted(set(deps))}
  return result
 def initialize(self,snapshot):
  for k in snapshot['keys']:
   if k['key'] is not None and k['path'] in self.signatures:self.key_signatures[(k['worktree_id'],k['project'],k['path'],k['key'])]=self.signatures[k['path']]
 def plain(self):
  env=self.env.copy();env['PROBE_SIDE']='plain';log=self.control/f'plain-{self.w.name}.jsonl';log.unlink(missing_ok=True)
  paths=sorted(str(p.name) for p in self.w.glob('*.test.mjs'))
  if RUNNER=='node':
   argv=self.config['nodeTest'][0]['argv'];args=[NODE,*argv,'--test','--test-concurrency=2',*paths]
  else:args=[NODE,self.w/'node_modules/vitest/vitest.mjs','run','--config','vitest.config.mjs','--reporter=dot']
  x=execute(args,self.w,env);self.commands.append(x);events=[json.loads(m) for m in re.findall(r'REVIEW_ORACLE (\{[^\n]*?\})',x['out'])];expected={r['file']:r['ok'] for r in events};assert len(expected)==24,('plain fixture',len(expected),x)
  assert (x['exit']==0)==all(expected.values()),x
  return expected
 def audit_commits(self,label,truth,signatures):
  snapshots=self.holder.scan();baseline=self.audit[-1]['commit'] if self.audit else 0
  for s in snapshots:
   keys={(k['worktree_id'],k['project'],k['path']):k for k in s['keys']};current=[];bad=[]
   for row in s['states']:
    if row['worktree_id']!=self.wid() or row['kind'] not in ['test','file'] or row['validity']!='current':continue
    path=row['test_path'];key=keys.get((row['worktree_id'],row['project'],path),{}).get('key');token=(row['worktree_id'],row['project'],path,key);current.append(path)
    if row['kind']=='test' and row['outcome']=='pass' and not truth[path]:bad.append({'reason':'current-pass/plain-fail','file':path,'row':row,'key':key})
    old=self.key_signatures.get(token)
    if old is not None and old!=signatures[path]:bad.append({'reason':'current-key/changed-input','file':path,'key':key,'before':old,'after':signatures[path]})
    if old is None and key is not None:self.key_signatures[token]=signatures[path]
   record={'epoch':self.epoch,'label':label,'commit':s['commit'],'frame':s['frame'],'revisions':s['revisions'],'changed_rows':s['changed_rows'],'keys':s['keys'],'states':s['states'],'current':current,'violations':bad}
   self.audit.append(record);self.violations.extend(bad)
  return snapshots
 def edit(self,kind,i):
  n=random.Random(7419+i).choice([0,1]);value=1 if n else 2
  if kind=='new-import':self.new_import=not self.new_import;self.write_test(11,"(await import('./new.mjs')).value" if self.new_import else '1',i)
  elif kind=='conditional-flag':self.write('flag.mjs',f'export const flag={str(bool(n)).lower()}; //{i}')
  elif kind=='missing':
   p=self.w/'missing.mjs'
   if p.exists():p.unlink()
   else:self.write('missing.mjs',f'export const value={value}; //{i}')
  elif kind=='shadow':
   p=self.w/'choices/value.js'
   if p.exists():p.unlink()
   else:self.write('choices/value.js',f'module.exports={{value:{value}}}; //{i}')
  elif kind=='add-delete':
   p=self.w/'unrelated.txt'
   if p.exists():p.unlink()
   else:self.write('unrelated.txt',str(i))
  elif kind=='rename':
   a,b=self.w/'rename-a.txt',self.w/'rename-b.txt';(a if a.exists() else b).rename(b if a.exists() else a)
  elif kind=='head':assert self.run(['git','commit','--allow-empty','-qm',f'head {i}'])['exit']==0
  elif kind=='settings':
   self.config['runner']['tierSize']=4 if self.config['runner']['tierSize']==3 else 3;self.write('squeal.config.json',json.dumps(self.config))
  elif kind=='install':
   if RUNNER=='vitest':self.write('pnpm-lock.yaml',self.install_lock+f'\n# revision {i}\n')
   else:self.write('package-lock.json',json.dumps({'name':'lazy-review-fixture','lockfileVersion':3,'packages':{'':{'version':f'1.0.{i}'}}}))
  elif kind=='test-three':
   for number in [17,19,21]:self.write_test(number,'1',i)
  elif kind=='hidden.cjs':self.write(kind,f'module.exports={{value:{value}}}; //{i}')
  elif kind=='hidden.txt':self.write(kind,f'{value} /* revision {i} */')
  elif kind.endswith('.json'):self.write(kind,json.dumps({'value':value,'epoch':i}))
  else:self.write(kind,f'export const value={value}; //{i}')
  return value
 def trial(self,kind,i):
  self.audit_commits('before-edit',self.oracle,self.signatures);self.epoch=i;put(self.control/'epoch',str(i));before=self.live();self.edit(kind,i);truth=self.plain();signatures=self.sigs();self.wait(lambda:self.live()['revision']>before['revision'] or (kind=='head' and self.live()['head_move']!=before['head_move']),'edit observed '+kind,60);self.wait(self.settled,'settle '+kind,100);self.cli('status','--json') if MODE=='pilot' else None;snapshots=self.audit_commits(kind,truth,signatures);after=self.live();actual={r[0]:r[1]=='pass' for r in after['states']};different={f:[actual.get(f),v] for f,v in truth.items() if actual.get(f)!=v};assert snapshots,('no saved publication',kind,i)
  first=snapshots[0];withdrawn=[k['path'] for k in first['keys'] if k['worktree_id']==self.wid() and k['key'] is None]
  result={'epoch':i,'kind':kind,'input_hashes':signatures,'plain':truth,'final':after,'differences':different,'publications':len(snapshots),'changed_state_rows':sum(s['changed_rows']['states'] for s in snapshots),'changed_key_rows':sum(s['changed_rows']['keys'] for s in snapshots),'withdrawn_first':withdrawn,'violations':sum(len(s['violations']) for s in self.audit if s['epoch']==i)}
  self.signatures=signatures;self.oracle=truth;print(json.dumps({k:v for k,v in result.items() if k not in ['plain','final']}),flush=True);return result
 def save(self,result):
  put(self.d/'result.json',json.dumps(result,indent=2));put(self.d/'commands.json',json.dumps(self.commands,indent=2));put(self.d/'publications.json',json.dumps(self.audit,indent=2));put(self.d/'violations.json',json.dumps(self.violations,indent=2))
 def close(self):
  (self.control/'arm-list').unlink(missing_ok=True)
  try:self.cli('stop',timeout=40)
  except Exception:pass
  if self.holder:
   try:self.audit_commits('stop',self.oracle,self.signatures)
   except Exception:pass
   self.holder.close()


def main():
 p=None;result={'runner':RUNNER,'version':VERSION,'mode':MODE,'trials':[]}
 try:
  # The epoch file is needed before the initial managed run starts.
  original=Project.fixture
  def fixture(self):put(self.control/'epoch','0');original(self)
  Project.fixture=fixture
  p=object.__new__(Project);Project.__init__(p,MODE,fallback=MODE=='fallback',proxy=MODE in ['kill','peers'])
  kinds=['leaf-static.mjs','leaf-lazy.mjs','leaf-nested.mjs','leaf-barrel.mjs','data.json','shared.mjs','setup-target.mjs','conditional.mjs','conditional-flag','missing','shadow','new-import','new.mjs','test-three','add-delete','rename','head','settings','install']
  if MODE in ['random','pilot','fallback','setup']:
   if MODE=='setup':kinds=['setup-target.mjs','test-three']
   if MODE=='fallback':kinds=['hidden.mjs','hidden.cjs','hidden.txt','test-three','shared.mjs']
   count=320 if MODE=='random' else (20 if MODE in ['fallback','setup'] else 8)
   rng=random.Random(10497419);sequence=(kinds*30)[:count];rng.shuffle(sequence)
   # Keep comparison and fallback assertion inputs represented in every seed.
   if MODE=='pilot':sequence=['test-three','leaf-static.mjs','leaf-lazy.mjs','leaf-nested.mjs','data.json','missing','shadow','new-import']
   for i,kind in enumerate(sequence,1):
    result['trials'].append(p.trial(kind,i))
    if MODE=='pilot' and VERSION=='head' and i==1:assert len(result['trials'][-1]['withdrawn_first'])==3,('selective withdrawal not exercised',result['trials'][-1]['withdrawn_first'])
  elif MODE=='kill':
   for i,(first,second) in enumerate([('test-three','leaf-static.mjs'),('leaf-nested.mjs','test-three'),('test-three','leaf-lazy.mjs'),('shared.mjs','leaf-barrel.mjs')],1):
    p.audit_commits('before-edit',p.oracle,p.signatures);p.epoch=i;put(p.control/'epoch',str(i));put(p.control/'arm-list','hold');(p.control/'list-blocked').unlink(missing_ok=True);p.edit(first,i*10)
    p.wait(lambda:(p.control/'list-blocked').exists(),'listing gate');cut=p.live();assert any(k[1] is None for k in cut['keys']),('gate before withdrawal',cut)
    truth=p.plain();p.audit_commits('before-kill',truth,p.sigs());pid=p.pid();os.kill(pid,signal.SIGKILL);time.sleep(.1);p.audit_commits('killed-before-gap-edit',truth,p.sigs());boundary={'commit':p.holder.commits,'frame':p.holder.frames};p.edit(second,i*10+1);(p.control/'arm-list').unlink(missing_ok=True);p.cli('start');truth=p.plain();sigs=p.sigs();p.wait(p.settled,'recovery');p.audit_commits('after-kill',truth,sigs);final=p.live();actual={r[0]:r[1]=='pass' for r in final['states']};assert actual==truth,('recovery differs',actual,truth);result['trials'].append({'first':first,'second':second,'cut':cut,'before_second_edit':boundary,'final':final,'plain':truth});p.signatures=sigs;p.oracle=truth
  elif MODE=='peers':
   peer=p.w.parent/'peer';assert p.run(['git','worktree','add','--detach',peer,'HEAD'])['exit']==0;sp.run(['cp','-a',str(p.w/'node_modules'),str(peer/'node_modules')],check=True)
   q=object.__new__(Project);q.__dict__={**p.__dict__,'w':peer,'commands':[],'audit':[],'violations':[],'holder':None};q.cli('start');q.wait(q.settled,'same-key peer');own=p.live();other=q.live();assert {k[0]:k[1] for k in own['keys']}=={k[0]:k[1] for k in other['keys']},('same-key peers',own,other)
   result['same_key']={'own':own,'peer':other,'plain':q.plain()}
   p.trial('leaf-static.mjs',1);q.wait(q.settled,'peer after own edit');peer_plain=q.plain();peer_actual={r[0]:r[1]=='pass' for r in q.live()['states']};assert peer_actual==peer_plain
   own=p.live();other=q.live();assert dict((k[0],k[1]) for k in own['keys'])!=dict((k[0],k[1]) for k in other['keys']);result['different_keys']={'own':own,'peer':other,'peer_plain':peer_plain}
   q.cli('stop')
  result['violations']=p.violations;result['publications']=len(p.audit);result['bad_trials']=sum(bool(x.get('differences') or x.get('violations')) for x in result['trials'])
 except Exception as e:result.update(error=repr(e),traceback=traceback.format_exc());print(result['traceback'],flush=True)
 finally:
  if p:
   p.save(result);p.close()
   shutil.copytree(p.w,p.d/'fixture',ignore=shutil.ignore_patterns('node_modules','*-wal','*-shm'),dirs_exist_ok=True)
 put(OUT/'summary.json',json.dumps(result,indent=2));print(json.dumps({k:v for k,v in result.items() if k not in ['trials','violations','traceback','same_key','different_keys']}),flush=True)
 sys.exit(bool(result.get('error') or result.get('violations') or result.get('bad_trials')))
if __name__=='__main__':main()

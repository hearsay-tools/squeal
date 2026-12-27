import os,sys,json,time,subprocess as sp,shutil,sqlite3,traceback,random,hashlib
from pathlib import Path
R=Path(os.environ['GITHUB_WORKSPACE']);OUT=R/'evidence';OUT.mkdir(exist_ok=True);TOOLS=R/'tools';NODE=shutil.which('node');BINS=R/'binaries'
os.environ.update(GIT_AUTHOR_NAME='Reviewer',GIT_AUTHOR_EMAIL='review@example.test',GIT_COMMITTER_NAME='Reviewer',GIT_COMMITTER_EMAIL='review@example.test',GIT_NO_REPLACE_OBJECTS='1')
def cmd(args,cwd,env=None,timeout=120):
 t=time.monotonic();p=sp.run(list(map(str,args)),cwd=cwd,env=env,capture_output=True,text=True,timeout=timeout);return dict(args=list(map(str,args)),exit=p.returncode,out=p.stdout,err=p.stderr,seconds=time.monotonic()-t)
def put(p,s):p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
def lines(p):
 try:return [json.loads(x) for x in p.read_text().splitlines() if x]
 except (OSError,ValueError):return []
class Project:
 def __init__(self,v,name):
  self.v=v;self.d=OUT/name/v;self.w=self.d/'w';self.w.mkdir(parents=True);self.env=os.environ.copy();self.trace=self.w/'.scratch/trace';self.env['REVIEW_TRACE']=str(self.trace);self.env['XDG_RUNTIME_DIR']=str(self.d/'runtime');(self.d/'runtime').mkdir(mode=0o700)
  self.cliargs=[BINS/'stable/bin/squeal-launcher'] if v=='stable' else [BINS/v/'squeal'];self.env['SQUEAL_RUNNER_HOST']=str(BINS/v/'dist/cli/squeal.mjs')
  self.env['CLAUDE_CONFIG_DIR']=str(self.d/'claude-config');self.env['XDG_CACHE_HOME']=str(self.d/'cache');self.env['CODEX_HOME']=str(self.d/'codex');
  if v=='stable':put(self.d/'claude-config/plugins/installed_plugins.json',json.dumps({'version':2,'plugins':{'squeal@hearsay':[{'scope':'user','version':'0.1.812','installPath':str(BINS/'stable')}]}}))
  self.log=[];self.last=0;self.base={
   'package.json':'{"name":"probe","private":true,"version":"1.0.1"}',
   '.gitignore':'node_modules/\n.scratch/\ncoverage/\n',
   'preset/jest-preset.js':'module.exports={globals:{PRESET:1}};',
   'setup.cjs':'globalThis.SETUP=1;',
   'transform.cjs':"module.exports={process(code){return {code:'globalThis.TRANSFORM=1;\\n'+code}}};",
   'env.cjs':"const {TestEnvironment}=require('jest-environment-node');module.exports=class extends TestEnvironment{async setup(){await super.setup();this.global.ENVIRONMENT=1}};",
   'resolver.cjs':"const path=require('node:path');module.exports=(name,o)=>name==='review-target'?path.join(__dirname,'src','v1.cjs'):o.defaultResolver(name,o);",
   'src/v1.cjs':'exports.value=1;', 'src/v0.cjs':'exports.value=0;',
   'src/value.cjs':'exports.value=1;',
   'jest.config.cjs':"module.exports={testEnvironment:'<rootDir>/env.cjs',testMatch:['<rootDir>/tests/*.test.cjs'],preset:'<rootDir>/preset/jest-preset.js',setupFilesAfterEnv:['<rootDir>/setup.cjs'],resolver:'<rootDir>/resolver.cjs',transform:{'\\\\.cjs$':'<rootDir>/transform.cjs'},globals:{CONFIG:1},cache:false,maxWorkers:1};",
   'tests/a.test.cjs':"const fs=require('node:fs');const a=require('../src/value.cjs');const b=require('review-target');test('all markers',()=>{const values=[a.value,b.value,PRESET,SETUP,ENVIRONMENT,CONFIG,TRANSFORM];fs.appendFileSync(process.env.REVIEW_TRACE,JSON.stringify({values,pid:process.pid,at:Date.now()})+'\\n');expect(values).toEqual([1,1,1,1,1,1,1]);});"
  }
  for p,s in self.base.items():put(self.w/p,s)
  (self.w/'node_modules').symlink_to(TOOLS/'node_modules');(self.w/'.scratch').mkdir()
  cfg={'vitest':{'exclude':['**/*']},'runner':{'tierSize':1},'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'jest':[{'name':'app','config':'jest.config.cjs','include':['tests/*.test.cjs'],'env':{'REVIEW_TRACE':str(self.trace)}}]}
  put(self.w/'squeal.config.json',json.dumps(cfg))
  for a in [['git','init','-q'],['git','add','-A'],['git','commit','-qm','baseline']]:assert self.run(a)['exit']==0
  self.db=self.w/'.git/squeal/store.sqlite'
 def run(self,a,timeout=120):
  x=cmd(a,self.w,self.env,timeout);self.log.append(x);return x
 def cli(self,*a,timeout=120):return self.run([*self.cliargs,*a],timeout)
 def start(self):
  diagnostic=self.plain();put(self.d/'plain-before-start.json',json.dumps(diagnostic,indent=2));assert diagnostic['exit'] in [0,1],diagnostic
  assert 'Validation Error' not in diagnostic['err'],diagnostic
  x=self.cli('setup','--check','--json');put(self.d/'setup.json',json.dumps(x,indent=2))
  x=self.cli('start');assert x['exit']==0,x
 def stop(self):return self.cli('stop',timeout=40)
 def settle(self,before=-1,timeout=100,revision_before=None):
  deadline=time.monotonic()+timeout;s={}
  while time.monotonic()<deadline:
   x=self.cli('status','--wait','60000','--json','--full')
   try:s=json.loads(x['out'])
   except ValueError:s={}
   observed=revision_before is None or s.get('revision',0)>revision_before
   if observed and s.get('testFileCounts',{}).get('current')==1 and not any(s.get('testFilesByPhase',{}).get(k,0) for k in ['running','queued']):
    with sqlite3.connect(f'file:{self.db}?mode=ro',uri=True) as db:
     rows=db.execute("select c.test_path,k.outcome,k.validity from known_states k join checks c on c.id=k.check_id where c.kind='test'").fetchall()
    trace=lines(self.trace);self.revision=s.get('revision',0)
    return dict(status=s,rows=rows,trace=trace[-1] if trace else None,reused=len(trace)<=before,seconds=x['seconds'])
   if s.get('failedRunners'):raise RuntimeError('runner failed; see saved plain/setup/logs: '+json.dumps(s['failedRunners']))
   time.sleep(.05)
  raise TimeoutError(str(self.cli('status','--json')))
 def plain(self):
  env=self.env.copy();env['REVIEW_TRACE']=str(self.w/'.scratch/plain');x=cmd([NODE,TOOLS/'node_modules/jest/bin/jest.js','--runInBand','--no-cache'],self.w,env);self.log.append(x);return x
 def save(self,data):
  put(self.d/'result.json',json.dumps(data,indent=2));put(self.d/'commands.json',json.dumps(self.log,indent=2))
  for p in (self.w/'.git/squeal').rglob('*.log'):
   shutil.copyfile(p,self.d/('daemon-'+p.name))
  if self.db.exists():
   with sqlite3.connect(self.db) as src,sqlite3.connect(self.d/'store.sqlite') as dst:src.backup(dst)
 def edit(self,kind,value,stamp=False):
  target={'transform':'transform.cjs','preset':'preset/jest-preset.js','config':'jest.config.cjs','setup':'setup.cjs','environment':'env.cjs','resolver':'resolver.cjs','package':'package.json','branch':'src/value.cjs'}[kind]
  p=self.w/target;st=p.stat();s=self.base[target]
  if kind=='resolver':s=s.replace('v1.cjs',f'v{value}.cjs')
  elif kind=='config':s=s.replace('CONFIG:1',f'CONFIG:{value}')
  elif kind=='package':
   # A tracked replacement package's code and version change together.
   put(self.w/'src/value.cjs',f'exports.value={value};');s=s.replace('1.0.1',f'1.0.{value}')
  else:s=s.replace('=1',f'={value}').replace(':1',f':{value}')
  put(p,s)
  if stamp:os.utime(p,ns=(st.st_atime_ns,st.st_mtime_ns))
  if kind=='branch':
   self.run(['git','add',target]);self.run(['git','commit','-qm',f'branch-{value}-{time.time_ns()}']);self.run(['git','checkout','-B',f'branch-{value}'])

def editing(mode):
 projects=[Project(v,'editing-'+mode) for v in ['base','head']];allrows=[];bad=0
 try:
  for p in projects:p.start();p.settle()
  for i in range(4 if mode=='pilot' else 40):
   kind=['transform','preset','config','setup','environment','resolver','package','branch'][(i//2)%8];value=0 if i%2==0 else 1
   if mode=='full' and i in [12,28]:print(json.dumps({'rest':140,'after':i}),flush=True);time.sleep(140)
   for p in (projects if i%2==0 else projects[::-1]):
    before=len(lines(p.trace));revision=p.revision;p.edit(kind,value,stamp=i>=16)
    row={'version':p.v,'step':i,'kind':kind,'value':value,'same_mtime':i>=16}
    try:
     final=p.settle(before,revision_before=revision);plain=p.plain();actual=final['rows'][0][1] if final['rows'] else None;expected='pass' if plain['exit']==0 else 'fail';row.update(final=final,plain=plain,equal=actual==expected)
     bad+=not row['equal']
    except Exception as e:row['error']=repr(e);bad+=1
    allrows.append(row);p.save([r for r in allrows if r['version']==p.v]);print(json.dumps({k:v for k,v in row.items() if k not in ['final','plain']}),flush=True)
 finally:
  for p in projects:
   try:p.stop()
   except Exception:pass
   p.save([r for r in allrows if r['version']==p.v])
 put(OUT/f'editing-{mode}.json',json.dumps(allrows,indent=2));return bad

def timing():
 ps=[Project(v,'timing') for v in ['stable','base','head']];rows=[]
 try:
  for p in ps:p.start();p.settle()
  for i in range(8):
   print(json.dumps({'timing_rest':140,'round':i}),flush=True);time.sleep(140)
   order=ps[i%3:]+ps[:i%3]
   for p in order:
    before=len(lines(p.trace));revision=p.revision;t=time.monotonic();put(p.w/'src/value.cjs',f'exports.value=1; // edit {i}\n');final=p.settle(before,revision_before=revision);elapsed=time.monotonic()-t;plain=p.plain();row={'version':p.v,'rep':i,'seconds':elapsed,'final':final,'plainExit':plain['exit'],'equal':final['rows'][0][1]==('pass' if plain['exit']==0 else 'fail')};rows.append(row);p.save([r for r in rows if r['version']==p.v]);print(json.dumps({k:v for k,v in row.items() if k!='final'}),flush=True)
 finally:
  for p in ps:
   try:p.stop()
   except Exception:pass
   p.save([r for r in rows if r['version']==p.v])
 put(OUT/'timing.json',json.dumps(rows,indent=2))
def api():
 rows=[]
 for version in ['stable','base','head']:
  for mode in ['own-enable','get-after-enable','tool']:
   p=Project(version,'api-'+mode);result={'version':version,'mode':mode}
   body="const m=require('node:module');const target=require('node:path').join(__dirname,'..','.scratch','own-cache');const response=m.enableCompileCache(target);const dir=m.getCompileCacheDir();fs.writeFileSync(require('node:path').join(__dirname,'..','.scratch','said.json'),JSON.stringify({response,dir,env:process.env.NODE_COMPILE_CACHE}));"
   if mode=='own-enable':body+="expect(response.status).toBe(m.constants.compileCacheStatus.ENABLED);expect(response.directory).toBe(target);"
   if mode=='get-after-enable':body+="expect(dir?.startsWith(target)).toBe(true);"
   if mode=='tool':
    put(p.w/'tool.cjs',"require('node:module').enableCompileCache();exports.run=(n)=>n*3;")
    body="expect(require('../tool.cjs').run(4)).toBe(12);"
   put(p.w/'tests/a.test.cjs',"const fs=require('node:fs');test('api',()=>{fs.appendFileSync(process.env.REVIEW_TRACE,JSON.stringify({pid:process.pid,at:Date.now()})+'\\n');"+body+"});")
   p.run(['git','add','-A']);p.run(['git','commit','-qm',mode])
   try:
    plain=p.plain();result['plain']=plain;result['plainSaid']=json.loads((p.w/'.scratch/said.json').read_text()) if (p.w/'.scratch/said.json').exists() else None
    p.start();result['final']=p.settle();result['daemonSaid']=json.loads((p.w/'.scratch/said.json').read_text()) if (p.w/'.scratch/said.json').exists() else None
   except Exception as e:result['error']=repr(e)
   finally:
    try:p.stop()
    except Exception:pass
    p.save(result)
   rows.append(result);print(json.dumps(result),flush=True)
 put(OUT/'api.json',json.dumps(rows,indent=2))

if __name__=='__main__':
 try:
  if sys.argv[1]=='api':api()
  elif sys.argv[1]=='timing':timing()
  else:sys.exit(bool(editing(sys.argv[1])))
 except Exception:
  traceback.print_exc();sys.exit(2)

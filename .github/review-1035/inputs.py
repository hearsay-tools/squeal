import os,sys,json,time,subprocess as sp,pathlib as P,tempfile,concurrent.futures,threading,hashlib
W=P.Path.cwd(); C=W/'candidate' if (W/'candidate').exists() else W;B=W/'base';OUT=W/'evidence';OUT.mkdir(exist_ok=True);LOCK=threading.Lock()
def emit(**x):
 with LOCK:print(json.dumps(x),flush=True)
def cmd(a,cwd,env,timeout=100):
 t=time.monotonic();r=sp.run(a,cwd=cwd,env=env,text=True,stdout=sp.PIPE,stderr=sp.PIPE,timeout=timeout);return dict(code=r.returncode,out=r.stdout,err=r.stderr,ms=round(1000*(time.monotonic()-t)))
KINDS=['sync','reject','esm','pass','afterenv','aftereach']
def fixture(major,mode,variant,tag):
 root=P.Path(tempfile.mkdtemp(prefix='jest-inputs-',dir='/tmp'));obs=root/'observed';obs.mkdir();deps=P.Path(os.environ[f'JEST_{major}']);(root/'node_modules').symlink_to(deps/'node_modules',target_is_directory=True);(root/'package.json').write_text('{"type":"commonjs"}')
 facts=root/'facts.jsonl';events=root/'events.jsonl';boundary=root/'boundary.jsonl';loadedout=root/'loaded.jsonl'
 tree=C if tag=='head' else B;observer=tree/'src/runners/jest/runtime/observe-runtime.cjs';reporter=tree/'src/runners/jest/runtime/squeal-reporter.cjs';recorder=tree/'src/runners/observe/recorder.cjs'
 (root/'environment.cjs').write_text("const fs=require('fs');const E=require('jest-environment-node').TestEnvironment;module.exports=class extends E{constructor(c,x){super(c,x);const p=c.projectConfig??c;this.global.__caseFile=x.testPath;this.global.__facts="+json.dumps(str(facts))+";"+("Object.freeze(p.setupFiles);" if variant=='frozen' else "for(const f of p.setupFiles){};" if variant=='pre-runtime-walk' else "")+"}};")
 wrap="const fs=require('fs');const R=require("+json.dumps(str(observer))+");module.exports=class extends R{constructor(...a){super(...a);const list=a[0].setupFiles;const ids=globalThis[Symbol.for('review.configIDs')]??={map:new WeakMap(),next:0};const id=o=>{if(!ids.map.has(o))ids.map.set(o,++ids.next);return ids.map.get(o)};const configId=id(a[0]),listId=id(list);const j=JSON.stringify(list);let clone;try{clone=JSON.stringify(structuredClone(list))}catch(e){clone=String(e)};fs.appendFileSync("+json.dumps(str(boundary))+",JSON.stringify({file:a[6],pid:process.pid,configId,listId,symbols:Object.getOwnPropertySymbols(list).map(String),json:j,clone})+'\\n');"+("for(const f of list)break;" if variant=='early-break-seam' else "for(const f of list){};" if variant=='early-full-walk-seam' else "")+"}};"
 (root/'runtime.cjs').write_text(wrap);projects=[]
 for index,kind in enumerate(KINDS):
  p=root/kind;p.mkdir();(p/'data').mkdir()
  for n in ['first','setup','pending','late','module','own','after']:(p/'data'/f'{n}.txt').write_text('1')
  helper="const fs=require('fs'),path=require('path');const read=n=>{const f=path.join(__dirname,'data',n+'.txt');fs.appendFileSync(globalThis.__facts,JSON.stringify({test:globalThis.__caseFile,file:f,pid:process.pid,at:Date.now()})+'\\n');return fs.readFileSync(f,'utf8')};"
  (p/'first.cjs').write_text(helper+"read('first');require('./loaded.cjs');")
  (p/'loaded.cjs').write_text(helper+"read('module');module.exports=1;")
  late="const pending=path.join(__dirname,'data/pending.txt');fs.appendFileSync(globalThis.__facts,JSON.stringify({test:globalThis.__caseFile,file:pending,pid:process.pid,at:Date.now()})+'\\n');fs.readFile(pending,()=>{setTimeout(()=>{read('late')},60)});"
  setup=helper+"read('setup');"+late
  if kind=='sync':setup+="throw new Error('sync setup');"
  elif kind=='reject':setup+="module.exports=async()=>{await new Promise(r=>setTimeout(r,10));throw new Error('rejected setup')};"
  elif kind=='esm':setup="import fs from 'node:fs';import path from 'node:path';import {fileURLToPath} from 'node:url';const __dirname=path.dirname(fileURLToPath(import.meta.url));"+helper.replace("const fs=require('fs'),path=require('path');","")+"read('setup');await new Promise(r=>setTimeout(r,10));throw new Error('ESM setup');"
  (p/('setup.mjs' if kind=='esm' else 'setup.cjs')).write_text(setup)
  (p/'after.cjs').write_text(helper+"read('after');"+("throw new Error('afterEnv');" if kind=='afterenv' else "afterEach(()=>{throw new Error('afterEach')});" if kind=='aftereach' else ""))
  for n in range(3):(p/f't{n}.test.cjs').write_text(helper+"test('own',()=>{read('own')});\n"+'//'+'-'*(100*(8-index)+n)+'\n')
  cfg=dict(rootDir=str(p),displayName=kind,testEnvironment=str(root/'environment.cjs'),runtime=str(root/'runtime.cjs'),testMatch=['<rootDir>/*.test.cjs'],setupFiles=[str(p/'first.cjs'),str(p/('setup.mjs' if kind=='esm' else 'setup.cjs'))],transform={},maxWorkers=2)
  if kind in ['pass','afterenv','aftereach']:cfg['setupFilesAfterEnv']=[str(p/'after.cjs')]
  projects.append(cfg)
 shared=[]
 if variant=='shared-list':
  shared=[str(root/'shared-first.cjs'),str(root/'shared-setup.cjs')]
  helper="const fs=require('fs'),path=require('path');const read=n=>{const f=path.join(path.dirname(globalThis.__caseFile),'data',n+'.txt');fs.appendFileSync(globalThis.__facts,JSON.stringify({test:globalThis.__caseFile,file:f,pid:process.pid,at:Date.now()})+'\\n');return fs.readFileSync(f,'utf8')};"
  (root/'shared-first.cjs').write_text(helper+"read('first');require('./shared-loaded.cjs');")
  (root/'shared-loaded.cjs').write_text(helper+"read('module');module.exports=1;")
  (root/'shared-setup.cjs').write_text(helper+"read('setup');const kind=path.basename(path.dirname(globalThis.__caseFile));if(kind==='sync')throw Error('shared sync');if(kind==='reject')module.exports=async()=>{await new Promise(r=>setTimeout(r,10));throw Error('shared reject')};")
  for cfg in projects:
   if cfg['displayName'] in ['sync','reject','pass']:cfg['setupFiles']=shared
 config=root/'jest.config.cjs'
 text='const p='+json.dumps(projects)+';'
 if shared:text+='const s='+json.dumps(shared)+";for(const c of p)if(['sync','reject','pass'].includes(c.displayName))c.setupFiles=s;"
 config.write_text(text+'module.exports={projects:p};')
 env=os.environ.copy();env['NODE_OPTIONS']='--experimental-vm-modules --require '+str(recorder);env['SQUEAL_OBSERVE']=json.dumps(dict(root=str(root),out=str(obs),skip=[str(facts),str(events),str(boundary),str(loadedout)]));env['SQUEAL_JEST_LOADED_OUT']=str(loadedout);env['SQUEAL_JEST_RUNTIME']=str(deps/'node_modules/jest-runtime');env['SQUEAL_JEST_EVENTS']=str(events)
 # Root-level reporters are inherited by the projects; they take loaded/reads from the real runtimes.
 r=cmd(['node',str(deps/'node_modules/jest/bin/jest.js'),'--config',str(config),'--ci','--no-cache','--reporters',str(reporter),'--reporters','default']+(['--runInBand'] if mode=='band' else ['--maxWorkers=2']),root,env)
 inputs={};actual={}
 def add(t,files,target=inputs):target.setdefault(t,set()).update(files)
 for file in obs.glob('*.ndjson'):
  for line in file.read_text().splitlines():
   try:x=json.loads(line);add(x['t'],x.get('f',[]))
   except (ValueError,KeyError):pass
 if events.exists():
  for line in events.read_text().splitlines():
   try:
    x=json.loads(line)
    if x.get('type')=='fileResult':add(x['testFilePath'],x.get('loaded',[])+x.get('reads',[]))
   except (ValueError,KeyError):pass
 if loadedout.exists():
  for line in loadedout.read_text().splitlines():
   x=json.loads(line);add(x['testPath'],x.get('loaded',[]))
 if facts.exists():
  for line in facts.read_text().splitlines():
   x=json.loads(line);add(x['test'],[x['file']],actual)
 tests=sorted(str(p) for p in root.glob('*/*.test.cjs'));audit=[]
 for t in tests:
  got=inputs.get(t,set());truth=actual.get(t,set());cross=sorted(x for x in got if x.endswith('.test.cjs') and x!=t)
  # The transformation map must also retain each setup source which actually began executing.
  expected=set(truth)
  if truth:
   p=P.Path(t).parent;cfg=next(c for c in projects if c['rootDir']==str(p));expected.update(cfg['setupFiles']);expected.add(str(root/'shared-loaded.cjs') if shared and p.name in ['sync','reject','pass'] else str(p/'loaded.cjs'))
  audit.append(dict(test=t,actual=sorted(truth),recorded=sorted(got),missing=sorted(expected-got),cross=cross))
 key=f'run1-{tag}-{major}-{mode}-{variant}';out=OUT/key;out.mkdir(exist_ok=True);(out/'result.json').write_text(json.dumps(dict(command=r,audit=audit,boundary=[json.loads(s) for s in boundary.read_text().splitlines()] if boundary.exists() else []),indent=2));(out/'stderr.txt').write_text(r['err']);shapes=[json.loads(s) for s in boundary.read_text().splitlines()] if boundary.exists() else []
 result=dict(type='input_matrix',tag=tag,major=major,mode=mode,variant=variant,code=r['code'],tests=len(tests),observed=len(actual),missing=sum(len(x['missing']) for x in audit),cross=sum(len(x['cross']) for x in audit),pids=sorted(set(x['pid'] for x in shapes)),cloneSame=all(x['json']==x['clone'] for x in shapes),audit=audit,output=r)
 emit(**result);return result
if __name__=='__main__':
 for major in [29,30]:
  for mode in ['band','workers']:
   for variant in ['ordinary','shared-list','frozen','pre-runtime-walk','early-full-walk-seam','early-break-seam']:
    for tag in ['head','base']:
     try:fixture(major,mode,variant,tag)
     except Exception as e:emit(type='input_error',major=major,mode=mode,variant=variant,tag=tag,error=repr(e))

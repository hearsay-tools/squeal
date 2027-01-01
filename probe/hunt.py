import concurrent.futures as cf, contextlib, json, os, random, sqlite3, subprocess as sp, sys, time, zlib, traceback
from pathlib import Path
T=Path(os.environ['TMPDIR']); VT=Path('node_modules/vitest').resolve(); BIN=T/'squeal'
CONFIG='''import fs from 'node:fs'; import path from 'node:path';
const at=f=>path.resolve(process.cwd(),f);
let count=0;
const plugin=()=>({name:'during',enforce:'pre',
 resolveId(id,from){
   if(id==='virtual:sample') return '\\0sample';
   if(id==='by-importer')return at(from.endsWith('hub.mjs')?'good.mjs':'bad.mjs');
 },
 load(id){if(id==='\\0sample'){this.addWatchFile(at('watched.txt'));return `export default ${fs.readFileSync(at('watched.txt'),'utf8')}`}},
 async transform(code,id){
   if(id.endsWith('/held.mjs')&&fs.existsSync(at('../armed'))){
     fs.writeFileSync(at('../entered'),String(Date.now()));
     await new Promise(resolve=>setTimeout(resolve,3000));
     fs.writeFileSync(at('../left'),String(Date.now()));
   }
   if(id.endsWith('/hub.mjs')&&PLUGIN) return code+`\\n// transform ${++count}`;
 }
});
const project=name=>({resolve:{alias:{side:at(name==='b'?'b.mjs':'TARGET.mjs')}},plugins:[plugin()],
 test:{name,include:[name+'*.test.mjs'],server:{deps:{inline:['local-lib']}}}});
export default {test:{cache:false,maxWorkers:2,projects:PROJECTS}};
'''
KINDS='edit add remove rename package tsconfig alias watch glob computed syntax repair require-add require-drop virtual inline'.split()
def sample(seed):
 r=random.Random(1379000+seed); plugin=seed%2; n=1+r.randrange(2); delay=r.randrange(140,2780); kind=KINDS[(seed//2)%len(KINDS)]
 config=CONFIG.replace('PLUGIN',str(bool(plugin)).lower()).replace('PROJECTS',"[project('a'),project('b')]" if n==2 else "[project('a')]").replace('TARGET','good')
 manifest={'private':True,'type':'module','imports':{'#lib':'./good.mjs'}}
 f={'package.json':json.dumps(manifest),'package-lock.json':'{"lockfileVersion":3}', '.gitignore':'node_modules/\n','vitest.config.mjs':config,'tsconfig.json':'{}','squeal.config.json':json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'lint':{'enabled':False}}), 'good.mjs':'export default 1;', 'bad.mjs':'export default 0;', 'b.mjs':'export default 1;', 'watched.txt':'1','held.mjs':"export {default} from './hub.mjs';", 'hub.mjs':"export {default} from './good.mjs';", 'part/first.mjs':'export default 1;', 'deep.cjs':'module.exports=1;', 'leaf.mjs':"export {default} from './good.mjs';"}
 bad="export {default} from './bad.mjs';"; change={'hub.mjs':bad}
 if kind in ('add','remove','rename'):
  f['hub.mjs']="export {default} from './leaf.mjs';"; change={'leaf.mjs':None}
  if kind=='add': del f['leaf.mjs']; change={'leaf.mjs':bad}
  if kind=='rename': change={'renamed.mjs':f['leaf.mjs'],'leaf.mjs':None}
 if kind.startswith('require'):
  f['hub.mjs']="import {createRequire} from 'node:module'; const require=createRequire(import.meta.url); export default require('./made.cjs');"
  change={'made.cjs':"module.exports=require('./deep.cjs');"}
  if kind=='require-drop': f.update(change); change={'made.cjs':None}
 if kind=='package': f['hub.mjs']="export {default} from '#lib';"; change={'package.json':json.dumps(dict(manifest,imports={'#lib':'./bad.mjs'}))}
 if kind=='tsconfig': change={'tsconfig.json':'{"compilerOptions":{"target":"ES2022"}}'}
 if kind=='alias': change={'vitest.config.mjs':config.replace("'good.mjs')}},plugins", "'bad.mjs')}},plugins")}
 if kind in ('watch','virtual'):
  f['hub.mjs']="export {default} from 'virtual:sample';"; change={'watched.txt':'0' if kind=='watch' else '1.0'}
 if kind=='glob': f['hub.mjs']="export default Object.keys(import.meta.glob('./part/*.mjs')).length;"; change={'part/next.mjs':bad}
 if kind=='computed': f['hub.mjs']="const name='first';export default (await import(`./part/${name}.mjs`)).default;"; change={'part/first.mjs':bad}
 if kind=='syntax': change={'hub.mjs':'import {'}
 if kind=='repair': f['hub.mjs']='import {'; change={'hub.mjs':"export {default} from './good.mjs';"}
 if kind=='inline':
  f.update({'lib/package.json':'{"name":"local-lib","type":"module","exports":"./index.mjs"}', 'lib/index.mjs':'export default 1;', 'hub.mjs':"export {default} from 'local-lib';"}); change={'lib/index.mjs':'export default 0;'}
 for data in [f,change]:
  if plugin and 'hub.mjs' in data: data['hub.mjs']="import 'by-importer';\n"+data['hub.mjs']
 for p in 'ab'[:n]:
  for i,name in enumerate(['hub','held']):
   f[f'{p}{i}.test.mjs']=f"import {{test,expect}} from 'vitest'; import a from './{name}.mjs';import b from 'side';test('works',()=>expect([a,b]).toEqual([1,1]));"
 assert all(f.get(k)!=v for k,v in change.items()),(kind,change)
 return kind,n,plugin,delay,f,change

def put(root,files):
 for k,v in files.items():
  p=root/k
  if v is None:p.unlink()
  else:p.parent.mkdir(parents=True,exist_ok=True);p.write_text(v)

def env(base,side):
 return dict(HOME=str(base),TMPDIR=str(base),XDG_RUNTIME_DIR=str(base/'r'),LANG='C.UTF-8',PATH=os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',SQUEAL_RUNNER_HOST=str(T/side/'dist/cli/squeal.mjs'))

def run(root,side,*argv,ok=True):
 res=sp.run(argv,cwd=root,env=env(root.parent,side),text=True,capture_output=True,timeout=45)
 if ok and res.returncode:raise ValueError((argv,res.returncode,res.stdout[-600:],res.stderr[-900:]))
 return res.stdout+res.stderr

def prep(base,files):
 root=base/'w';root.mkdir(parents=True);(base/'r').mkdir(mode=0o700);put(root,files)
 (root/'node_modules').mkdir();(root/'node_modules/vitest').symlink_to(VT)
 if 'lib/index.mjs' in files:(root/'node_modules/local-lib').symlink_to('../lib')
 for args in [('init','-qb','main'),('add','.'),('-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','initial')]:run(root,'HEAD','git',*args)
 return root

def read(root):
 db=root/'.git/squeal/store.sqlite'
 if not db.exists():return {},{},[]
 try:
  with contextlib.closing(sqlite3.connect(f'file:{db}?mode=ro',uri=True)) as c:
   c.execute('begin')
   keys={p:[k,sorted(json.loads(a))] for p,k,a in c.execute('select k.path,k.key,t.closure_paths from test_file_keys k join test_files t using(project,path) where k.key is not null')}
   for p,z in c.execute('select k.path,i.imports from test_file_keys k join test_file_imports i using(project,path,key)'):
    paths=set(keys[p][1]);
    for e in json.loads(zlib.decompress(z,-15)):paths.add(e[0]);paths.update(e[1]);paths.update(e[2])
    keys[p][1]=sorted(paths)
   for p,z in c.execute('select k.path,i.paths from test_file_keys k join test_file_closure_paths i using(worktree_id,project,path,key)'):
    keys[p][1]=sorted(set(keys[p][1]+json.loads(zlib.decompress(z,-15))))
   s=dict(c.execute("select test_path,min(outcome='pass') from known_states join checks on check_id=id where validity='current' group by test_path"))
   saved=list(c.execute("select test_path,key,min(outcome='pass') from results join checks on check_id=id group by test_path,key"))
   return keys,s,saved
 except sqlite3.OperationalError as ex:
  if 'no such table' not in str(ex): raise
  return {},{},[]

def collect(root,side,count,change=None,delay=0):
 base=root.parent; hot=change is not None
 if hot:(base/'armed').touch()
 seen=set(); began=time.monotonic();timing=[]
 try:
  run(root,side,BIN,'start')
  if hot:
   while not (base/'entered').exists():
    if time.monotonic()-began>14: raise ValueError(('no entry',run(root,side,BIN,'status','--full',ok=False)[-900:]))
    time.sleep(.015)
   time.sleep(delay/1000);(base/'armed').unlink();when=int(time.time()*1000)
   if 'renamed.mjs' in change:(root/'leaf.mjs').rename(root/'renamed.mjs')
   else:put(root,change)
  last=None; stable=time.monotonic()
  while True:
   keys,s,saved=read(root)
   for k,v in s.items():seen.add((k,v,keys.get(k,[None])[0]))
   if last!=(keys,s):stable=time.monotonic();last=keys,s
   if len(s)==len(keys)==count and time.monotonic()-stable>.38 and (not hot or (base/'left').exists()):break
   if time.monotonic()-began>18:raise ValueError(('no settled inventory',keys,s,run(root,side,BIN,'status','--full',ok=False)[-1150:]))
   time.sleep(.055)
  if hot:timing=[when-int((base/'entered').read_text()),int((base/'left').read_text())-when]
  return dict(keys=keys,current=s,saved=saved,seen=list(seen),timing=timing)
 finally:run(root,side,BIN,'stop',ok=False)

def plain(root):
 out=root.parent/'plain.json'
 said=run(root,'HEAD','node','node_modules/vitest/vitest.mjs','run','--reporter=json',f'--outputFile={out}',ok=False)
 if not out.exists():raise ValueError(('plain',said[-800:]))
 return {Path(x['name']).name:int(x['status']=='passed') for x in json.loads(out.read_text())['testResults']}

def sequence(seed):
 kind,n,plugin,delay,f,change=sample(seed);base=T/f's{seed}'; count=n*2
 row=dict(seed=seed,kind=kind,projects=n,plugin=plugin,delay=delay); errors=[]
 with cf.ThreadPoolExecutor(4) as pool:
  hot={side:pool.submit(collect,prep(base/side,f),side,count,change,delay) for side in ['HEAD','BASE']}
  final={k:v for k,v in (f|change).items() if v is not None}
  cold=pool.submit(collect,prep(base/'cold',final),'HEAD',count)
  truth=plain(prep(base/'plain',final)); assert len(truth)==count,truth
  ref=cold.result();row.update(truth=truth,cold=ref)
  if truth!=ref['current']:errors.append('oracle')
  for side,ans in hot.items():
   data=ans.result();row[side]=data
   if min(data['timing'])<0:errors.append(side+' missed')
   if data['keys']!=ref['keys']:errors.append(side+' keys')
   if data['current']!=truth:errors.append(side+' verdict')
   if any(v!=truth[k] or key!=ref['keys'][k][0] for k,v,key in data['seen']):errors.append(side+' transient')
   if any(v!=truth[k] or key!=ref['keys'][k][0] for k,key,v in data['saved']):errors.append(side+' stored')
 row['errors']=errors
 return row
if __name__=='__main__':
 summary={};bad=0
 for seed in range(int(sys.argv[1]),204,2):
  if sample(seed)[0]!='rename': continue
  try:
   row=sequence(seed);errors=row['errors'];print('SEED',seed,row['kind'],row['projects'],row['plugin'],row['delay'],row['HEAD']['timing'],errors)
   if seed<3 or errors:print(json.dumps(row)[:3800])
   for e in errors:summary[e]=summary.get(e,0)+1
  except Exception as ex:
   traceback.print_exc();row={'seed':seed,'exception':str(ex)};bad+=1
  with (T/'rows.jsonl').open('a') as stream:print(json.dumps(row),file=stream)
  if bad>=3:break
 print('SUMMARY',summary,'incomplete',bad)
 if bad or summary:sys.exit(1)

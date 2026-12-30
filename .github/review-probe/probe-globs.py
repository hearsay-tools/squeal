import os,sys,pathlib,tempfile,subprocess,json,time,gzip,shutil,traceback
P=pathlib.Path
root=P(sys.argv[1]); repo=P(sys.argv[2]); node=shutil.which('node'); vt=str(repo/'node_modules/vitest/vitest.mjs')
baseenv={'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1','CI':'true'}
rows=[]; errors=[]
def run(cmd,cwd,env,ok=True):
 p=subprocess.run(list(map(str,cmd)),cwd=cwd,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=90)
 if ok and p.returncode: raise RuntimeError(f'{cmd}: {p.returncode}\n{p.stdout}\n{p.stderr}')
 return p

def suite(label):
 cmd=[str(root/label/'squeal')]
 if label=='stable': cmd=[node,str(root/'stable/dist/cli/squeal.mjs')]
 return cmd

def ci(label,cwd,env,*args):
 e=env|{'SQUEAL_CI_DIST':str(root/label/'dist'),'SQUEAL_RUNNER_HOST':str(root/label/'dist/cli/squeal.mjs')}
 return run(suite(label)+['ci',*args],cwd,e)

def write(cwd,path,data):
 f=cwd/path;f.parent.mkdir(parents=True,exist_ok=True);f.write_text(data)

def git(cwd,env,*args): return run(['git',*args],cwd,env).stdout.strip()

def commit(cwd,env):
 git(cwd,env,'add','.')
 git(cwd,env,'-c','user.name=Review','-c','user.email=review@example.invalid','commit','-qm','fixture')
 return git(cwd,env,'rev-parse','HEAD')

def kept(plan): return sorted((p['project'],f) for p in plan['projects'] for f in p['kept'])
def selected(plan): return sorted((p['project'],f['path']) for p in plan['projects'] for f in p['selected'])

def case(name,producer):
 with tempfile.TemporaryDirectory(prefix='glob-',dir=os.environ['TMPDIR']) as td:
  t=P(td);cwd=t/'repo';cwd.mkdir(); home=t/'home';home.mkdir()
  env=baseenv|{'HOME':str(home),'TMPDIR':str(t)}
  git(cwd,env,'init','-q')
  (cwd/'node_modules').mkdir();os.symlink(repo/'node_modules/vitest',cwd/'node_modules/vitest',target_is_directory=True)
  write(cwd,'.gitignore','node_modules/\n')
  write(cwd,'package.json','{"name":"glob-review","type":"module","private":true}')
  write(cwd,'src/a/one.js','export const value = 1;\n')
  write(cwd,'src/b/two.js','export const value = 2;\n')
  pattern="'./src/a/*.js'"; options='{eager:true}';prefix='./'
  if name=='recursive': pattern="'./src/a/**/*.js'"
  if name=='negative':pattern="['./src/a/*.js','!./src/a/excluded*.js']"
  if name=='twofolders':pattern="['./src/a/*.js','./src/b/*.js']"
  if name=='lazy':options='{}'
  code=f'const m=import.meta.glob({pattern},{options});\nexport const values=await Promise.all(Object.keys(m).sort().map(async k=>[k,(typeof m[k]==="function"?await m[k]():m[k]).value]));\n'
  if name=='imported':
   code=code.replace('./src/a/','./a/')
   write(cwd,'src/registry.js',code)
   testcode="import {values} from './src/registry.js';\n"
   expected=[['./a/one.js',1]]
  else:
   testcode=code
   expected=[['./src/a/one.js',1]]
   if name=='twofolders':expected.append(['./src/b/two.js',2])
  testcode+="import {it,expect} from 'vitest';it('membership and bytes',()=>expect(values).toEqual("+json.dumps(expected)+"));\n"
  write(cwd,'glob.test.js',testcode)
  write(cwd,'plain.test.js',"import {it,expect} from 'vitest';it('unrelated',()=>expect(1).toBe(1));\n")
  config="export default {test:{include:['*.test.js']}};\n"
  if name=='project': config="export default {test:{projects:[{test:{name:'first',include:['glob.test.js']}},{test:{name:'second',include:['glob.test.js','plain.test.js']}}]}};\n"
  write(cwd,'vitest.config.js',config)
  before=commit(cwd,env);time.sleep(3.1)
  parts=t/'parts';bundle=t/'bundle.gz'
  ci(producer,cwd,env,'record','--out',str(parts),'--',node,vt,'run','--update=none')
  exp=ci(producer,cwd,env,'export','--parts',str(parts),'--out',str(bundle))
  data=json.loads(gzip.decompress(bundle.read_bytes()));exported=[(f['project'],f['path']) for f in data['testFiles']]
  initial={}
  for selector in ['head','base','stable']:
   p=ci(selector,cwd,env,'select','--base',before,'--export',str(bundle));initial[selector]=json.loads(p.stdout)
  if producer=='head':
   assert kept(initial['head'])==kept(initial['base']),('no-loss-same',name,initial)
   assert len(kept(initial['head']))>=2,('no proof on unchanged head',name,exp.stdout,exp.stderr,exported,initial)
  write(cwd,'unrelated.txt','unrelated\n');unrelated=commit(cwd,env)
  plans={s:json.loads(ci(s,cwd,env,'select','--base',before,'--export',str(bundle)).stdout) for s in ['head','base']}
  if producer=='head': assert kept(plans['head'])==kept(plans['base']),('no-loss-unrelated',name,plans)
  if name=='remove':(cwd/'src/a/one.js').unlink()
  elif name=='rename':(cwd/'src/a/one.js').rename(cwd/'src/a/renamed.js')
  elif name=='change':write(cwd,'src/a/one.js','export const value = 9;\n')
  elif name=='negative':write(cwd,'src/a/new.js','export const value = 9;\n')
  elif name=='twofolders':write(cwd,'src/b/new.js','export const value = 9;\n')
  elif name=='recursive':write(cwd,'src/a/deep/new.js','export const value = 9;\n')
  else:write(cwd,'src/a/new.js','export const value = 9;\n')
  after=commit(cwd,env)
  force=t/'full.json';full=run([node,vt,'run','--reporter=json','--outputFile',str(force)],cwd,env,False)
  assert full.returncode==1,('forced oracle did not fail',name,full.stdout,full.stderr)
  report=json.loads(force.read_text());failed={P(f['name']).relative_to(cwd).as_posix() for f in report['testResults'] if f['status']=='failed'}
  assert 'glob.test.js' in failed,(name,report)
  outcomes={}
  for selector in ['head','base','stable']:
   p=ci(selector,cwd,env,'select','--base',before,'--export',str(bundle));plan=json.loads(p.stdout)
   skip={f for project,f in kept(plan)}; chosen=selected(plan)
   outcomes[selector]={'kept':kept(plan),'selected':chosen,'stderr':p.stderr,'full':plan['full']}
   if selector=='head' and producer!='base': assert not (failed&skip),('MISSED',producer,name,failed,plan)
  assert not (cwd/'.git/squeal/store.sqlite').exists(),'CI created live store'
  row={'case':name,'producer':producer,'header':data['header']['squealVersion'],'exported':exported,'initialKept':{s:kept(p) for s,p in initial.items()},'failed':sorted(failed),'outcomes':outcomes}
  rows.append(row);print(json.dumps(row),flush=True)

for producer in ['head','base','stable','legacy']:
 for name in (['imported'] if producer=='stable' else ['add','remove','rename','change','negative','lazy','twofolders','imported','project','recursive']):
  try:case(name,producer)
  except Exception as e:
   err={'producer':producer,'case':name,'error':str(e),'trace':traceback.format_exc()};errors.append(err);print(json.dumps(err),flush=True)
# Actual node:test record from beta.255 and preservation by head (pytest cannot be recorded by ci record).
try:
 with tempfile.TemporaryDirectory(prefix='node-',dir=os.environ['TMPDIR']) as td:
  t=P(td);cwd=t/'repo';cwd.mkdir();env=baseenv|{'HOME':str(t),'TMPDIR':str(t)};git(cwd,env,'init','-q')
  write(cwd,'squeal.config.json','{"nodeTest":[{"name":"node","include":["*.test.mjs"]}],"coverage":{"enabled":false}}')
  write(cwd,'package.json','{"type":"module"}')
  write(cwd,'one.test.mjs',"import test from 'node:test';test('works',()=>{});")
  before=commit(cwd,env);time.sleep(3.1)
  cmd='exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr one.test.mjs'
  ci('legacy',cwd,env,'record','--out',str(t/'parts'),'--','sh','-c',cmd)
  ci('legacy',cwd,env,'export','--parts',str(t/'parts'),'--out',str(t/'b.gz'))
  plan=json.loads(ci('head',cwd,env,'select','--base',before,'--export',str(t/'b.gz')).stdout)
  assert ('node','one.test.mjs') in kept(plan),plan
  print(json.dumps({'nodeLegacyKept':kept(plan)}),flush=True)
except Exception as e:errors.append({'node':str(e)});print(traceback.format_exc(),flush=True)
# Genuine pytest pass recorded and exported by the published beta.255 build.
try:
 with tempfile.TemporaryDirectory(prefix='pytest-',dir=os.environ['TMPDIR']) as td:
  t=P(td);cwd=t/'repo';cwd.mkdir();env=baseenv|{'HOME':str(t),'TMPDIR':str(t),'XDG_RUNTIME_DIR':str(t),'SQUEAL_RUNNER_HOST':str(root/'legacy/dist/cli/squeal.mjs')}
  git(cwd,env,'init','-q')
  write(cwd,'squeal.config.json',json.dumps({'pytest':[{'name':'py','include':['test_*.py'],'python':str(root/'venv/bin/python')}],'coverage':{'enabled':False}}))
  write(cwd,'test_one.py','def test_one():\n    assert 1 == 1\n')
  before=commit(cwd,env);time.sleep(3.1)
  try:
   run(suite('legacy')+['start'],cwd,env)
   result=run(suite('legacy')+['run','tests','--wait','20000'],cwd,env)
   print('PYTEST RUN',result.stdout,result.stderr,flush=True)
   run(suite('legacy')+['export','--out',str(t/'py.gz')],cwd,env)
   data=json.loads(gzip.decompress((t/'py.gz').read_bytes()))
   assert data['header']['squealVersion']=='0.2.0-beta.255',data['header']
   plan=json.loads(ci('head',cwd,env,'select','--base',before,'--export',str(t/'py.gz')).stdout)
   baseplan=json.loads(ci('base',cwd,env,'select','--base',before,'--export',str(t/'py.gz')).stdout)
   assert kept(plan)==kept(baseplan),(plan,baseplan)
   print(json.dumps({'pytestRealExport':{'headKept':kept(plan),'baseKept':kept(baseplan),'headReasons':plan['projects'][0]['reasons'],'baseReasons':baseplan['projects'][0]['reasons']}}),flush=True)
   # Isolate compatibility from the pre-existing missing-patterns fallback.
   for e in data['environments']: e['testPatterns']={'include':['test_*.py']}
   (t/'py-patterns.gz').write_bytes(gzip.compress(json.dumps(data).encode()))
   patternplan=json.loads(ci('head',cwd,env,'select','--base',before,'--export',str(t/'py-patterns.gz')).stdout)
   assert ('py','test_one.py') in kept(patternplan),patternplan
   print(json.dumps({'pytestSyntheticPatternsKept':kept(patternplan)}),flush=True)
  finally:run(suite('legacy')+['stop','--until-start'],cwd,env,False)
except Exception as e:errors.append({'pytest':str(e)});print(traceback.format_exc(),flush=True)
(root/'glob-results.json').write_text(json.dumps({'node':run([node,'--version'],repo,os.environ).stdout.strip(),'rows':rows,'errors':errors},indent=2))
print('GLOB SUMMARY',len(rows),'complete',len(errors),'errors',flush=True)
sys.exit(bool(errors))

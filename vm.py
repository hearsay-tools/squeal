import json,sys,os,time,pathlib,tempfile,subprocess as sp,sqlite3,shutil,traceback
P=pathlib.Path
ROOT=P.cwd();TMP=P(os.environ['TMPDIR']); node=shutil.which('node'); vt=(ROOT/'head'/'node_modules'/sys.argv[1]).resolve(); version=json.loads((vt/'package.json').read_text())['version']
def fixture(side,pool,mode):
 home=P(tempfile.mkdtemp(dir=TMP));root=home/'r';root.mkdir();plugin=(ROOT/side/'plugins/claude-code');bundle=plugin/'dist/cli/squeal.mjs';cmd=([node,str(bundle)] if side=='stable' else [str(ROOT/side/'rust/target/debug/squeal')]);log=home/'calls'
 env={'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(home),'XDG_CONFIG_HOME':str(home/'.config'),'XDG_CACHE_HOME':str(home/'.cache'),'XDG_DATA_HOME':str(home/'.local/share'),'XDG_RUNTIME_DIR':str(home),'GIT_CONFIG_NOSYSTEM':'1','GIT_NO_REPLACE_OBJECTS':'1','LANG':'C.UTF-8','CLAUDE_PLUGIN_ROOT':str(plugin),'CLAUDE_PLUGIN_DATA':str(home/'plugin-data'),'SQUEAL_RUNNER_HOST':str(bundle)}
 def put(path,data):
  p=root/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(data if isinstance(data,str) else json.dumps(data))
 def run(args,data=''):
  x=sp.run(args,cwd=root,env=env,input=data,capture_output=True,text=True,timeout=45);return x.returncode,(x.stdout+x.stderr).replace(str(home),'HOME').replace(str(ROOT),'SRC')
 def cli(*a):return run(cmd+list(a))
 try:
  put('.gitignore','node_modules\n');put('package.json',dict(name='fixture',private=True,type='module',devDependencies={'vitest':version}));put('node_modules/.package-lock.json',dict(name='fixture',lockfileVersion=3,packages={'node_modules/vitest':{'version':version}}));(root/'node_modules/vitest').symlink_to(vt,target_is_directory=True)
  put('squeal.config.json',{'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}})
  put('vitest.config.mjs',"export default {test:{pool:'"+pool+"',isolate:false,maxWorkers:2}};")
  n=24;deps=16
  for i in range(n):
   imports=''
   for j in range(deps):
    put(f'm{i}-{j}.mjs',f'export default {j}')
    imports+=f'import v{j} from "./m{i}-{j}.mjs";'
   expr='+'.join(f'v{j}' for j in range(deps))
   put(f'spec{i}.test.mjs',imports+f"import {{it,expect}} from 'vitest';import fs from 'node:fs';it('normal',()=>{{expect({expr}).toBe({sum(range(deps))});fs.appendFileSync('../calls','x')}});")
  for args in [['init','-qb','main'],['add','.'],['-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','demo']]:assert run(['git',*args])[0]==0
  started=cli('start');assert started[0]==0,started
  elapsed=[]
  for j in range(10):
   a=time.monotonic(); result=cli('run','--fast','--force','--wait','30000');t=time.monotonic()-a
   assert result[0]==0 and log.exists() and log.stat().st_size==n*(j+1),(result,log.stat().st_size if log.exists() else None)
   elapsed.append(round(t,4))
  print('PAIR',mode,side,elapsed,'warm',statistics.median(elapsed[2:]),flush=True)
  return elapsed[2:]
 finally:
  cli('stop','--until-start');shutil.rmtree(home,ignore_errors=True)
import statistics
values={'base':[],'head':[]}
for i in range(3):
 for side in [['base','head'],['head','base']][i%2]:values[side]+=fixture(side,'forks',i)
for side,v in values.items():print('COST',side,len(v),min(v),statistics.median(v),max(v))

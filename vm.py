import json,sys,os,time,pathlib,tempfile,subprocess as sp,sqlite3,shutil,traceback
P=pathlib.Path
ROOT=P.cwd();TMP=P(os.environ['TMPDIR']); node=shutil.which('node'); vt=(ROOT/'node_modules'/sys.argv[1]).resolve(); version=json.loads((vt/'package.json').read_text())['version']
def fixture(side,pool,mode):
 home=P(tempfile.mkdtemp(dir=TMP));root=home/'r';root.mkdir();plugin=(ROOT/('stable' if side=='stable' else '.')/'plugins/claude-code');bundle=plugin/'dist/cli/squeal.mjs';cmd=([node,str(bundle)] if side=='stable' else [str(ROOT/'rust/target/debug/squeal')]);log=home/'calls'
 env={'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(home),'XDG_CONFIG_HOME':str(home/'.config'),'XDG_CACHE_HOME':str(home/'.cache'),'XDG_DATA_HOME':str(home/'.local/share'),'XDG_RUNTIME_DIR':str(home),'GIT_CONFIG_NOSYSTEM':'1','GIT_NO_REPLACE_OBJECTS':'1','LANG':'C.UTF-8','CLAUDE_PLUGIN_ROOT':str(plugin),'CLAUDE_PLUGIN_DATA':str(home/'plugin-data'),'SQUEAL_RUNNER_HOST':str(bundle)}
 def put(path,data):
  p=root/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(data if isinstance(data,str) else json.dumps(data))
 def run(args,data=''):
  x=sp.run(args,cwd=root,env=env,input=data,capture_output=True,text=True,timeout=45);return x.returncode,(x.stdout+x.stderr).replace(str(home),'HOME').replace(str(ROOT),'SRC')
 def cli(*a):return run(cmd+list(a))
 def hook(h):
  c=[node,str(plugin/f'dist/{h}.mjs')] if side=='stable' else cmd+['hook','claude-code',h];return run(c,json.dumps(dict(session_id='case',source='startup',prompt='report',cwd=str(root),hook_event_name='SessionStart' if h=='session-start' else 'UserPromptSubmit')))
 def snap():
  with sqlite3.connect('file:'+str(root/'.git/squeal/store.sqlite')+'?mode=ro',uri=True) as db:
   q=lambda sql:db.execute(sql).fetchall()
   return dict(calls=log.read_text().splitlines() if log.exists() else [],obs=q("select key,substr(value,1,1000) from meta where key like 'observed.%'"),key=q('select substr(key,1,15), revision, pending from test_file_keys'),rows=q('select outcome,revision from results where check_id in (select id from checks where kind=\'test\')'),edges=q("select from_outcome,to_outcome,revision from transitions"))
 def wait(pred,sec):
  until=time.monotonic()+sec
  while time.monotonic()<until:
   if pred():break
   time.sleep(.15)
 moving=mode.endswith('-clock');name=[side,version,pool,mode];print('START',*name)
 mode=mode.split('-')[0];py=pool=='pytest';js=pool=='node';file='test_one.py' if py else 'one.test.mjs'
 def emit(step,res):print('ITEM',json.dumps([name,step,res,snap()]),flush=True)
 def named():return cli('run','tests',file,'--wait','3000' if moving else '7000')
 try:
  put('.gitignore','node_modules\n.pytest_cache\n__pycache__\ngenerated/\n');put('package.json',dict(name='fixture',private=True,type='module',devDependencies={'vitest':version}));put('node_modules/.package-lock.json',dict(name='fixture',lockfileVersion=3,packages={'node_modules/vitest':{'version':version}}));(root/'node_modules/vitest').symlink_to(vt,target_is_directory=True)
  put('squeal.config.json',{'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}})
  put('vitest.config.mjs',"export default {test:{include:['one.test.mjs'],pool:'"+pool+"',maxWorkers:1}};")
  put('template.txt','ok')
  if mode=='tracked':put('built.mjs','export default "ok"')
  if mode=='ignored':(root/'generated').mkdir()
  prefix={'ignored':"'.','generated'",'temp':"tmpdir()"}.get(mode,"'.'")
  test='''import {it,expect} from 'vitest';import fs from 'node:fs';import {tmpdir} from 'node:os';
it('row1122', async()=>{
 const out=['''+prefix+''','built.mjs'].join('/');
 fs.writeFileSync(out,'export default '+JSON.stringify(fs.readFileSync('template.txt','utf8')));
 const got=(await import(/* @vite-ignore */ out)).default;
 const want='ok';
 fs.appendFileSync('../calls',got+'->'+want+'\\n');
 expect(got,'Row1122Mismatch').toBe(want);
});'''
  if moving:test=test.replace("'utf8')));", "'utf8'))+' //'+process.hrtime.bigint());")
  controlcmd=[node,str(vt/'vitest.mjs'),'run',file]
  if js or py:
   (root/'vitest.config.mjs').unlink();shutil.rmtree(root/'node_modules');(root/'package.json').unlink()
   cfg=json.loads((root/'squeal.config.json').read_text());cfg['pytest' if py else 'nodeTest']=[dict(name='p',include=[file])];put('squeal.config.json',cfg)
  if js:
   test=test.replace("import {it,expect} from 'vitest'", "import it from 'node:test'").replace("expect(got,'Row1122Mismatch').toBe(want);", "if(got!==want)throw Error('Row1122Mismatch')")
   controlcmd=[node,'--test',file]
  if py:
   controlcmd=['.venv/bin/python','-m','pytest','-q',file]; put('.gitignore',(root/'.gitignore').read_text()+'.venv/\n'); (root/'.venv').symlink_to(ROOT/'venv',target_is_directory=True)
   output='generated/built.py' if mode=='ignored' else 'built.py'
   if mode=='tracked':(root/'built.mjs').unlink();put(output,'result="ok"')
   imp='generated.built' if mode=='ignored' else 'built'
   test="""from pathlib import Path
import time, importlib, json
def test_1196():
 Path('OUTPUT').write_text('result='+json.dumps(Path('template.txt').read_text())CLOCK)
 got=importlib.import_module('NAME').result
 want='ok'
 with open('../calls','a') as f: f.write(got+'->'+want+'\\n')
 assert got==want,'Row1122Mismatch'
""".replace('OUTPUT',output).replace('NAME',imp).replace('CLOCK',"+' #'+str(time.time_ns())" if moving else '')
  put(file,test)
  for args in [['init','-qb','main'],['add','.'],['-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','demo']]:assert run(['git',*args])[0]==0
  started=cli('start');assert started[0]==0,started
  registered=hook('session-start');assert registered[0]==0,registered
  emit('initial',named());time.sleep(1);emit('status1',cli('status','--full'))
  emit('repeat',named() if not moving else None);time.sleep(.6);emit('hook1',hook('user-prompt-submit'))
  print('GIT',*name,run(['git','status','--ignored','--short']), (home/'built.mjs').exists())
  put(file,test.replace("want='ok'","want='bad'"))
  wait(lambda:any(t[1]=='fail' for t in snap()['edges']),4)
  time.sleep(1);emit('auto',None);emit('delivery',hook('user-prompt-submit'));emit('status2',cli('status','--full'))
  emit('explicit',named());time.sleep(.6);emit('hook2',hook('user-prompt-submit'));emit('again',named() if not moving else None)
  cli('stop','--until-start');plain=run(controlcmd);control=plain[0]==1 and 'Row1122Mismatch' in plain[1]
  print('CONTROL',*name,control,plain[0],repr(plain[1][:1200]));assert control
 finally:
  cli('stop','--until-start');shutil.rmtree(home,ignore_errors=True)
failed=[]
for pool in sys.argv[2:]:
 for mode in (['ignored','untracked','tracked','ignored-clock'] if pool in ['node','pytest'] else ['ignored-clock','untracked-clock','tracked-clock']):
  for side in ['stable','beta']:
   try:fixture(side,pool,mode)
   except Exception as e:traceback.print_exc();failed.append((side,pool,mode))
print('INVALID',failed);assert not failed

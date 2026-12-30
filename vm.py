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
 moving=mode.endswith("-clock");template=mode.endswith("-template");name=[side,version,pool,mode];mode=mode.split("-")[0];print('START',*name)
 steps={}
 def emit(step,res):steps[step]=res;print('ITEM',json.dumps([name,step,res,snap()]),flush=True)
 def named():return cli('run','tests','one.test.mjs','--wait','12000')
 try:
  put('.gitignore','node_modules\ngenerated/\n');put('package.json',dict(name='fixture',private=True,type='module',devDependencies={'vitest':version}));put('node_modules/.package-lock.json',dict(name='fixture',lockfileVersion=3,packages={'node_modules/vitest':{'version':version}}));(root/'node_modules/vitest').symlink_to(vt,target_is_directory=True)
  put('squeal.config.json',{'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}})
  put('vitest.config.mjs',"export default {test:{include:['one.test.mjs'],pool:'"+pool+"',maxWorkers:1}};")
  good='export default "ok"';bad='export default "xx"';put('generator.mjs',good)
  if mode=='tracked':put('built.mjs','export default "ok"')
  if mode=='ignored':(root/'generated').mkdir()
  prefix={'ignored':"'.','generated'",'temp':"tmpdir()"}.get(mode,"'.'")
  test='''import value from './generator.mjs';import {it,expect} from 'vitest';import fs from 'node:fs';import {tmpdir} from 'node:os';
it('row1122', async()=>{
 const out=['''+prefix+''','built.mjs'].join('/');
 fs.writeFileSync(out,'export default '+JSON.stringify(value));
 const got=(await import(/* @vite-ignore */ out)).default;
 const want='ok';
 fs.appendFileSync('../calls',got+'->'+want+'\\n');
 expect(got,'Row1122Mismatch').toBe(want);
});'''
  if moving:test=test.replace("'utf8')));", "'utf8'))+' //'+process.hrtime.bigint());")
  put('one.test.mjs',test)
  for args in [['init','-qb','main'],['add','.'],['-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','demo']]:assert run(['git',*args])[0]==0
  started=cli('start');assert started[0]==0,started
  registered=hook('session-start');assert registered[0]==0,registered
  emit('initial',named());time.sleep(1);emit('status1',cli('status','--full'))
  emit('repeat',named());time.sleep(.6);emit('hook1',hook('user-prompt-submit'))
  print('GIT',*name,run(['git','status','--ignored','--short']), (home/'built.mjs').exists())
  # New checkout shares history, not the generated result.
  original=root; second=home/'other'; assert run(['git','worktree','add','--detach',str(second)])[0]==0
  root=second
  try:
   shutil.copytree(original/'node_modules',root/'node_modules',symlinks=True)
   put('generator.mjs',bad)
   if mode=='ignored':(root/'generated').mkdir()
   assert cli('start')[0]==0
   check=named();print('SECOND',pool,mode,check[0],repr(check[1][:650]));assert check[0]==1 and 'Row1122Mismatch' in check[1]
  finally:
   cli('stop','--until-start');root=original
  first=named();print('FIRST',pool,mode,first[0],repr(first[1][:220]));assert first[0]==0 and 'none runs again' in first[1]
  path='generated/built.mjs' if mode=='ignored' else 'built.mjs'
  # User rewrite of the generated module alone: same length and time. Must be noticed and rerun.
  count=len(snap()['calls']); prev=(root/path).stat();put(path,'export default "xx"'); os.utime(root/path,ns=(prev.st_atime_ns,prev.st_mtime_ns))
  wait(lambda:len(snap()['calls'])>count,7);time.sleep(.8); emit('userEdit',cli('status','--full'))
  assert len(snap()['calls'])>count and (root/path).read_text()=='export default "ok"'
  f=root/'generator.mjs';prev=f.stat();put('generator.mjs',bad);os.utime(f,ns=(prev.st_atime_ns,prev.st_mtime_ns))
  wait(lambda:any(t[1]=='fail' for t in snap()['edges']),7);time.sleep(1)
  emit('auto',None);emit('delivery',hook('user-prompt-submit'));emit('status2',cli('status','--full'))
  emit('explicit',named());emit('hook2',hook('user-prompt-submit'));emit('again',named())
  put('generator.mjs',good+';');wait(lambda:any(t[1]=='pass' for t in snap()['edges']),7);time.sleep(.8)
  emit('recovered',hook('user-prompt-submit'));emit('duplicate',hook('user-prompt-submit'));emit('status3',cli('status','--full'))
  assert steps['explicit'][0]==1 and steps['again'][0]==1 and 'Row1122Mismatch' in steps['delivery'][1] and 'Row1122Mismatch' not in steps['hook2'][1] and 'FAIL -> PASS' in steps['recovered'][1] and 'FAIL -> PASS' not in steps['duplicate'][1]
  put('generator.mjs',bad)
  cli('stop','--until-start');plain=run([node,str(vt/'vitest.mjs'),'run','one.test.mjs']);control=plain[0]==1 and 'Row1122Mismatch' in plain[1]
  print('CONTROL',*name,control,plain[0],repr(plain[1][:1200]));assert control
 finally:
  cli('stop','--until-start');shutil.rmtree(home,ignore_errors=True)
failed=[]
for pool in sys.argv[2:]:
 for mode in ['ignored','tracked']:
  for side in (['stable','beta'] if mode=='ignored-template' and pool=='vmThreads' else ['beta']):
   try:fixture(side,pool,mode)
   except Exception as e:traceback.print_exc();failed.append((side,pool,mode))
print('INVALID',failed);assert not failed

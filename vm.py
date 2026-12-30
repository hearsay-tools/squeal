import json,sys,os,time,pathlib,tempfile,subprocess as sp,sqlite3,shutil,traceback
P=pathlib.Path
ROOT=P.cwd();TMP=P(os.environ['TMPDIR']); node=shutil.which('node'); vt=(ROOT/'node_modules'/sys.argv[1]).resolve(); version=json.loads((vt/'package.json').read_text())['version']
inputs={
 'fs':('datum.txt','ok','bad',"fs.readFileSync('datum.txt','utf8')"),
 'list':('entries/extra.txt',None,'bad',"fs.readdirSync('entries').length===1?'ok':'bad'"),
 'child':('private.txt','ok','bad', '''execFileSync(process.execPath,['-e',"process.stdout.write(require('fs').readFileSync('private.txt','utf8'))"],{encoding:'utf8'})'''),
 'import':('computed.mjs',"export default 'ok'","export default 'bad'",'''(await import(/* @vite-ignore */ ['.','computed.mjs'].join('/'))).default'''),
 'generated':('built.mjs',None,"export default 'bad'", '''(await import(/* @vite-ignore */ ['.','built.mjs'].join('/'))).default''')}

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
 path,old,bad,expression=inputs[mode];name=[side,version,pool,mode];print('START',*name)
 try:
  put('.gitignore','node_modules\n');put('package.json',dict(name='fixture',private=True,type='module',devDependencies={'vitest':version}));put('node_modules/.package-lock.json',dict(name='fixture',lockfileVersion=3,packages={'node_modules/vitest':{'version':version}}));(root/'node_modules/vitest').symlink_to(vt,target_is_directory=True)
  put('squeal.config.json',{'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}})
  put('vitest.config.mjs',"export default {test:{include:['one.test.mjs'],pool:'"+pool+"',maxWorkers:1}};")
  if old is not None:put(path,old)
  if mode=='list':put('entries/one.txt','ok')
  build='''if(!fs.existsSync('built.mjs')) fs.writeFileSync('built.mjs',"export default 'ok'");''' if mode=='generated' else ''
  put('one.test.mjs', '''import {it,expect} from 'vitest';import fs from 'node:fs';import {execFileSync} from 'node:child_process';
it('row1122', async()=>{
 fs.appendFileSync('../calls','started\\n');
 '''+build+'''
 const got='''+expression+''';
 fs.appendFileSync('../calls',got+'\\n');
 expect(got,'Row1122Mismatch').toBe('ok');
});''')
  for args in [['init','-qb','main'],['add','.'],['-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','demo']]:assert run(['git',*args])[0]==0
  started=cli('start');assert started[0]==0,started
  registered=hook('session-start');initial=cli('run','tests','one.test.mjs','--wait','20000');print('INITIAL',*name,initial[0],initial[1][:650]);before=snap();print('BEFORE',*name,before);assert initial[0]==0 and 'ok' in before['calls'],initial
  assert (root/path).read_text()=="export default 'ok'";time.sleep(1);put(path,bad);wait(lambda: 'bad' in log.read_text(),8)
  if 'bad' in log.read_text():wait(lambda: any(t[1]=='fail' for t in snap()['edges']),6)
  time.sleep(.4);after=snap();print('AFTER',*name,after)
  delivery=hook('user-prompt-submit');status=cli('status','--full');print('TOLD',*name,delivery[0],delivery[1][:700],status[0],status[1][:900]);time.sleep(.4);last=snap()
  cli('stop','--until-start')
  plain=run([node,str(vt/'vitest.mjs'),'run','one.test.mjs']);control=plain[0]==1 and 'Row1122Mismatch' in plain[1]
  if not control:print('PLAIN',*name,plain[0],plain[1][:1300])
  print('ROW',*name,'obs',any(('entries/' if mode=='list' else path) in v for k,v in before['obs']),'calls',','.join(after['calls']),'transition',sum(t[1]=='fail' for t in after['edges']),'hook',('row1122' in delivery[1] or 'Row1122Mismatch' in delivery[1]),'status',('row1122' in status[1] or 'Row1122Mismatch' in status[1]),'currentPass',('all 1 test file current' in status[1] and 'Known failures: 0' in status[1]),'late',last['calls']!=after['calls'],'control',control,flush=True)
  assert control
 finally:
  cli('stop','--until-start');shutil.rmtree(home,ignore_errors=True)
failed=[]
for pool in sys.argv[2:]:
 for mode in ['generated']:
  for side in ['stable','beta']:
   try:fixture(side,pool,mode)
   except Exception as e:traceback.print_exc();failed.append((side,pool,mode))
print('INVALID',failed);assert not failed

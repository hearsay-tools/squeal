import os, tempfile, subprocess as sp, json, sqlite3, time
from pathlib import Path
exe=os.environ['EXE']
cmd=[os.environ['SQUEAL_BIN']] if exe=='rust' else ['node','--disable-warning=ExperimentalWarning', str(Path.cwd()/'stable/plugins/claude-code/dist/cli/squeal.mjs')]
print(cmd,sp.check_output(cmd+['--version'],timeout=10))
app=dict(name='unit',include=['a.check.mjs'])
prepared=dict(name='prepared',include=['b.check.mjs'],prepare={'command':['node','--version']})
base=dict(nodeTest=[app],baseline={'onStart':'lookup-then-run-missing'},coverage={'enabled':False})
manual=dict(name='suite',runner='nodeTest',at='manual')
def case(name,cfg):
 with tempfile.TemporaryDirectory(dir='/tmp') as td:
  home=Path(td); root=home/'repo'; root.mkdir(); marker=home/'marks'; marker.write_text('')
  env=dict(PATH=os.environ['PATH'],HOME=td,TMPDIR=td,CLAUDE_CODE_SESSION_ATTENDED='1',SQUEAL_NODE=os.environ['SQUEAL_NODE'],SQUEAL_RUNNER_HOST=str(Path.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'))
  def git(*args):sp.check_call(['git','-c','user.name=T','-c','user.email=t@example.org',*args],cwd=root,env=env,timeout=10)
  def cli(*args,stdin=''):
   run=cmd+list(args)
   if exe=='stable' and args[0]=='hook':run=cmd[:2]+[str(Path(cmd[2]).parent.parent/'session-start.mjs')]
   x=sp.run(run,cwd=root,env=env,input=stdin,text=True,capture_output=True,timeout=42)
   return x.returncode,(x.stdout or x.stderr).strip()
  def write(v): (root/'squeal.config.json').write_text(v if isinstance(v,str) else json.dumps(v))
  git('init','-q'); write(cfg)
  (root/'package.json').write_text('{}'); (root/'.gitignore').write_text('node_modules\n')
  for l in 'ab':(root/f'{l}.check.mjs').write_text(f"import test from 'node:test';import fs from 'node:fs';test('works',()=>fs.appendFileSync('{marker}','{l}'));\n")
  if name=='broken':
   (root/'node_modules').mkdir();(root/'node_modules/vitest').symlink_to((Path.cwd()/'node_modules/vitest').resolve())
   (root/'v.test.mjs').write_text(f"import {{test}} from 'vitest';import fs from 'node:fs';test('works',()=>fs.appendFileSync('{marker}','v'));\n")
  git('add','.');git('commit','-qm','initial')
  def snap(label):
   rc,raw=cli('status','--json'); s=json.loads(raw) if raw.startswith('{') else {}
   try:
    with sqlite3.connect(f'file:{root}/.git/squeal/store.sqlite?mode=ro',uri=True) as db:
     paths=db.execute('select path from test_file_keys order by path').fetchall()
   except Exception as e:paths=str(e)
   txt=cli('status','--notes')[1]; note=[l for l in txt.splitlines() if 'prepare command' in l or ': squeal.config.json' in l]
   h=cli('hook','claude-code','session-start',stdin=json.dumps(dict(cwd=str(root),session_id=label,hook_event_name='SessionStart',source='startup')))[1]
   print("FALLBACK",exe,label,s.get("configFallback"),[l for l in txt.splitlines() if l.startswith("Config")][:1],h[:550])
   print('CASE',exe,label,rc,paths,'ran',marker.read_text(),'policy',s.get('configProblems'),s.get('ignoredConfig'),'notes',note,'hook', 'Not applied:' in h, 'prepare command' in h, 'does not load' in h, repr(h[-420:]))
  try:
   rc,out=cli('start');print('START',exe,name,rc,out[:320] if rc else '')
   time.sleep(.8); snap(name)
   if name=='unknown' and not rc:
    cli('stop');cli('start');time.sleep(.6);snap('restart')
   if name in ['valid','manual','mixed'] and not rc:
    for tag,v in [('unparsed','{'),('fixed',cfg)]:
     write(v);time.sleep(1.2);print("BEFORE",exe,name,tag,marker.read_text())
     with (root/'a.check.mjs').open('a') as f:f.write('// '+tag+'\n')
     time.sleep(1.2);snap(name+'-'+tag)
   if name=="only":print("CHECKPOINT",exe,cli("run","--all","--wait","10000"))
   if name=='broken':
    cli('run','--all','--wait','5000');snap('broken-run');write(base);time.sleep(2);snap('repaired')
  finally:cli('stop')
for name,extra in dict(valid={},unknown={'oops':2},nested={'runner':{'oops':False}},wrong={'runner':1},value={'runner':{'tierSize':0}},env={"env":{"allowlist":123}},inputs={'inputs':{'a.check.mjs':1}},runtime={'runtimeFiles':[{}]},node={'nodeTest':[app,{'name':3}]},store={'store':{'retentionDays':'bad'}},remote={'remote':{'allowed':1}},manual={'checks':[manual],'oops':2},badmanual={'checks':[dict(manual,limits={'maxParallel':0})]},badat={'checks':[dict(manual,at='soon')]},badpattern={'checks':[dict(manual,tests=['a.check.mjs',False])]},mixed={'nodeTest':[app,prepared]},only={'nodeTest':[prepared]},broken='{').items():
 try:case(name,base|extra if type(extra)==dict else extra)
 except Exception as e: print('ERR',name,e)

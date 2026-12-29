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
  (root/'.gitignore').write_text('one.dat\ntwo.dat\n')
  for n in ['one.dat','two.dat']:(root/n).write_text(n)
  (root/'a.check.mjs').write_text("""import test from 'node:test'; import fs from 'node:fs';
  test('fresh',()=>{let second=fs.existsSync('../flag');
  fs.appendFileSync('../marks','x');
  fs.readFileSync(second?'two.dat':'one.dat');
  if(second)throw Error('fresh failure')});""")
  git('add','.');git('commit','-qm','initial')
  def probe(label, args):
   code,out=cli(*args)
   with sqlite3.connect(f'file:{root}/.git/squeal/store.sqlite?mode=ro',uri=True) as db:
    record=db.execute("select value from meta where key like 'ignored-reads:%'").fetchall()
    ids=db.execute("select id,end_state from checkpoints").fetchall()
   print('CASE',exe,name,label,code,marker.read_text(),record,ids,out[-1300:].replace('\n',' '))
  try:
   probe('first',['warmup']);(home/'flag').touch();probe('second',['warmup']);probe('force',['run','--all','--force','--wait','20000']);(home/'flag').unlink();probe('setup',['setup','--yes','--harness','none','--block','none','--no-trust'])
  finally:cli('stop')
for observe in [False,True]:case(str(observe),dict(base, baseline={'onStart':'lookup-only'},slow={'include':['a.check.mjs']},observe={'runtimeInputs':observe}))

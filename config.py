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
  (root/'elsewhere').mkdir(); (root/'present.txt').touch()
  git('add','.');git('commit','-qm','initial')
  def notes(label):
   print("START",label,cli("start")[0])
   print('CASE',exe,label,cli('run','--all','--wait','20000')[0],cli('status','--notes')[1][:1800].replace('\n',' '))
  try:
   notes('first');cli('stop');notes('restart')
   (root/'missing.dat').touch();(root/'skip.txt').touch();notes('matched')
   write(dict(base, inputs=['testdata/**']));notes('config')
   (root/'testdata').mkdir();(root/'testdata/x').touch();notes('match-live');cli('stop');notes('match-restart')
  finally:cli('stop')
case('inputs',dict(base,nodeTest=[app,dict(name='other',cwd='elsewhere',include=['*.mjs'])],inputs={'a.check.mjs':['*.txt','!skip.txt','!*.mjs','missing.dat'],'y.check.mjs':['missing.dat'],'elsewhere/**':['*.txt']}))

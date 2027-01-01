import json, tempfile, subprocess as sp, shutil, os, time
from pathlib import Path
T=Path(os.environ['TMPDIR']); node=Path(shutil.which('node')).parent; pnpm=Path(shutil.which('pnpm')).parent
class Project:
 def __init__(self,label,runner,remote):
  self.base=B=Path(tempfile.mkdtemp(dir=T,prefix='fx'))
  self.runner=runner; self.remote=remote; self.home=H=B/'h';self.root=P=B/'p';self.log=B/'runs';self.log.touch()
  self.label=label;self.tag=label+' '+runner+' '+('away' if remote else 'local')
  self.cli=T/(label+'-pkg')/'bin/squeal'
  for d in [H/'.config/squeal',H/'r',P,B/'t',B/'s']:d.mkdir(mode=0o700,parents=True)
  self.env=dict(HOME=str(H),LANG='C.UTF-8',PATH=f'{H}:{node}:{pnpm}:/usr/bin:/bin',TMPDIR=str(B/'t'),XDG_RUNTIME_DIR=str(B/'s'),GIT_CONFIG_NOSYSTEM='1',**{f'GIT_{a}_{b}':'review@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
  if remote:
   (H/'ssh').write_text('#!/bin/sh\nset -eu\nHOME="${0%/*}/r"\nexport HOME\ncd "$HOME"\nfor cmd;do :;done\nexec sh -c "$cmd"\n');(H/'ssh').chmod(0o755)
   route=dict(target='loop',runners=[runner],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))
   (H/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(P):route})))
  self.put('package.json',json.dumps(dict(name='fixture',private=True,type='module',packageManager=os.environ['PNPM'],devDependencies={'vitest':'5.0.3'} if runner=='vitest' else {})))
  self.put('.gitignore','node_modules\n.tmp\n'); self.put('squeal.config.json','{}')
  if runner=='vitest':self.put('vitest.config.mjs',"export default {test:{include:['test/*.test.mjs']}}\n")
 def put(self,name,text):
  dest=self.root/name;dest.parent.mkdir(exist_ok=True,parents=True);dest.write_text(text)
 def run(self,*a,cwd=None,check=False):
  r=sp.run(a,cwd=cwd or self.root,env=self.env,text=True,capture_output=True,timeout=140)
  if r.returncode and check:raise ValueError((a,r.returncode,r.stdout[-800:],r.stderr[-800:]))
  return r
 def start(self):
  self.run('pnpm','install','--no-frozen-lockfile','--ignore-scripts',check=True)
  for a in [('init','-q','-b','main'),('add','-A'),('commit','-qm','seed')]:self.run('git',*a,check=True)
  self.run(self.cli,'start',check=True)
 def stop(self):
  r=self.run(self.cli,'stop'); print('STOP',self.tag,r.returncode,flush=True)
 def status(self):
  r=self.run(self.cli,'status','test','--json')
  try:return {Path(v['path']).name.split('.')[0]:v['verdict'] for v in json.loads(r.stdout)['selection']['testFiles'] if 'path' in v}
  except Exception:return {}
 def debug(self):
  print('DIAG',self.tag,self.run(self.cli,'status','--full').stdout[:1850],flush=True)
  for l in (self.root/'.git/squeal/logs').glob('*.log'):print(l.name,l.read_text()[-800:])
 def runs(self):return self.log.read_text().splitlines()
 def logger(self,name):return f"fs.appendFileSync('{self.log}',(process.cwd()==='{self.root}'?'L':'R')+'{name}\\n');"

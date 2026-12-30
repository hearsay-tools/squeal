"""Throwaway S5 comparison: summary publication and feed-delivery telemetry."""
import argparse,json,os,shutil,subprocess,tempfile,time
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('stable');p.add_argument('beta');p.add_argument('out');a=p.parse_args()
base=Path(tempfile.mkdtemp(prefix='messages-aux-',dir=os.environ['TMPDIR']));out=Path(a.out);out.mkdir(parents=True,exist_ok=True);rows=[]
try:
 for side,entry in [('stable',a.stable),('beta',a.beta)]:
  home=base/side/'home';tmp=base/side/'tmp';root=base/side/'repo'
  for d in [home,tmp,root,home/'run']:d.mkdir(parents=True,exist_ok=True)
  env={'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(tmp),'XDG_RUNTIME_DIR':str(home/'run'),'XDG_CONFIG_HOME':str(home/'.config'),'XDG_CACHE_HOME':str(home/'.cache'),'XDG_DATA_HOME':str(home/'data'),'LANG':'C.UTF-8','GIT_CONFIG_NOSYSTEM':'1','GIT_NO_REPLACE_OBJECTS':'1','CLAUDE_PLUGIN_DATA':str(home/'plugin')}
  env['CLAUDE_PLUGIN_ROOT']=str(Path(entry).resolve().parents[2] if side=='stable' else Path(entry).resolve().parents[1]);os.chmod(home/'run',0o700)
  cmd=['node',str(Path(entry).resolve())] if side=='stable' else [str(Path(entry).resolve())]
  def call(label,args,other=None):
   r=subprocess.run((other or cmd)+args,cwd=root,env=env,text=True,capture_output=True,timeout=25)
   row={'side':side,'label':label,'args':args,'code':r.returncode,'stdout':r.stdout.replace(str(base),'<fixture>'),'stderr':r.stderr.replace(str(base),'<fixture>')};rows.append(row);print(json.dumps(row),flush=True);return row
  def meta(label):
   # Each store read opens and closes in its own short, read-only process.
   script="import json,sqlite3; c=sqlite3.connect('file:.git/squeal/store.sqlite?mode=ro',uri=True); print(json.dumps(c.execute(\"SELECT key,value FROM meta WHERE key LIKE 'feed-delivered:%' OR key LIKE 'edit-timings:%' OR key LIKE 'rekeyed.%' ORDER BY key\").fetchall())); c.close()"
   call(label,['-c',script],['python3'])
  for args in [['init','-qb','main'],['config','user.name','Probe'],['config','user.email','probe@example.invalid']]:subprocess.run(['git']+args,cwd=root,env=env,check=True,capture_output=True)
  config={'nodeTest':[{'name':'unit','include':['*.test.cjs']}],'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
  (root/'package.json').write_text('{"name":"probe","private":true}');(root/'squeal.config.json').write_text(json.dumps(config));(root/'x.test.cjs').write_text("require('node:test')('one',()=>{});\n")
  for args in [['add','.'],['commit','-qm','fixture']]:subprocess.run(['git']+args,cwd=root,env=env,check=True,capture_output=True)
  try:
   call('start',['start']);smoke=call('smoke',['run','--all','--wait','12000']);snap=call('smoke-status',['status','--full','--json']);assert smoke['code']==0 and json.loads(snap['stdout'])['available'];print('SMOKE_EXECUTED '+side,flush=True)
   meta('feed-before');time.sleep(20);meta('feed-after')
   (root/'py/tests').mkdir(parents=True);(root/'py/tests/test_a.py').write_text('def test_a():\n    assert True\n')
   config.pop('nodeTest');config['containers']={'a':{'image':'squeal-test/a'},'b':{'image':'squeal-test/b'}}
   for target in ['a','b',None]:
    project={'name':'py','cwd':'py','include':['tests/test_*.py']}
    if target:project['container']=target
    config['pytest']=[project];(root/'squeal.config.json').write_text(json.dumps(config));time.sleep(3)
    call('container-'+str(target),['status','--full','--json'])
  finally:call('stop',['stop'])
finally:
 (out/'observations.json').write_text(json.dumps(rows,indent=2)+'\n');shutil.rmtree(base)

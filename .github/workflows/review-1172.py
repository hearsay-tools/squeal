import os,sys,json,subprocess,shutil,tempfile,time,pathlib,sqlite3,statistics,traceback
P=pathlib.Path
BIN,HEAD,STABLE=map(P,sys.argv[1:]); TMP=P(os.environ['TMPDIR']); NODE=shutil.which('node')
COMMANDS={'head':[str(BIN/'head')],'base':[str(BIN/'base')],'stable':[NODE,'--disable-warning=ExperimentalWarning',str(STABLE/'plugins/claude-code/dist/cli/squeal.mjs')]}
PASS="import test from 'node:test';import {appendFileSync} from 'node:fs';test('works',()=>appendFileSync('./calls','x'));\n"
DEP="import 'example';\n"+PASS
CONFIG={'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}
def emit(**k): print(json.dumps(k),flush=True)
def write(root,name,text):
 p=root/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text if isinstance(text,str) else json.dumps(text))
def sh(cmd,cwd=None,env=None,timeout=60):
 try:
  r=subprocess.run(cmd,cwd=cwd,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=timeout);return r.returncode,r.stdout
 except subprocess.TimeoutExpired as e:return 124,str(e.stdout)
class Repo:
 def __init__(self,version,name,manifest=None,source=PASS):
  self.version=version;self.name=name;self.home=P(tempfile.mkdtemp(prefix='r-',dir=TMP));self.root=self.home/'repo';self.root.mkdir()
  self.env=dict(os.environ,HOME=str(self.home),TMPDIR=str(self.home),XDG_RUNTIME_DIR=str(self.home),SQUEAL_RUNNER_HOST=str(HEAD/'plugins/claude-code/dist/cli/squeal.mjs'))
  sh(['git','init','-q',str(self.root)],env=self.env)
  write(self.root,'.gitignore','node_modules\ncalls\n*.log\n')
  write(self.root,'squeal.config.json',CONFIG);write(self.root,'x.test.mjs',source)
  if manifest is not None:write(self.root,'package.json',manifest)
 def commit(self):
  sh(['git','add','.'],self.root,self.env);sh(['git','-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'],self.root,self.env)
 def cli(self,*args,timeout=25):
  code,out=sh(COMMANDS[self.version]+list(args),self.root,self.env,timeout)
  with (self.home/'commands.log').open('a') as f:f.write(json.dumps([args,code,out])+'\n')
  return code,out
 def install(self,where='',lock='node_modules/.package-lock.json'):
  d=self.root/where;write(d,lock,{'lockfileVersion':3,'packages':{}})
  write(d,'node_modules/example/package.json',{'name':'example','version':'1.0.0','main':'index.js'})
  write(d,'node_modules/example/index.js','module.exports=1;')
 def calls(self):return len((self.root/'calls').read_text()) if (self.root/'calls').exists() else 0
 def summary(self):
  code,out=self.cli('status','--json');
  try:j=json.loads(out)
  except:j={'parseError':out[:800]}
  return {'code':code,'awaitingInstall':j.get('awaitingInstall'), 'calls':self.calls(),'status':j}
 def run(self):
  self.commit();self.cli('start');code,out=self.cli('run','tests','--wait','4000',timeout=12)
  return {'code':code,'calls':self.calls(),'output':out[-2500:],'status':self.summary()}
 def close(self):
  self.cli('stop','--until-start',timeout=12)
  # Only processes started in this isolated home, never shared installations.
  for p in (self.root/'.git/squeal').glob('*pid*'):pass
  shutil.rmtree(self.home,ignore_errors=True)
def layouts():
 return ['no-deps','npm','optional-other-os','peer-only','bundled','workspace-hoisted','workspace-local','file','link','git','types-only','omit-dev','no-lock','nested','python-beside','pnpm-isolated','pnpm-hoisted','pnpm-global','yarn-pnp','bun','overrides']
def setup(r,name):
 root=r.root
 if name=='no-deps':return
 if name=='peer-only':write(root,'package.json',{'peerDependencies':{'example':'1'}});return
 if name=='nested':
  write(root,'nested/package.json',{'dependencies':{'example':'1'}});r.install('nested');return
 if name=='python-beside':write(root,'python/test_ok.py','def test_ok(): assert True\n');return
 if name=='no-lock':
  write(root,'package.json',{'dependencies':{'example':'1'}});r.install();(root/'node_modules/.package-lock.json').unlink();return
 if name=='workspace-local':
  write(root,'package.json',{'workspaces':['packages/*']});write(root,'packages/a/package.json',{'dependencies':{'example':'1'}});r.install('packages/a');return
 if name=='workspace-hoisted':
  write(root,'package.json',{'workspaces':['packages/*']});write(root,'packages/a/package.json',{'dependencies':{'example':'1'}});r.install();return
 manifest={'dependencies':{'example':'1'}}
 if name=='optional-other-os':manifest={'optionalDependencies':{'example':'1'}}
 if name=='types-only':manifest={'devDependencies':{'@types/example':'1'}}
 if name=='omit-dev':manifest={'dependencies':{'example':'1'},'devDependencies':{'absent-dev':'1'}}
 if name=='bundled':manifest['bundledDependencies']=['example']
 if name in ['file','link','git']:manifest['dependencies']['example']={'file':'file:vendor/example','link':'link:vendor/example','git':'git+https://example.org/example.git#123'}[name]
 if name=='overrides':manifest['overrides']={'example':'1'}
 write(root,'package.json',manifest);r.install()
 if name=='optional-other-os':shutil.rmtree(root/'node_modules/example')
 if name.startswith('pnpm-'):
  (root/'node_modules/.package-lock.json').unlink();write(root,'pnpm-lock.yaml','lockfileVersion: \'9.0\'\n')
  if name=='pnpm-isolated':write(root,'node_modules/.pnpm/lock.yaml','lockfileVersion: \'9.0\'\n')
  elif name=='pnpm-hoisted':
   write(root,'.npmrc','node-linker=hoisted\n');write(root,'node_modules/.pnpm/lock.yaml','lockfileVersion: \'9.0\'\n')
  else:
   write(root,'.npmrc','enable-global-virtual-store=true\n');write(root,'node_modules/.pnpm/lock.yaml','lockfileVersion: \'9.0\'\n')
 if name=='yarn-pnp':
  (root/'node_modules/.package-lock.json').unlink();write(root,'.pnp.cjs','module.exports={};');write(root,'.yarn/install-state.gz','state')
 if name=='bun':(root/'node_modules/.package-lock.json').unlink();write(root,'bun.lock','{}')
def ordinary():
 for name in layouts():
  for v in COMMANDS:
   r=Repo(v,name)
   try:setup(r,name);result=r.run();emit(kind='layout',layout=name,version=v,**result)
   except Exception as e:emit(kind='error',layout=name,version=v,error=traceback.format_exc())
   finally:r.close()
def wrong():
 for name in ['absent','empty','wrong-lock','one-missing','dead-link','scoped-empty']:
  for location in ['inside','beside']:
   for v in COMMANDS:
    r=Repo(v,name,{'dependencies':{'example':'2'}},DEP)
    try:
     # Actual linked worktree, inside or beside its main checkout. Parent has a different package.
     old=r.root;r.commit();main=r.home/'main';old.rename(main)
     r.root=main/'linked' if location=='inside' else r.home/'linked'
     sh(['git','worktree','add','--detach',str(r.root),'HEAD'],main,r.env)
     ancestor=r.root.parent;write(ancestor,'node_modules/example/package.json',{'name':'example','version':'1.0.0','main':'index.js'});write(ancestor,'node_modules/example/index.js','module.exports=1;')
     if name=='empty':(r.root/'node_modules').mkdir()
     if name in ['wrong-lock','one-missing','dead-link','scoped-empty']:
      write(r.root,'node_modules/.package-lock.json',{'lockfileVersion':3,'packages':{'node_modules/example':{'version':'2.0.0'}}})
     if name=='one-missing':write(r.root,'node_modules/other/index.js','module.exports=1;')
     if name=='dead-link':os.symlink('gone',r.root/'node_modules/example')
     if name=='scoped-empty':(r.root/'node_modules/@scope').mkdir()
     npm_code,npm_out=sh(['npm','test','--','--runInBand'],r.root,r.env,5) if False else sh([NODE,'--test','x.test.mjs'],r.root,r.env,5)
     (r.root/'calls').unlink(missing_ok=True)
     result=r.run();emit(kind='wrong',scenario=name,location=location,version=v,plain=npm_code,**result)
    except:emit(kind='error',scenario=name,version=v,error=traceback.format_exc())
    finally:r.close()
def catchup():
 for v in COMMANDS:
  r=Repo(v,'catchup',{'dependencies':{'example':'1'}},DEP)
  try:
   r.commit();r.cli('start');before=r.cli('run','tests','--wait','1000')
   r.install();start=time.monotonic()
   while time.monotonic()-start<15 and r.calls()==0:time.sleep(.1)
   installed=r.calls();time.sleep(2);after=r.calls();emit(kind='catchup',version=v,initial=before,afterInstall=installed,afterQuiet=after,status=r.summary())
  finally:r.close()
def actual():
 for layout in ['npm','npm-omit','pnpm-isolated','pnpm-hoisted','pnpm-global']:
  for v in COMMANDS:
   r=Repo(v,'actual-'+layout,{'dependencies':{'example':'file:./vendor/example'}})
   try:
    write(r.root,'vendor/example/package.json',{'name':'example','version':'1.0.0','main':'index.js'});write(r.root,'vendor/example/index.js','module.exports=1;')
    if layout=='npm-omit':write(r.root,'package.json',{'dependencies':{'example':'file:./vendor/example'},'devDependencies':{'missing':'file:./vendor/example'}})
    if layout.startswith('pnpm'):
     write(r.root,'.npmrc',{'pnpm-isolated':'node-linker=isolated\n','pnpm-hoisted':'node-linker=hoisted\n','pnpm-global':'enable-global-virtual-store=true\n'}[layout]);cmd=['pnpm','install','--ignore-scripts']
    else:cmd=['npm','install','--ignore-scripts']+(['--omit=dev'] if layout=='npm-omit' else [])
    code,out=sh(cmd,r.root,r.env,90);result=r.run();emit(kind='actual',layout=layout,version=v,installCode=code,installLog=out[-1000:],**result)
   except:emit(kind='error',layout=layout,version=v,error=traceback.format_exc())
   finally:r.close()
if __name__=='__main__':
 emit(kind='identity',node=sh([NODE,'--version']),platform=sys.platform,head=sh(['git','rev-parse','HEAD'],HEAD))
 ordinary();wrong();catchup();actual()

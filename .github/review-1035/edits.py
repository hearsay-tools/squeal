import os,json,time,subprocess as sp,pathlib as P,tempfile,hashlib,signal
W=P.Path.cwd();C=W/'candidate' if (W/'candidate').exists() else W;B=W/'base';OUT=W/'evidence';OUT.mkdir(exist_ok=True)
def emit(**x):print(json.dumps(x),flush=True)
def cmd(a,cwd,env,timeout=80):
 t=time.monotonic()
 try:
  r=sp.run([str(x) for x in a],cwd=cwd,env=env,text=True,stdout=sp.PIPE,stderr=sp.PIPE,timeout=timeout);return dict(code=r.returncode,out=r.stdout,err=r.stderr,ms=round(1000*(time.monotonic()-t)))
 except sp.TimeoutExpired:return dict(code=124,out='',err='harness timeout',ms=round(1000*(time.monotonic()-t)))
class Fixture:
 def __init__(self,tag,major):
  self.tag,self.major=tag,major;self.d=P.Path(tempfile.mkdtemp(prefix='jest-edits-',dir='/tmp'));self.root=self.d/'repo';self.root.mkdir();self.home=self.d/'home';self.home.mkdir(mode=0o700);self.calls=[];self.binary=W/'bins'/tag;self.tree=C if tag=='head' else B
  deps=P.Path(os.environ[f'JEST_{major}']);self.jest=deps/'node_modules/jest/bin/jest.js';(self.root/'node_modules').symlink_to(deps/'node_modules',target_is_directory=True)
  self.env={'PATH':os.environ['PATH'],'HOME':str(self.home),'TMPDIR':str(self.home),'XDG_RUNTIME_DIR':str(self.home),'SQUEAL_RUNNER_HOST':str(self.tree/'plugins/claude-code/dist/cli/squeal.mjs'),'CI':'1','GIT_NO_REPLACE_OBJECTS':'1'}
  self.write('.gitignore','node_modules/\n');self.write('package.json','{"type":"commonjs"}');self.write('squeal.config.json',json.dumps({'jest':[{'name':'app','config':'jest.config.cjs'}],'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'interrupt':{'onRegression':False}}));self.write('jest.config.cjs',"module.exports={testMatch:['<rootDir>/*.test.cjs'],setupFiles:['<rootDir>/setup.cjs'],testEnvironment:'node',maxWorkers:2};")
  self.setup(False);self.dependency(True)
  for i in range(3):self.test(i,True)
  self.git(['init','-q']);self.git(['add','.']);self.git(['-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'])
 def write(self,p,s):(self.root/p).write_text(s)
 def git(self,a):return cmd(['git']+a,self.root,self.env)
 def setup(self,broken):self.write('setup.cjs',"const fs=require('fs');const v=require('./only-setup.cjs');if(v!==1)throw Error('setup dependency');"+("throw Error('setup broken');" if broken else ""))
 def dependency(self,good):self.write('only-setup.cjs','module.exports='+('1' if good else '0')+';')
 def test(self,i,good):self.write(f't{i}.test.cjs',"test('value',()=>{expect("+('1' if good else '0')+").toBe(1)});\n"+'//'+'-'*(100*(3-i))+'\n')
 def cli(self,a):
  r=cmd([self.binary]+a,self.root,self.env);self.calls.append(dict(args=a,**r));return r
 def judge(self):
  output=self.d/'plain.json';r=cmd(['node',self.jest,'--runInBand','--no-cache','--json','--outputFile',output],self.root,self.env)
  if not output.exists():raise Exception('plain Jest produced no result '+str(r))
  data=json.loads(output.read_text());states={P.Path(x['name']).name:('pass' if x['status']=='passed' else 'fail') for x in data['testResults']}
  if len(states)!=3:raise Exception('plain Jest wrong test count '+str(data))
  return states,r
 def check(self,step,event):
  settled=self.cli(['status','--wait','12000','--json']);states={};raw={}
  for i in range(3):
   name=f't{i}.test.cjs';r=self.cli(['status','--wait','12000',name,'--json']);raw[name]=r
   try:states[name]=json.loads(r['out'])['wait']['result']
   except:states[name]='unverified'
  plain,judge=self.judge();wrong={f:[v,plain[f]] for f,v in states.items() if v in ['pass','fail'] and v!=plain[f]};unverified={f:v for f,v in states.items() if v not in ['pass','fail']}
  emit(type='edit',tag=self.tag,major=self.major,step=step,event=event,states=states,plain=plain,wrong=wrong,unverified=unverified,settled=settled,raw=raw,judge=judge)
  return wrong,unverified
 def save(self):
  p=OUT/f'run2-{self.tag}-{self.major}';p.mkdir(exist_ok=True);(p/'calls.json').write_text(json.dumps(self.calls,indent=2))
 def close(self):self.cli(['stop','--until-start'])
def cell(tag,major):
 f=Fixture(tag,major)
 try:
  start=f.cli(['start']);emit(type='edit_start',tag=tag,major=major,result=start)
  if start['code']!=0:raise Exception(start)
  f.check(-1,'baseline');wrong=0;unknown=0
  for step in range(42):
   event=['break-setup','repair-setup','break-setup-dependency','repair-setup-dependency','break-following-test','repair-following-test'][step%6]
   if event=='break-setup':f.setup(True)
   elif event=='repair-setup':f.setup(False)
   elif event=='break-setup-dependency':f.dependency(False)
   elif event=='repair-setup-dependency':f.dependency(True)
   elif event=='break-following-test':f.test(1,False)
   else:f.test(1,True)
   bad,pending=f.check(step,event);wrong+=len(bad);unknown+=len(pending)
  f.save();emit(type='edit_summary',tag=tag,major=major,edits=42,wrong=wrong,unverified=unknown)
 finally:f.close()
if __name__=='__main__':
 for major in [29,30]:
  for tag in ['head','base']:
   try:cell(tag,major)
   except Exception as e:emit(type='edit_error',tag=tag,major=major,error=repr(e))

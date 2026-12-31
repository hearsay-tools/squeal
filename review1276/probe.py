import sys,os,time,tempfile,json,subprocess as sp,threading,traceback,concurrent.futures as cf
from pathlib import Path as P
T=P(os.environ['TMPDIR']);src=P.cwd();host=src/'plugins/claude-code/dist/cli/squeal.mjs';clock=time.monotonic
out=(T/'observations.jsonl').open('w',buffering=1);lock=threading.Lock()
GOOD="export default {test:{cache:false,include:['*.spec.mjs']}};"
SSH='''#!/bin/sh
set -eu
for cmd;do :;done
echo ssh >> "$HOME/ssh.log"
export HOME="$HOME/there"
mkdir -p "$HOME"; cd "$HOME";exec sh -c "$cmd"
'''
class Trial:
 def __init__(self,side,v,kind,remote):
  self.tag=f'{side}-{v}-{kind}-'+('remote' if remote else 'local');self.kind=kind;self.remote=remote;self.cli=T/'bins'/side;self.node=P(os.environ['N'+str(v)]);self.start=clock()
  self.d=d=P(tempfile.mkdtemp(dir=T,prefix='once'));self.r=r=d/'repo';r.mkdir();b=d/'bin';b.mkdir();self.log=d/'trace';self.label='setup';self.files=['v.spec.mjs'];self.config=r/'vitest.config.mjs';self.config.write_text(GOOD)
  self.env=dict(HOME=str(d),TMPDIR=str(d),XDG_RUNTIME_DIR=str(d),PATH=str(b)+':'+str(self.node.parent)+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(host),NO_COLOR='1',CLAUDE_CODE_SESSION_ATTENDED='1')
  (b/'ssh').write_text(SSH);(b/'ssh').chmod(0o700)
  (r/'package.json').write_text('{"type":"module"}');(r/'.gitignore').write_text('node_modules/\n')
  for p in (d,r):
   (p/'node_modules').mkdir()
   for name in ['vitest','@vitest']:(p/'node_modules'/name).symlink_to((src/'node_modules'/name).resolve())
  cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'},'nodeTest':[]};self.nodes=[]
  for project in (['one','two'] if kind=='multi' else ['app']):
   file='n.fixture.mjs' if kind!='multi' else project+'/n.fixture.mjs';self.files.append(file);spec={'name':project,'include':[file]}
   if kind=='multi':
    p=r/project;p.mkdir();(p/'package.json').write_text('{"type":"module"}');(p/'node_modules').mkdir();node=p/'node_modules'/'node';node.symlink_to(self.node);self.nodes.append(node);spec['node']='./'+project+'/node_modules/node'
   cfg['nodeTest'].append(spec);self.body(file,project)
  self.body('v.spec.mjs','v');(r/'squeal.config.json').write_text(json.dumps(cfg))
  for a in [['init','-q','-b','main'],['add','.'],['-c','user.name=Review','-c','user.email=r@example.org','commit','-qm','seed']]:sp.run(['git',*a],cwd=r,env=self.env,check=True)
  if remote:
   pool=dict(target='fake',start='on-demand',runners=['node-test'],lanes='all',planning='local',whenLost='not-run',diskCheck=dict(enabled=False));(d/'.config/squeal').mkdir(parents=True);(d/'.config/squeal/pools.json').write_text(json.dumps({'repositories':{str(r):pool}}))
 def body(self,file,p,fail=False):
  imp="import {it as test} from 'vitest';" if p=='v' else "import test from 'node:test';"
  (self.r/file).write_text(imp+f'''import fs from 'node:fs';test('works',()=>{{fs.appendFileSync('{self.log}',Date.now()+' '+(process.cwd()==='{self.r}'?'here':'away')+'-{p} '+process.version+'\\n');if({json.dumps(fail)})throw Error('ACTUAL-RED')}});''')
 def at(self):return round(clock()-self.start,3)
 def raw(self,**kwargs):
  with lock:out.write(json.dumps(dict(case=self.tag,label=self.label,at=self.at(),**kwargs))+'\n')
 def ask(self,*args,body='',quiet=False):
  t=self.at();p=sp.run([self.cli,*args],input=body,text=True,cwd=self.r,env=self.env,capture_output=True,timeout=32);text=(p.stdout if p.stdout else p.stderr).strip();self.raw(begin=t,cmd=' '.join(args),rc=p.returncode,text=text,err=p.stderr)
  if '--json' in args and text.startswith('{'):
   j=json.JSONDecoder().raw_decode(text)[0];text=json.dumps([j.get('revision'),j.get('testFileCounts'),j.get('failedRunners'),j.get('selection',{}).get('outcome')])
  if not quiet and (args[0]!='hook' or text):
   with lock:print('CMD',self.tag,self.label,t,p.returncode,' '.join(args),' '.join(text.split())[:620])
  return p.returncode
 def hook(self,start=False):
  event='SessionStart' if start else 'PostToolBatch';body=dict(cwd='.',session_id='single',source='startup',hook_event_name=event,tool_name='Edit',tool_calls=[dict(tool_name='Edit')]);self.ask('hook','claude-code','session-start' if start else 'post-tool-batch',body=json.dumps(body))
 def tools(self,n):
  t=clock()
  for i in range(n):
   self.hook()
   if i%5==4:self.ask('status','--json',quiet=n>40 and i%25!=24)
   time.sleep(max(0,t+(i+1)*.4-clock()))
 def state(self):
  self.ask('status','--json');self.ask('status');trace=self.log.read_text().splitlines() if self.log.exists() else [];self.raw(trace=trace);print('TRACE',self.tag,self.label,trace[-6:])
 def change(self,label,error='',n=11,wait=False,hang=False):
  self.label=label;self.raw(edit=error);print('EDIT',self.tag,label,self.at(),error)
  prefix=('throw Error('+json.dumps(error)+');') if error else ''
  if hang:prefix=f'''import fs from 'node:fs';fs.appendFileSync('{self.log}',Date.now()+' hung '+process.pid+'\\n');while(!fs.existsSync('{self.d}/free')) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,500);'''
  self.config.write_text(prefix+GOOD+'// '+label);self.tools(n);self.state()
  if wait:self.ask('status','--wait','12000','--json',*self.files);self.tools(2)
 def run(self):
  self.ask('start');self.hook(True);rc=self.ask('status','--wait','20000','--json',*self.files);self.tools(3);self.state()
  if rc!=0:raise RuntimeError('seed')
  if self.kind=='multi':
   for p in self.nodes:p.unlink()
   self.change('together','both broken',15)
   for p in self.nodes:p.symlink_to(self.node)
   self.change('repaired',n=9,wait=True);return
  if self.kind=='hang':
   self.change('hung',n=555 if self.remote else 182,hang=True);(self.d/'free').touch();self.change('unhung',n=9,wait=True);return
  if self.kind=='cycles':
   for i in range(3):
    self.change('break'+str(i),'BROKEN-CONFIG',12)
    if i==1:
     self.label='restart';self.ask('stop');self.ask('start');self.tools(12);self.state()
    if i==2:self.body('v.spec.mjs','v',True)
    self.change('fix'+str(i),n=7,wait=True)
   self.body('v.spec.mjs','v');self.label='green';self.tools(8);self.state();return
  for label,e in [('A','config: invalid value: alpha'),('B','config: invalid value: beta'),('db','database query timed out: alpha'),('api','database query timed out: beta'),('op','service lookup timed out: cache'),('call','setup: missing credential'),('next','install: missing credential'),('literal','missing credential'),('inside','here: testFiles: keep alpha'),('insideB','here: testFiles: keep beta'),('colon',': alpha'),('colonB',': beta'),('host','runner host: : beta')]:self.change(label,e)
  self.change('repaired',n=7,wait=True)
def trial(a):
 x=Trial(*a)
 try:x.run()
 except Exception:print('PROBE-ERROR',x.tag);traceback.print_exc()
 finally:
  (x.d/'free').touch();x.ask('stop')
if sys.argv[1]=='short':
 cases=[(s,22,'causes',True) for s in ('head','base')]+[(s,26,'cycles',True) for s in ('head','base')]+[('head',22,'cycles',True),('head',22,'multi',False),('base',22,'multi',False),('head',26,'causes',False),('base',26,'causes',False)]
else:cases=[('head',22,'hang',True),('head',22,'hang',False),('base',22,'hang',False)]
with cf.ThreadPoolExecutor(max_workers=3) as ex:list(ex.map(trial,cases))

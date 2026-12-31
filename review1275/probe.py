import os,time,tempfile,json,sqlite3,subprocess as sp,collections,traceback
from pathlib import Path as P
T=P(os.environ['TMPDIR']);src=P.cwd();file='x.test.mjs';N={k:P(os.environ['N'+str(k)]).resolve() for k in (22,26)}
clock=time.monotonic
out=(T/'observations.jsonl').open('w',buffering=1)
def raw(x):out.write(json.dumps(x)+'\n')
def ms():return time.time_ns()//1000000
def lines(p):return p.read_text().splitlines() if p.exists() else []
SSH=r'''#!/bin/sh
set -eu
for cmd; do :; done
kind=ssh; case "$cmd" in *" runner-host "*)kind=ssh-runner;; esac
echo "$(date +%s%3N) $kind" >> "$HOME/trace"
export HOME="$HOME/there"
export PATH="OTHER:$PATH"
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
'''.replace('OTHER',str(N[26].parent))
PRE=r'''const fs=require('node:fs');
const loc=process.argv.some(a=>a.includes('/there/'))||process.cwd().includes('/there/')?'away':'here';
const say=s=>fs.appendFileSync('DIR/trace',`${Date.now()} ${loc}-${s} ${process.pid} ${process.version}\n`);
if(process.argv.includes('runner-host') || process.argv.includes('--runner')){
 say('host');const emit=process.stdin.emit;let carry='';process.stdin.emit=function(ev,...a){if(ev==='data'){
 let lines=(carry+a[0]).split('\n');carry=lines.pop();for(const line of lines){const m=line.match(/"m":"([^"]+)"/);if(m){say(m[1]);
 if(m[1]==='testFiles' && fs.existsSync('DIR/hold-'+loc)){
 fs.renameSync('DIR/hold-'+loc,'DIR/used');say('listing');Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,3200);say('release');}
 }}}
 return emit.call(this,ev,...a)};
}else say('node');'''
class Trial:
 def __init__(self,side,kind,plan,mode):
  self.tag='-'.join((side,kind,plan,mode));self.side=side;self.kind=kind;self.plan=plan;self.cli=T/'bins'/side;self.last=0
  self.d=d=P(tempfile.mkdtemp(dir=T,prefix='rv'));self.r=r=d/'repo';r.mkdir();b=d/'bin';b.mkdir();self.log=d/'trace';self.node=b/'node';self.starter=kind in ['starter','churn']
  if self.starter:
   self.node.write_text(f'''#!/bin/sh
set -eu
echo "$(date +%s%3N) script" >> '{self.log}'
. '{d}/pick'
''');self.node.chmod(0o700)
  self.point(26)
  pre=d/'pre.cjs';pre.write_text(PRE.replace('DIR',str(d)))
  self.env=dict(HOME=str(d),TMPDIR=str(d),XDG_RUNTIME_DIR=str(d),PATH=str(b)+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1',NODE_OPTIONS='--require='+str(pre),SQUEAL_RUNNER_HOST=str(src/'plugins/claude-code/dist/cli/squeal.mjs'),NO_COLOR='1')
  (b/'ssh').write_text(SSH);(b/'ssh').chmod(0o700)
  (r/'package.json').write_text('{"type":"module"}');(r/'.gitignore').write_text('node_modules/\n'); (r/'node_modules').mkdir()
  if kind=='vitest':
   (r/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['*.test.mjs']}};");(d/'node_modules').mkdir()
   for p in (d,r):(p/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve())
  self.config('app');self.body('seed')
  for a in [['init','-q','-b','main'],['add','.'],['-c','user.name=Review','-c','user.email=r@example.org','commit','-qm','seed']]:sp.run(['git',*a],cwd=r,env=self.env,check=True)
  if kind=='solo':return
  pool=dict(target='fake',start='on-demand',runners=['vitest' if kind=='vitest' else 'node-test'],lanes='all',planning=plan,environmentMode=mode,whenLost='local',diskCheck=dict(enabled=False))
  (d/'.config/squeal').mkdir(parents=True);(d/'.config/squeal/pools.json').write_text(json.dumps({'repositories':{str(r):pool}}))
 def point(self,k):
  p=self.d/'next'
  if self.starter:
   s=f'''exec '{N[k]}' "$@"\n''' if k else f'''n=$(wc -l < '{self.log}')
echo "Object.defineProperty(process,'version',{{value:'v22.$n.0'}});" > '{self.d}'/$n.cjs
exec '{N[26]}' --require "{self.d}/$n.cjs" "$@"\n'''
   p.write_text(s);p.replace(self.d/'pick')
  else:p.symlink_to(N[k]);p.replace(self.node)
  raw(dict(case=self.tag,at=ms(),node=k,ino=self.node.lstat().st_ino));print('NODE',self.tag,k,ms(),self.node.lstat().st_ino)
 def config(self,name):
  cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}
  if self.kind!='vitest':cfg['nodeTest']=[{'name':name,'include':['**/*.test.mjs']}]
  (self.r/'squeal.config.json').write_text(json.dumps(cfg))
 def body(self,edit):
  imp="import {test} from 'vitest';" if self.kind=='vitest' else "import test from 'node:test';"
  (self.r/file).write_text(imp+f'''import fs from 'node:fs';test('check',()=>{{const here=process.cwd()==='{self.r}';
 const say=s=>fs.appendFileSync('{self.log}',Date.now()+' '+(here?'here':'away')+'-'+s+' '+process.pid+' '+process.version+'\\n');
 say('{edit}');if(!here && '{edit}'==='running')Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,3200);
 if(process.version.startsWith('v22.')){{say('red');throw Error('NEW-NODE '+process.version)}}say('green');}});\n''')
 def snap(self,label):
  traffic=lines(self.log);counts=dict(collections.Counter(l.split()[1] for l in traffic[self.last:] if len(l.split())>1));self.last=len(traffic);rows=[];results=[]
  try:
   with sqlite3.connect((self.r/'.git/squeal/store.sqlite').as_uri()+'?mode=ro',uri=True) as db:
    rows=list(db.execute("SELECT c.test_path,s.validity,s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id WHERE kind='file'"));results=list(db.execute("SELECT c.test_path,r.run_id,r.outcome FROM results r JOIN checks c ON c.id=r.check_id WHERE kind='file'"))
  except Exception as e:print('DBERR',self.tag,str(e))
  raw(dict(case=self.tag,label=label,at=ms(),traffic=traffic,rows=rows,results=results));print('DELTA',self.tag,label,counts,rows,results)
 def ask(self,label,*args,body='',quiet=False):
  start=ms();p=sp.run([self.cli,*args],input=body,text=True,cwd=self.r,env=self.env,capture_output=True,timeout=35);end=ms()
  raw(dict(case=self.tag,start=start,end=end,cmd=' '.join(args),label=label,rc=p.returncode,text=p.stdout,err=p.stderr))
  text=p.stdout.strip()
  if '--json' in args and text.startswith('{'):
   a=json.loads(text);text=json.dumps([a.get('revision'),a.get('testFileCounts'),a.get('selection')])
  if not quiet:print('CMD',self.tag,label,p.returncode,end-start,' '.join((text or p.stderr).split())[:440])
  return p.returncode
 def hook(self,label,start=False):
  self.ask(label,'hook','codex','session-start' if start else 'post-tool-use',body=json.dumps(dict(cwd='.',session_id='trial',source='startup',hook_event_name='SessionStart' if start else 'PostToolUse')))
 def wait(self,label,limit=12000):return self.ask(label,'status','--wait',str(limit),'--json',file)
 def check(self,label):
  self.wait(label,5500 if self.side=='base' else 15000);time.sleep(.8);self.ask(label+'-state','status');self.ask(label+'-json','status','--json');self.ask(label+'-why','why',file+' > check');self.hook(label+'-hook1');time.sleep(.35);self.hook(label+'-hook2');self.snap(label);time.sleep(2.5);self.snap(label+'-idle');self.hook(label+'-hook3')
 def run(self):
  self.ask('start','start');initial=self.wait('seed',20000);self.hook('register',True);time.sleep(.6);self.hook('drain');self.snap('seed')
  if initial!=0:raise RuntimeError('seed')
  if self.kind=='churn':
   self.point(0);t=clock();self.config('other')
   for s in (5,12,21):time.sleep(max(0,t+s-clock()));self.snap('churn'+str(s));self.ask('error'+str(s),'status')
   self.point(26);time.sleep(2);self.check('stable');return
  if self.kind in ['run','list']:
   if self.kind=='run':self.body('running');mark='away-running'
   else:
    loc='here' if self.plan=='local' else 'away';(self.d/('hold-'+loc)).touch();self.config('second');mark=loc+'-listing'
   end=clock()+10
   while not any(mark in line for line in lines(self.log)):
    if clock()>end:raise RuntimeError('no '+mark)
    time.sleep(.025)
   self.snap('inflight');self.point(22)
   for i in range(13):
    self.ask('sample'+str(i),'status','--json',quiet=True);self.ask('named'+str(i),'status','--wait','80','--json',file,quiet=True);time.sleep(.17)
   self.check('next');return
  time.sleep(3.1);self.snap('idle');self.point(22)
  if self.starter:self.config('second')
  if self.plan=='remote' and not self.starter:time.sleep(1.65);self.snap('passive')
  self.check('next');self.point(26)
  if self.starter:self.config('third')
  self.check('back')
def trial(*args):
 x=Trial(*args)
 try:x.run()
 except Exception:print('PROBE-ERROR',x.tag);traceback.print_exc();x.snap('error')
 finally:x.ask('stop','stop')
for kind in ['link','run','list','starter','solo','vitest','churn']:
 for plan in (['local'] if kind in ('solo','churn') else ['local','remote']):
  for mode in (['remote-key'] if kind in ('solo','churn','vitest') else ['remote-key','match-local']):
   for side in (['base','head'] if kind in ['link','solo'] or (mode=='remote-key' and kind in ['run','starter','list']) else ['head']):trial(side,kind,plan,mode)

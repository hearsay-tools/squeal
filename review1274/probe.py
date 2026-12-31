import os,sys,subprocess as sp, json, time, tempfile, select, sqlite3, collections
from pathlib import Path as P
T=P(os.environ['TMPDIR']); B=T/'bins'; SRC=P.cwd(); N={i:os.environ['N'+str(i)] for i in [22,26]}
V,J,U='v.spec.mjs','j.test.js','u.test.mjs'
ALL=[V,J,U]
def say(*a):print(*a,flush=True)
def short(o):return json.dumps(o,separators=(',',':'))
def write(p,s):p.write_text(s);return p
def exe(p,s):write(p,s).chmod(0o755)
def read(p):return p.read_text() if p.exists() else ''
class Fixture:
 def __init__(self,label,side,mode='shared',idle=0):
  self.h=h=P(tempfile.mkdtemp(dir=T,prefix='r'))
  self.r=r=h/'repo'; r.mkdir(); (h/'bin').mkdir(); (r/'node_modules').mkdir(); self.label=label+' '+side
  self.link=h/'bin/node'; self.point(26); self.side=side
  self.env=dict(HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),PATH=str(h/'bin')+':/usr/bin:/bin',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(SRC/'plugins/claude-code/dist/cli/squeal.mjs'))
  self.trace=h/'trace'; self.pipe=h/'tell'; os.mkfifo(self.pipe); self.fd=os.open(self.pipe,os.O_RDWR|os.O_NONBLOCK)
  self.conf={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'runner':{'hostIdleMinutes':idle},'stop':{'waitMs':0}}
  write(r/'.gitignore','node_modules/\n')
  if mode in ('shared','pin','node'):
   self.conf['nodeTest']=[{'name':'unit','node':N[26] if mode=='pin' else str(self.link),'include':['**/u*.test.mjs']}]
   write(r/U,"import test from 'node:test';import fs from 'node:fs';test('unit-version',()=>{"+self.runjs('unit')+'});')
  if mode in ('shared','pin','js'):
   (r/'node_modules/vitest').symlink_to((SRC/'node_modules/vitest').resolve());(r/'node_modules/jest').symlink_to((T/'kit/node_modules/jest').resolve())
   write(r/'package.json',short({'name':'test-bed','private':True}))
   self.conf['jest']=[{'name':'jestcase','config':'jest.config.js'}]
   write(r/'vitest.config.mjs',"import fs from 'node:fs';"+self.logjs('v-config')+"export default {test:{include:['v.spec.mjs']}};")
   write(r/'jest.config.js',"const fs=require('node:fs');"+self.logjs('j-config')+"module.exports={testEnvironment:'node',testMatch:['<rootDir>/j.test.js']};")
   write(r/V,"import {it} from 'vitest';import fs from 'node:fs';it('vitest-version',()=>{"+self.runjs('vitest')+'});')
   write(r/J,"const fs=require('node:fs');test('jest-version',()=>{"+self.runjs('jest')+'});')
  self.files=[name for name in ALL if (r/name).exists()]; self.commit(); self.offset=0
 def commit(self):
  write(self.r/'squeal.config.json',short(self.conf))
  for args in [['init','-q'],['add','.'],['-c','user.name=Reviewer','-c','user.email=r@example.org','commit','--allow-empty','-qm','seed']]:sp.run(['git',*args],cwd=self.r,env=self.env,check=True)
 def logjs(self,tag):
  return "fs.appendFileSync('"+str(self.trace)+"',`"+tag+" ${process.version} ${process.pid} ${Date.now()}\\n`);if(fs.existsSync('"+str(self.h/tag)+"')){fs.writeFileSync('"+str(self.pipe)+"','!');Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,1900);};"
 def runjs(self,tag):return self.logjs(tag)+"if(!process.version.startsWith('v26.'))throw Error('OBSERVED '+process.version);"
 def point(self,n):
  p=self.h/'bin/next';p.symlink_to(N[n]);p.replace(self.link);say(self.label,'link',n,time.time_ns()//1000000)
 def log(self):
  text=read(self.trace);say('observed',text[self.offset:].splitlines());self.offset=len(text)
 def ask(self,*args,body=''):
  t=time.monotonic(); p=sp.run([str(B/self.side),*args],cwd=self.r,env=self.env,input=body,text=True,capture_output=True,timeout=55)
  self.log();say(self.label,' '.join(args),body,'exit',p.returncode,'ms',round(1000*(time.monotonic()-t)))
  if '--json' in args and p.stdout.strip().startswith('{'):
   obj=json.loads(p.stdout); sel=obj.get('selection');say('JSON',short({k:v for k,v in obj.items() if k in ['revision','testFileCounts','testFilesByPhase','knownFailures','result','reason','remote','remoteState','configProblems','selection','outstanding','daemonNotes','testCounts','failures'] or k=='wait' and not sel}), 'alias',sel==obj.get('wait',obj.get('named')) if sel else '-')
  else:say(p.stdout.strip())
  if p.stderr:say('stderr',p.stderr.strip())
  return p
 def hook(self,start=False,id='s'):
  return self.ask('hook','codex','session-start' if start else 'post-tool-use',body=short(dict(cwd='.',session_id=id,source='startup',hook_event_name='SessionStart' if start else 'PostToolUse')))
 def named(self,ms='20000',files=None):return self.ask('status','--json',*(['--wait',ms] if ms else []),*(files or self.files))
 def begin(self):
  self.ask('start'); p=self.named('8500');assert p.returncode==0, 'baseline failed';self.hook(True);self.ask('status');self.live();return p
 def live(self):
  procs=[]
  for p in P('/proc').glob('[0-9]*/cmdline'):
   try:
    a=p.read_bytes().replace(b'\0',b' ').decode(errors='replace')
    if str(self.r) in a and 'runner-host' in a: procs.append((p.parent.name,os.readlink(p.parent/'exe'),a.split('--runner')[-1]))
   except OSError:pass
  say(self.label,'hosts',procs)
 def edit(self,files):
  for f in files:
   with (self.r/f).open('a') as fd:fd.write('\n// '+str(time.time_ns())+'\n')
  say(self.label,'edit',files)
 def gate(self,tag):write(self.h/tag,'')
 def cross(self,tag):
  ok=bool(select.select([self.fd],[],[],12)[0]);say(self.label,'barrier',tag,ok);(self.h/tag).unlink()
  if ok:os.read(self.fd,20)
  self.point(22)
 def finish(self):self.ask('stop');os.close(self.fd)
 def inspect(self,reverse=False):
  self.ask('status');self.ask('status','--json');self.ask('why',V);self.hook();self.named(None,[V]);self.named(None,[J]);self.named(None,[U]);self.ask('status','--wait','4500');self.named();self.ask('run','--fast','--wait','15000');self.hook();self.ask('why',J);self.live()
  if reverse:
   self.point(26); self.named();self.hook();self.ask('status')
 def db(self):
  path=self.r/'.git/squeal/store.sqlite'
  if path.exists():
   with sqlite3.connect(f'file:{path}?mode=ro',uri=True) as db:say(self.label,'results',db.execute('select check_id,outcome,key,revision from results order by recorded_at').fetchall())
if sys.argv[1]=='1':
 rests=[]
 for side in ['base','head']:
  x=Fixture('rest',side,'pin',1);x.begin();rests.append((x,time.monotonic()+66))
 for case in ['open','shared','run','listing','bounce']:
  for side in ['base','head']:
   x=Fixture(case,side,'shared' if case=='shared' else 'pin')
   if case=='listing':
    x.gate('v-config');x.ask('start');x.cross('v-config');x.hook(True)
   else:
    x.begin()
    if case=='run':x.gate('vitest');x.edit([V]);x.cross('vitest')
    else:
     x.point(22)
     if case=='bounce':x.point(26)
     if case=='open':x.edit([V,J]);time.sleep(2.4)
   x.inspect(case in ['shared','open']);x.db();x.finish()
 for x,end in rests:
  time.sleep(max(0,end-time.monotonic()));x.live();x.point(22);x.inspect(True);x.db();x.finish()

def observer(x):
 preload=x.h/'observe.cjs'
 write(preload,r'''const fs=require('node:fs');
if(process.argv.includes('runner-host') || process.argv.includes('--runner')) {
 const runner=process.argv[process.argv.indexOf('--runner')+1];
 const note=label=>fs.appendFileSync('TRACE',label+' '+runner+' '+process.pid+' '+process.version+' '+Date.now()+'\n');
 note('host');const orig=process.stdin.emit;let carry='';
 process.stdin.emit=function(ev,...args){if(ev==='data'){
  const lines=(carry+args[0]).split('\n');carry=lines.pop();for (let s of lines){const m=s.match(/"m":"([^"]+)"/);if(m)note('wire:'+m[1]);}
 }return orig.call(this,ev,...args)};
}'''.replace('TRACE',str(x.trace)))
 x.env['NODE_OPTIONS']='--require='+str(preload)
def counts(x,stage):
 x.log();say(x.label,stage,'cumulative',sorted(collections.Counter(' '.join(t.split()[:2]) for t in read(x.trace).splitlines()).items()))
def remote(side):
 x=Fixture('machine',side,'node');h=x.h
 x.conf['baseline']['onStart']='lookup-only';x.conf['nodeTest'][0].pop('node');write(x.r/U,"import test from 'node:test';test('there',()=>{});");x.commit()
 folder=h/'.config/squeal';folder.mkdir(parents=True)
 wake='''echo wake >> "$HOME/traffic"; if [ -f "$HOME/lost" ]; then echo offline >&2; exit 1; fi; if [ -f "$HOME/hold" ]; then read token < "$HOME/release"; fi; echo '{"v":1,"id":"box","destination":"fake","sleepOnIdle":true}' '''
 cfg={'provider':'command','providerConfig':{'acquire':['/bin/sh','-c',wake],'wake':['/bin/sh','-c',wake],'sleep':['/bin/sh','-c','echo sleep >> "$HOME/traffic"']},'start':'on-demand','runners':['node-test'],'lanes':'all','planning':'remote','whenLost':'not-run','diskCheck':{'enabled':False}}
 write(folder/'pools.json',short({'repositories':{str(x.r):cfg}}));os.mkfifo(h/'release');x.release=os.open(h/'release',os.O_RDWR|os.O_NONBLOCK)
 exe(h/'bin/ssh',r'''#!/bin/sh
set -eu
for cmd; do :; done
traffic="$HOME/traffic"
echo ssh >> "$traffic"
export HOME="$HOME/there"
mkdir -p "$HOME"; cd "$HOME"
case "$cmd" in
 *' runner-host '*)
   echo host >> "$traffic"
   while IFS= read -r line; do
     case "$line" in *'"m":"testFiles"'*) echo listing >> "$traffic" ;; esac
     printf '%s\n' "$line"
   done | sh -c "$cmd"; exit $? ;;
esac
exec sh -c "$cmd"
''');return x
def traffic(x,stage):say(x.side,stage,'machine traffic',read(x.h/'traffic').splitlines())
if sys.argv[1]=='2':
 for mode in ['regular','shim','missing']:
  for side in ['base','head']:
   x=Fixture(mode,side,'js');observer(x)
   if mode=='shim':
    p=x.h/'bin/shim';exe(p,'#!/bin/sh\necho shim >> "'+str(x.trace)+'"\nexec "'+N[26]+'" "$@"\n');p.replace(x.link)
   if mode=='missing':x.env['PATH']=str(x.h/'bin');(x.h/'bin/git').symlink_to('/usr/bin/git')
   x.begin();counts(x,'baseline')
   if mode=='missing':x.link.unlink()
   x.hook(True,'next');x.hook(False,'next');x.named(None);counts(x,'registration');x.edit([V]);x.named('5000');counts(x,'edit');x.ask('stop');time.sleep(.6);x.ask('start');x.named('5000');counts(x,'restart');x.finish()
 for side in ['base','head']:
  x=remote(side);x.ask('start');x.hook(True);x.ask('status','--json');x.hook();x.named(None);time.sleep(1);traffic(x,'dormant');x.named();traffic(x,'settled');x.ask('pools','sleep');traffic(x,'sleep');x.hook(True,'second');x.hook(False,'second');x.ask('status','--json');x.named(None);time.sleep(1);traffic(x,'after idle reads');x.finish()
 for side in ['base','head']:
  x=Fixture('upgrade to '+side,'prev','node');x.env.pop('SQUEAL_RUNNER_HOST');x.ask('--version')
  for i in range(200):
   path=x.r/('u%03d.test.mjs'%i if i else U);write(path,"import test from 'node:test';import fs from 'node:fs';test('ordinary-%d',()=>fs.appendFileSync('%s','file%d '+process.version+'\\n'));"%(i,x.trace,i))
  x.commit();x.ask('start');x.ask('run','--fast','--wait','48000');x.ask('status','--json');x.ask('stop');before=read(x.trace).splitlines();time.sleep(.8);x.side=side;x.env['SQUEAL_RUNNER_HOST']=str(SRC/'plugins/claude-code/dist/cli/squeal.mjs');x.ask('--version');x.ask('start');x.ask('run','--fast','--wait','48000');x.ask('status','--json');x.finish();say('upgrade',side,'before',len(before),'unique',len(set(before)),'after',len(read(x.trace).splitlines()),'extra',read(x.trace).splitlines()[len(before):])
if sys.argv[1]=='3':
 for side in ['base','head']:
  x=remote(side);x.ask('start');x.named();x.ask('pools','sleep');x.ask('stop');write(x.h/'hold','');x.ask('start');x.ask('status','--json');x.named(None);x.ask('status',U);traffic(x,'sleeping');x.named('1800');x.ask('status','--wait','1100',U);traffic(x,'connecting');(x.h/'hold').unlink();os.write(x.release,b'resume\n');x.named();x.ask('status',U);traffic(x,'awake');x.ask('pools','sleep');x.ask('stop');write(x.h/'lost','');x.ask('start');x.named('2100');x.ask('status','--wait','1100',U);x.ask('status','--json');traffic(x,'lost');x.finish()
  x=Fixture('no machine',side,'node');x.conf['nodeTest'][0]['include']=['**/*.test.mjs'];x.commit();x.begin();x.ask('stop');exe(x.link.with_name('delay'),'#!/bin/sh\nsleep 4\nexec '+N[26]+' "$@"\n');x.link.with_name('delay').replace(x.link);x.ask('start');x.named('450');x.ask('status','--wait','450',U);x.finish()

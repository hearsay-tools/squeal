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
(T/'counter.c').write_text(r'''
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <time.h>
__attribute__((constructor)) static void count(void){
 char exe[2048]={0}, cwd[2048]={0}, arg[4096]={0};
 const char *path=getenv("NODE_COUNT"); if(!path || readlink("/proc/self/exe",exe,sizeof(exe)-1)<=0 || !strrchr(exe,'/') || strcmp(strrchr(exe,'/'),"/node"))return;
 if(!getcwd(cwd,sizeof(cwd)))return;
 FILE *in=fopen("/proc/self/cmdline","rb"); if(!in)return;
 size_t n=fread(arg,1,sizeof(arg)-1,in);fclose(in);
 for(size_t i=0;i<n;i++)if(!arg[i])arg[i]=' ';
 const char *kind=strstr(arg," runner-host ")?"host":strstr(arg," --version ")?"version":strstr(arg," -p ")?"print":"node";
 struct timespec t;clock_gettime(CLOCK_REALTIME,&t);FILE *out=fopen(path,"a");if(out){fprintf(out,"%ld %s-%s %d %s %s\n",t.tv_sec*1000+t.tv_nsec/1000000,strstr(cwd,"/there")||strstr(arg,"/there/")?"away":"here",kind,getpid(),strstr(exe,"22.19.0")?"22":"26",strstr(cwd,"/repo")?"repo":"outside");fclose(out);}
}
''');sp.run(['cc','-shared','-fPIC',str(T/'counter.c'),'-o',str(T/'counter.so')],check=True)
class Trial:
 def __init__(self,side,kind,plan,mode):
  self.tag='-'.join((side,kind,plan,mode));self.side=side;self.kind=kind;self.plan=plan;self.cli=T/'bins'/side;self.last=0
  self.d=d=P(tempfile.mkdtemp(dir=T,prefix='rv'));self.r=r=d/'repo';r.mkdir();b=d/'bin';b.mkdir();self.log=d/'trace';self.node=b/'node';self.starter=kind in ('pin','nopin','cwd','vitest')
  if self.starter:
   self.node.write_text(f'''#!/bin/sh
set -eu
v=26
if [ -f .tool-versions ] && grep -q '22.19.0' .tool-versions;then v=22;fi
k=other;case "$*" in *'runner-host'*) k=host;; --version) k=version;; -p*) k=print;; esac
loc=outside;[ "$PWD" != '{r}' ] || loc=repo
echo "$(date +%s%3N) starter-$k $$ $v $loc" >> '{self.log}'
if [ "$v" = 22 ];then exec '{N[22]}' "$@";else exec '{N[26]}' "$@";fi
''');self.node.chmod(0o700)
  else:self.node.symlink_to(N[26])
  if kind in ('pin','nvm','vitest'):(r/'.node-version').write_text('26.13.0\n')
  self.choose(22 if kind=='cwd' else 26)
  self.env=dict(HOME=str(d),TMPDIR=str(d),XDG_RUNTIME_DIR=str(d),PATH=str(b)+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(src/'plugins/claude-code/dist/cli/squeal.mjs'),NO_COLOR='1',LD_PRELOAD=str(T/'counter.so'),NODE_COUNT=str(self.log))
  (b/'ssh').write_text(SSH);(b/'ssh').chmod(0o700)
  (r/'package.json').write_text('{"type":"module"}');(r/'.gitignore').write_text('node_modules/\n'); (r/'node_modules').mkdir()
  if kind=='vitest':
   (r/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['*.test.mjs']}};");(d/'node_modules').mkdir()
   for p in (d,r):(p/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve())
  self.config('app');self.body('seed')
  for a in [['init','-q','-b','main'],['add','.'],['-c','user.name=Review','-c','user.email=r@example.org','commit','-qm','seed']]:sp.run(['git',*a],cwd=r,env=self.env,check=True)
  if kind not in ('cwd','move'):return
  pool=dict(target='fake',start='on-demand',runners=['vitest' if kind=='vitest' else 'node-test'],lanes='all',planning=plan,environmentMode=mode,whenLost='local',diskCheck=dict(enabled=False))
  (d/'.config/squeal').mkdir(parents=True);(d/'.config/squeal/pools.json').write_text(json.dumps({'repositories':{str(r):pool}}))
 def choose(self,v):
  (self.r/'.tool-versions').write_text('nodejs '+('22.19.0' if v==22 else '26.13.0')+'\n')
  print('CHOICE',self.tag,v,self.node.lstat().st_ino,ms())
 def point(self,v):
  p=self.d/'next';p.symlink_to(N[v]);p.replace(self.node)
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
    rows=list(db.execute("SELECT c.test_path,s.validity,s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id WHERE kind='test'"));results=list(db.execute("SELECT c.test_path,r.run_id,r.outcome FROM results r JOIN checks c ON c.id=r.check_id WHERE kind='test'"))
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
  self.wait(label,5500 if self.side=='base' else 15000);self.ask(label+'-instant','status');time.sleep(.8);self.ask(label+'-state','status');self.ask(label+'-json','status','--json');self.ask(label+'-why','why',file+' > check');self.hook(label+'-hook1');time.sleep(.35);self.hook(label+'-hook2');self.snap(label);time.sleep(2.1);self.snap(label+'-idle');self.hook(label+'-hook3')
 def run(self):
  self.ask('start','start');initial=self.wait('seed',20000);self.hook('register',True);time.sleep(.65);self.hook('drain');self.snap('seed');time.sleep(2.25);self.snap('idle')
  if self.kind=='cwd':self.ask('state','status');return
  if self.kind=='move':
   self.point(22);self.check('next');self.point(26);self.check('back');return
  self.choose(22);time.sleep(1.4);self.hook('look');self.wait('unchanged');self.snap('unchanged');self.body('edit');self.check('edited');self.ask('more','status','--full');self.snap('more')
for kind in ['pin','nvm','nopin','plain','cwd','move','vitest']:
 for side in ['base','head']:
  x=Trial(side,kind,'remote' if kind in ('move','cwd') else 'local','remote-key')
  try:x.run()
  except Exception:print('PROBE-ERROR',x.tag);traceback.print_exc()
  finally:x.ask('stop','stop')

import os,time,tempfile,json,sqlite3,subprocess as sp,collections,traceback,threading,concurrent.futures as cf,signal
from pathlib import Path as P
T=P(os.environ['TMPDIR']); side=os.environ['SIDE']; cli=T/'bins'/side;src=P.cwd(); file='a.test.mjs'
clock=time.monotonic
out=(T/'observations.jsonl').open('w',buffering=1); lock=threading.Lock()
def raw(x):
 with lock:out.write(json.dumps(x)+'\n')
def ms():return time.time_ns()//1000000
def lines(p):return p.read_text().splitlines() if p.exists() else []
SSH=r'''#!/bin/sh
set -eu
for cmd; do :; done
kind=ssh; case "$cmd" in *" runner-host "*)kind=ssh-runner;; esac
if [ -f "$HOME/lost" ];then echo "$(date +%s%3N) lost-$kind" >> "$HOME/traffic"; exit 255;fi
echo "$(date +%s%3N) ok-$kind" >> "$HOME/traffic"
export HOME="$HOME/there"
mkdir -p "$HOME"
cd "$HOME"
case "$cmd" in *" runner-host "*)
  tree=$(printf '%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \([^ ]*\) .*/\1/p')
  mkdir -p "$tree"
  [ -d "$tree/.git" ] || git -C "$tree" init -q -b "$(cat ../branch)" ;;
esac
exec sh -c "$cmd"
'''
class Trial:
 def __init__(self,lost,kind):
  self.tag=lost+'-'+kind;self.local=lost=='local';self.kind=kind
  self.d=d=P(tempfile.mkdtemp(dir=T,prefix='rr'));self.r=r=d/'repo';r.mkdir();b=d/'bin';b.mkdir();self.log=d/'traffic';self.flag=d/'lost'
  pre=d/'pre.cjs'
  pre.write_text(r'''const fs=require('node:fs');
if(process.argv.includes('runner-host') || process.argv.includes('--runner')){
 const loc=process.argv.some(a=>a.includes('/there/'))||process.cwd().includes('/there/')?'away':'here';
 fs.appendFileSync('TRACE',`${Date.now()} host-${loc} ${process.pid} ${process.version}\n`);
}'''.replace('TRACE',str(self.log)))
  self.env=dict(HOME=str(d),TMPDIR=str(d),XDG_RUNTIME_DIR=str(d),PATH=str(b)+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1',NODE_OPTIONS='--require='+str(pre),SQUEAL_RUNNER_HOST=str(src/'plugins/claude-code/dist/cli/squeal.mjs'),NO_COLOR='1')
  (b/'ssh').write_text(SSH);(b/'ssh').chmod(0o700);(d/'branch').write_text('main\n');(d/'outside.mjs').write_text('export const answer=42;\n')
  cfg={'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
  (r/'package.json').write_text('{"type":"module"}');(r/'.gitignore').write_text('node_modules/\n'); (r/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['*.test.mjs']}};")
  for p in (d,r):
   (p/'node_modules').mkdir();(p/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve())
  if True:
   (r/'.node-version').write_text('26.13.0\n')
   (b/'ssh').write_text(SSH.replace('set -eu','set -eu\nexport PATH='+str(P(os.environ['N22']).parent)+':$PATH\nexport PROBE_CHOICE=remote'))
   if not kind.startswith('cold'):(b/'ssh').write_text(SSH.replace('set -eu','set -eu\nif [ -f "$HOME/bad-pin" ];then export PATH='+str(P(os.environ['N22']).parent)+':$PATH; fi'))
   
  if kind in ['outside','solo','link']:
   (r/'link.ts').symlink_to('../out.ts');(d/'out.ts').write_text('export default 42;\n')
   if kind=='outside':cfg['remote']={'alwaysLocal':[file]}
  if kind=='ignored':
   (r/'.gitignore').write_text('node_modules/\nprivate.txt\n');(r/'private.txt').write_text('local');cfg['remote']={'ignoredInputs':'refuse'}
  (r/'squeal.config.json').write_text(json.dumps(cfg));self.body('seed')
  for a in [['init','-q','-b','main'],['add','.'],['-c','user.name=Review','-c','user.email=r@example.org','commit','-qm','seed']]:sp.run(['git',*a],cwd=r,env=self.env,check=True)
  pool=dict(target='fake',start='eager',runners=['vitest'],lanes='all',planning='remote' if self.local and not kind.startswith('cold') else 'local',environmentMode='match-local' if 'match' in kind else 'remote-key',whenLost=lost,diskCheck=dict(enabled=False))
  if kind=='solo':return
  (d/'.config/squeal').mkdir(parents=True);(d/'.config/squeal/pools.json').write_text(json.dumps({'repositories':{str(r):pool}}))
 def body(self,edit):
  before='';read="fs.readFileSync('.git/config');";condition='false';delay=0
  if self.kind in ['outside','solo','link']:
   read="const load=p=>import(/* @vite-ignore */ p).then(m=>m.default,()=>0);if(await load('./link.ts')!==42)throw Error('BAD');"
  elif self.kind=='pin':pass
  elif self.kind=='ignored':read="fs.existsSync('private.txt');"
  elif 'ordinary' in self.kind:read=''
  if edit!='seed':
   if self.kind=='remote-red':condition='!here'
   if self.kind=='both-red':condition='true'
   if self.kind=='stress' and edit=='edit':delay=1800
  (self.r/file).write_text(before+'''import {it} from 'vitest';import fs from 'node:fs';it('x',async()=>{'''+read+f'''const here=process.cwd()==='{self.r}';if(!here)fs.writeFileSync('{self.d}/host',String(process.ppid));
const fail={condition};fs.appendFileSync('{self.log}',Date.now()+' '+(here?'here':'away')+'-{edit} '+(fail?'red':'green')+'\\n');
if(here&&{delay})Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,{delay});if(fail)throw Error(here?'HERE-RED':'AWAY-RED');}});\n''')
  print('EDIT',self.tag,edit,ms())
 def snap(self,label):
  traffic=lines(self.log);counts=dict(collections.Counter(l.split()[1] for l in traffic if len(l.split())>1));rows=[];results=[]
  try:
   with sqlite3.connect((self.r/'.git/squeal/store.sqlite').as_uri()+'?mode=ro',uri=True) as db:
    x=db.execute("select value from meta where key='retries'").fetchone();rows=json.loads(x[0]) if x else []
    results=list(db.execute("SELECT c.test_path,r.run_id,r.outcome FROM results r JOIN checks c ON c.id=r.check_id WHERE kind='file'"))
  except Exception as e:print('DBERR',self.tag,str(e))
  raw(dict(case=self.tag,label=label,at=ms(),traffic=traffic,rows=rows,results=results));print('COUNTS',self.tag,label,counts,'rows',len(rows),'lost',sum(bool((x.get('end') or {}).get('lost')) for x in rows),'saved',len(results))
 def ask(self,label,*args):
  start=ms();p=sp.run([cli,*args],input='',text=True,cwd=self.r,env=self.env,capture_output=True,timeout=40);end=ms()
  data=dict(case=self.tag,side=side,start=start,end=end,cmd=' '.join(args),label=label,rc=p.returncode,text=p.stdout,err=p.stderr);raw(data)
  text=p.stdout.strip()
  if '--json' in args and text.startswith('{'):
   a=json.loads(text);text=json.dumps([a.get('revision'),a.get('remoteState'),a.get('selection')])
  print('CMD',self.tag,label,p.returncode,end-start,' '.join((text or p.stderr).split())[:540]);return p.returncode
 def wait(self,label,js=False,ms=12000):
  code=self.ask(label,'status','--wait',str(ms),*(['--json'] if js else []),file);self.snap(label);return code
 def exercise(self):
  self.ask('start','start');kind=self.kind;initial=self.wait('seed',True,22000)
  if kind.startswith('cold'):
   for j in range(3):self.wait('ctl'+str(j),j!=1,6000)
   self.ask('state','status','--json');time.sleep(.4);self.snap('still');return
  if initial!=0 or not (self.d/'host').exists():raise RuntimeError('no seed away')
  pid=int((self.d/'host').read_text());cmd=(P('/proc')/str(pid)/'cmdline').read_bytes();wd=(P('/proc')/str(pid)/'cwd').resolve();print('PID',self.tag,pid,'runner-host' in str(cmd),wd.is_relative_to(self.d))
  assert (wd.is_relative_to(self.d) or str(self.d).encode() in cmd) and b'runner-host' in cmd
  self.flag.touch();os.kill(pid,signal.SIGKILL);self.body('edit')
  if kind in ('green','remote-red'):
   for j in range(3):self.wait('lost'+str(j+1),j==1)
   self.flag.unlink();self.wait('back',False,18000);self.finish();return
  self.wait('lost1',True);self.wait('lost2',True)
  bad=self.d/'bad-pin';bad.touch();self.flag.unlink()
  self.wait('refused1',True);self.wait('refused2');self.wait('refused3',True)
  bad.unlink();self.back=clock();self.wall=ms();print('REPAIR',self.tag,self.wall)
  if 'edit' in kind:
   self.body('fixed');self.wait('edited',True,18000);self.wait('edited2',True);self.finish()
  elif 'retry' in kind:
   self.ask('manual','retry',file);self.wait('retried',True,18000);self.wait('retried2',True);self.finish()
  else:
   self.wait('only0',True);self.wait('only1',False);self.snap('waiting')
 def finish(self):
  self.ask('snapshot','status','--json',file);self.ask('why','why',file+' > x');time.sleep(.45);self.snap('end')
print('TEST',side)
passive=[]
for kind in ['cold-pin-ordinary','cold-pin-git','cold-match-ordinary','cold-match-git','passive','retry','edit','match-retry','green','remote-red']:
 for mode in (['not-run'] if kind.startswith('cold') else ['not-run','local']):
  t=Trial(mode,kind);keep=False
  try:
   t.exercise()
   if kind=='passive':passive.append(t);keep=True
  except Exception:print('PROBE-ERROR',t.tag);traceback.print_exc()
  finally:
   if not keep:t.ask('stop','stop')
while passive:
 for t in passive.copy():
  elapsed=clock()-t.back
  code=t.wait('only-'+str(round(elapsed,2)),True,15000)
  if code!=3 or elapsed>635:
   print('RECOVERED',t.tag,code,round(clock()-t.back,3),t.wall);t.finish();t.ask('stop','stop');passive.remove(t)
 if passive:time.sleep(4)

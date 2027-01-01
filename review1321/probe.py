import sys,os,shutil,subprocess as sp,threading,sqlite3,json,tempfile,random,time,contextlib,collections,uuid
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
src=Path.cwd();sys.path.insert(0,str(src/'bench/beta-check/load'))
from project import Project
now=time.monotonic;sleep=time.sleep;tmp=Path(os.environ['TMPDIR']); node=Path(shutil.which('node')).parent
BUNDLE=src/'plugins/claude-code/dist/cli/squeal.mjs'
WRAP='''#!/bin/sh
d="${0%/*}"
verb=$1; [ "$verb" != --git-dir=.git ] || verb=$2
if [ "$PWD" = "${d%/*}/ci" ]; then
 echo "$verb" >> "$d/calls"
 if [ -f "$d/arm" ] && read -r name mode i < "$d/arm" && [ "$name" = "$verb" ]; then
   if [ "$mode" = permanent ] || mv "$d/arm" "$d/spent$i" 2>/dev/null; then
     echo "$i $verb $mode $*" >> "$d/hits"
     case $mode in
       permanent|fail) echo 'fatal: probe1321 index unavailable' >&2; exit 128;;
       slow) sleep 7;;
       gate) while [ ! -e "$d/free$i" ]; do sleep .005; done; echo 'fatal: probe1321 held look' >&2; exit 128;;
       gone) echo "warning: could not open directory 'flicker/': No such file or directory" >&2;;
       warn) echo "warning: unexpected diagnostic" >&2;;
     esac
   fi
 fi
fi
exec /usr/bin/git "$@"
'''
CFG={'inputs':{'test/a.test.mjs':['db/x','branch']},'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'lint':{'enabled':False},'nodeTest':[{'name':'app','include':['test/*.test.mjs']}]}
BODY="""import test from 'node:test';import fs from 'node:fs';
for(const [n,p] of [['db','db/x'],['ref','branch']]) test(n,()=>{let t=fs.readFileSync(p,'utf8');if(t.startsWith('F'))throw Error(t)});
"""
def wait(cond,t,dt=.015):
 end=now()+t
 while now()<end:
  if cond():return True
  sleep(dt)
 return bool(cond())
def lines(p):return p.read_text().splitlines() if p.exists() else []
class Bed(Project):
 def __init__(self,side,remote=False,hot=True,plant=False):
  b=Path(tempfile.mkdtemp(dir=tmp));self.binary=tmp/side/'squeal';super().__init__(b,[self.binary],str(node));self.r=self.donor;self.remote_on=remote
  self.r.mkdir();self.env['SQUEAL_RUNNER_HOST']=str(BUNDLE)
  self.calls=self.home/'calls';self.hits=self.home/'hits';self.armfile=self.home/'arm';self.db=None
  if hot:
   w=self.home/'git';w.write_text(WRAP);w.chmod(0o755)
  if remote:
   lane=dict(target='fake',runners=['node-test'],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))
   (self.home/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(self.r):lane})))
   ssh=self.home/'ssh';ssh.write_text(ssh.read_text().replace('set -eu','set -eu\necho ssh >> "${0%/*}/used"'))
 def put(self,name,text):
  f=self.r/name;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(text)
 def git0(self,*args):return self.run(self.r,'/usr/bin/git',*args)
 def init(self):
  self.git0('init','-q','-b','main');self.git0('add','.');self.git0('commit','-qm','initial')
 def simple(self):
  self.put('package.json','{"type":"module","private":true}');self.put('package-lock.json','{"lockfileVersion":3}');self.put('.gitignore','node_modules/\nign/\n');(self.r/'node_modules').mkdir();self.put('squeal.config.json',json.dumps(CFG))
 def begin(self):
  self.simple();self.put('build/cache','x');self.put('db/x','P0');self.put('branch','P');self.put('test/a.test.mjs',BODY);self.init();self.git0('switch','-qc','other');self.put('branch','F');self.git0('commit','-qam','flip');self.git0('switch','-q','main');self.start('PP')
 def say(self,*args):return self.sq(self.r,*args,ok=False,wait=25)
 def start(self,target):
  self.sq(self.r,'start',wait=45)
  if not wait(lambda:self.vec()==target,20):raise RuntimeError(('baseline',self.vec(),target,self.say('status','--full')[:1800],lines(self.calls)[-15:]))
  if self.remote_on:assert lines(self.home/'used')
 def sql(self,q):
  try:
   if self.db is None:self.db=sqlite3.connect(f'file:{self.r}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=.25)
   return self.db.execute(q).fetchall()
  except sqlite3.OperationalError:return []
 def vec(self):
  got=self.sql("""select c.full_name,s.outcome from known_states s join checks c on s.check_id=c.id where s.validity='current' and c.kind='test' and not exists(select 1 from meta where key='dev.withdrawn.'||s.worktree_id or key='dev.ledger.'||s.worktree_id||'.unlooked') order by c.full_name""")
  return ''.join(v[0].upper() for n,v in got)
 def gate(self,i,verb,mode):
  temp=self.home/'next';temp.write_text(f'{verb} {mode} {i}\n');temp.replace(self.armfile)
 def off(self):
  if self.armfile.exists():self.armfile.replace(self.home/'unused')
 def end(self):
  self.off();self.say('stop')
  if self.db:self.db.close()
 def fresh(self,side,target):
  c=Bed(side,hot=False);shutil.copytree(self.r,c.r,dirs_exist_ok=True,ignore=shutil.ignore_patterns('.git'));c.init();start=now()
  try:
   c.start(target);return (c.vec(),int(1000*(now()-start)))
  finally:c.end()

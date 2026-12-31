import os, sys, json, shutil, tempfile, subprocess, sqlite3, time, gzip, signal, traceback
from pathlib import Path
T=Path(os.environ['TMPDIR'])
W=Path.cwd()
real=W/'plugins/claude-code/dist/cli/squeal.mjs'
file='a.test.mjs'
vitest=(W/'node_modules/vitest').resolve(strict=True)
clock=time.monotonic
sleep=time.sleep

def log(*v): print(json.dumps(v,ensure_ascii=False),flush=True)
def code(path='out',expect='one',recursive=False):
 return '''import {test} from 'vitest';import fs from 'node:fs';
test('names',()=>{let names;try{names=fs.readdirSync(%s,{recursive:%s}).sort().join(',')}catch(e){if(e.code!='ENOENT')throw e; names='missing'} if(names!==%s)throw Error('wrong:'+names)})'''%(json.dumps(path),json.dumps(recursive),json.dumps(expect))
class Project:
 def __init__(self,tag,case,src=None,config=None):
  self.tag,self.case=tag,case
  self.home=Path(tempfile.mkdtemp(dir=T)); h=self.home
  self.root=h/'p'; self.root.mkdir(); r=self.root
  self.db=r/'.git/squeal/store.sqlite'; self.hold=h/'hold'; self.seen=h/'held'; self.host=h/'host.mjs'
  self.host.write_text('''import fs from 'node:fs'; const gate=%s; if(fs.existsSync(gate))fs.writeFileSync(%s,'held'); while(fs.existsSync(gate))await new Promise(r=>setTimeout(r,10)); process.argv[1]=%s; await import(process.argv[1]);'''%tuple(json.dumps(str(x)) for x in (self.hold,self.seen,real)))
  self.env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),SQUEAL_RUNNER_HOST=str(self.host),GIT_NO_REPLACE_OBJECTS='1')
  self.git('init','-q')
  (r/'package.json').write_text('{"type":"module","private":true}')
  (r/'package-lock.json').write_text('{"lockfileVersion":3}')
  (r/'squeal.config.json').write_text(json.dumps(config or {'coverage':{'enabled':False},'lint':{'enabled':False}}))
  (r/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['*.test.mjs']}};")
  (r/'.gitignore').write_text('node_modules\nout/\nother/\n')
  (r/file).write_text(src or code()); self.deps(); self.commit()
 def deps(self):
  (self.root/'node_modules').mkdir(); (self.root/'node_modules/vitest').symlink_to(vitest)
 def git(self,*args): return subprocess.check_output(['git',*args],cwd=self.root,env=self.env,text=True).strip()
 def commit(self):
  self.git('add','.')
  self.git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed')
 def run(self,*args,body='',limit=35):
  began=clock(); a=subprocess.run([T/'bin'/self.tag,*args],cwd=self.root,env=self.env,text=True,capture_output=True,timeout=limit,input=body)
  log(self.case,self.tag,self.root.name,' '.join(str(x) for x in args),a.returncode,round(1000*(clock()-began),1),a.stdout,a.stderr)
  return a.returncode,a.stdout
 def wait(self,n=15000):return self.run('status','--wait',str(n),file)
 def sql(self,s):
  with sqlite3.connect(f'file:{self.db}?mode=ro',uri=True) as db:return db.execute(s).fetchall()
 def snap(self,label):
  result={k:self.sql('select '+q) for k,q in [('notes',"key,value from meta where key glob 'dev.ledger.*.folders' or key glob 'dev.ledger.*.unlooked'"),('worktrees','id,registered_at from worktrees'),('keys','worktree_id,path,key,revision,pending from test_file_keys'),('states','worktree_id,validity,outcome,origin_kind from known_states'),('runs','worktree_id,count(*) from runs group by 1')]}
  log(self.case,self.tag,self.root.name,label,self.seen.exists(),result);return result
 def seed(self):
  self.run('start'); self.wait(); sleep(.55); self.snap('seed'); self.run('stop'); self.snap('stopped')
 def close(self):self.hold.unlink(missing_ok=True)
 def gated(self):
  self.seen.unlink(missing_ok=True);self.hold.touch();self.run('start');self.snap('first')
 def observe(self):
  self.run('status'); self.run('status',file);self.run('why','names'); self.run('checks')
  dest=self.home/'export.gz'; self.run('export','--out',str(dest))
  if dest.exists():log(self.case,self.tag,'export',gzip.open(dest,'rt').read()[:1700])
  self.run('hook','claude-code','session-start',body=json.dumps({'cwd':'.','session_id':'probe','hook_event_name':'SessionStart','source':'startup'}))
  self.wait(250);self.snap('held')
 def finish(self):
  self.close();self.wait();sleep(.35);self.snap('released');self.run('stop')

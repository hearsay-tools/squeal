import os,time,tempfile,json,sqlite3,subprocess as sp,collections,traceback,gzip
from pathlib import Path as P
T=P(os.environ['TMPDIR']);src=P.cwd();file='a.test.mjs';peer='b.test.mjs';host=src/'plugins/claude-code/dist/cli/squeal.mjs';stable=src.parent/'stable/plugins/claude-code/dist/cli/squeal.mjs'
clock=time.monotonic
out=(T/'observations.jsonl').open('w',buffering=1)
def raw(x):out.write(json.dumps(x)+'\n')
def ms():return time.time_ns()//1000000
def lines(p):return p.read_text().splitlines() if p.exists() else []
SSH=r'''#!/bin/sh
set -eu
for cmd; do :; done
cd "$HOME"
case "$cmd" in
 *' runner-host '*) exec node peer.cjs;;
 *) export HOME="$HOME/there"; mkdir -p "$HOME"; cd "$HOME"; exec sh -c "$cmd";;
esac
'''
import statistics as st
v='v.spec.mjs'; files=[file,peer,v]
js=(src/'rust/crates/squeal-engine/tests/assembly/remote/peer.cjs').read_text().replace('if (m === "run") return run(a, reply, log, id);',r'''if (m==='run') {
const names=a[0].map(f=>f.path).join(','); const mark=ev=>fs.appendFileSync('timing', JSON.stringify([Date.now(),ev,names,process.pid,id])+'\n'); mark('start'); return run(a,r=>{mark('end');reply(r)},log,id);
}''')
assert 'mark(' in js
class Trial:
 def __init__(self,side):
  self.tag=self.side=side;self.cli=[T/'bins'/side]
  self.d=d=P(tempfile.mkdtemp(dir=T,prefix='uu'));self.r=r=d/'repo';r.mkdir();b=d/'bin';b.mkdir();self.gate=d/('hold-run-'+file);self.w=w=d/'other'
  self.env=dict(HOME=str(d),TMPDIR=str(d),XDG_RUNTIME_DIR=str(d),PATH=str(b)+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(host),NO_COLOR='1')
  (b/'ssh').write_text(SSH);(b/'ssh').chmod(0o700)
  (d/'peer.cjs').write_text(js);(d/'peer.json').write_text(json.dumps(dict(files=files,trace=True,split=True,graph={})))
  (r/'package.json').write_text('{"type":"module"}');(r/'.gitignore').write_text('node_modules/\n.tmp/\n'); (r/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['*.spec.mjs'],maxWorkers:2}};")
  cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'},'runner':{'tierSize':2},'nodeTest':[{'name':'node','include':['**/*.test.mjs']}]}
  (r/'squeal.config.json').write_text(json.dumps(cfg))
  for f in files:(r/f).write_text('export default 0;\n')
  for a in [['init','-q','-b','main'],['add','.'],['-c','user.name=Review','-c','user.email=r@example.org','commit','-qm','seed'],['worktree','add','--detach',str(w),'HEAD']]:self.git(*a)
  for p in (d,r,w):self.install(p)
  pool=dict(target='box',start='eager',runners='all',lanes='all',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))
  (d/'.config/squeal').mkdir(parents=True);(d/'.config/squeal/pools.json').write_text(json.dumps({'repositories':{str(r):pool,str(w):pool}}))
 def install(self,r):
  (r/'node_modules').mkdir();(r/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve())
 def git(self,*a):sp.run(['git',*a],cwd=self.r,env=self.env,check=True)
 def ask(self,label,*args,body='',cwd=None,limit=35):
  start=ms()
  try:p=sp.run([*self.cli,*args],input=body,text=True,cwd=cwd or self.r,env=self.env,capture_output=True,timeout=limit)
  except sp.TimeoutExpired:print('CMD-TIMEOUT',self.tag,label);return -1
  end=ms();raw(dict(case=self.tag,start=start,end=end,cmd=' '.join(args),label=label,rc=p.returncode,text=p.stdout,err=p.stderr));text=p.stdout.strip()
  if '--json' in args and text.startswith('{'):
   a=json.loads(text);sel=a.get('selection',{});text=json.dumps([a.get('revision'),a.get('testFileCounts'),sel.get('outcome'),sel.get('testFiles')])
  print('CMD',self.tag,label,p.returncode,end-start,' '.join((text or p.stderr).split())[:580]);return p.returncode
 def hook(self,label,which='post-tool-use'):
  ev={'session-start':'SessionStart','post-tool-use':'PostToolUse','stop':'Stop'}[which];self.ask(label,'hook','codex',which,body=json.dumps(dict(cwd='.',session_id='trial',source='startup',hook_event_name=ev,stop_hook_active=False)))
 def events(self):return [json.loads(l) for l in lines(self.d/'timing') if l.endswith(']')]
 def rows(self,f):return self.db.execute('SELECT r.run_id,r.outcome,r.recorded_at FROM results r JOIN checks c ON c.id=r.check_id WHERE test_path=? ORDER BY r.recorded_at DESC LIMIT 1',(f,)).fetchone()
 def until(self,fn,timeout=6):
  end=clock()+timeout
  while clock()<end:
   if fn():return
   time.sleep(.001)
  raise Exception('timeout')
 def run(self):
  self.ask('start','start');self.hook('register','session-start');self.ask('ready','status','--wait','8000','--json',*files);time.sleep(.4)
  self.db=sqlite3.connect((self.r/'.git/squeal/store.sqlite').as_uri()+'?mode=ro',uri=True)
  print('READY',self.side,[self.rows(f) for f in files],self.events());assert all(self.rows(f) for f in files)
  self.gate.touch();index=len(self.events());(self.r/file).write_text('export default 1;\n');self.until(lambda:any(e[1]=='start' and file in e[2] for e in self.events()[index:]))
  a=next(e for e in self.events()[index:] if e[1]=='start' and file in e[2]);print('HELD',self.side,a)
  def pending():return not any(e[1]=='end' and e[3:]==a[3:] for e in self.events()[index:])
  for f in [v,peer]:
   samples=[]
   try:
    for i in range(26):
     time.sleep((13+i*7%25)*.001);old=self.rows(f);n=len(self.events());edit=ms();(self.r/f).write_text(f'export default {i+1};\n')
     self.until(lambda:self.rows(f)!=old);save=ms();row=self.rows(f);events=self.events()[n:];assert pending(),events
     (start,_,_,pid,idx),(end,_,_,pid2,idx2)=[e for e in events if f in e[2]];assert (pid,idx)==(pid2,idx2)
     raw(dict(case=self.side,file=f,i=i,edit=edit,start=start,end=end,save=save,row=row,events=events));samples.append([start-edit,save-end,row[2]-end]);print('TIME',self.side,f,i,samples[-1],pid,row)
   except Exception:print('MISSED',self.side,f);traceback.print_exc();self.ask('missed','status','--full')
   for name,s in zip(['edit-start','end-visible','end-record'],zip(*samples)):print('LATENCY',self.side,f,name,len(s),min(s),st.median(s),round(st.mean(s),2),sorted(s)[int(len(s)*.95)],max(s))
  (self.w/v).write_text('export default 400;\n');n=len(self.events());self.ask('second','start',cwd=self.w);self.ask('second-wait','status','--wait','5000','--json',v,cwd=self.w);print('SECOND',self.side,self.events()[n:],pending());self.gate.unlink();self.ask('released','status','--wait','7000','--json',*files);self.ask('second-end','status','--wait','4000','--json',*files,cwd=self.w)
for side in ['base','head']:
 t=Trial(side)
 try:t.run()
 except Exception:print('PROBE-ERROR',side);traceback.print_exc();t.ask('error','status','--full');print(t.events()[-12:],lines(t.d/'calls')[-40:])
 finally:
  if t.gate.exists():t.gate.unlink()
  t.ask('stop','stop');raw(dict(case=side,events=t.events(),calls=lines(t.d/'calls')))

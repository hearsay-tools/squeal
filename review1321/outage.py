from probe import *
import traceback
class Probe(Bed):
 def __init__(self,side,kind):
  super().__init__(side);self.side=side;self.kind=kind;self.sid=str(uuid.uuid4());self.start_time=now();self.exe=self.base/'squeal';shutil.copy2(self.binary,self.exe);self.squeal=[str(self.exe)]
  w=self.home/'git';w.write_text(w.read_text().replace('if [ "$mode" = permanent ]','if [ "$mode" = hang ] || [ "$mode" = permanent ]').replace('slow) sleep 7;;','hang) exec sleep 15;;'))
 def out(self,*values):print(' '.join(map(str,[self.side,self.kind,round(now()-self.start_time,3),*values])),flush=True)
 def cpu(self):
  if not hasattr(self,'pid'):
   ps=[]
   for p in Path('/proc').iterdir():
    if not p.name.isdigit():continue
    try:
     if os.readlink(p/'exe')==str(self.exe):ps.append(p)
    except OSError:pass
   self.out('PROCESSES',[(p.name,(p/'comm').read_text().strip()) for p in ps]);assert ps
   self.pid=max(ps,key=lambda p:sum(int(v) for v in (p/'stat').read_text().rsplit(')',1)[1].split()[11:15]))
  a=(self.pid/'stat').read_text().rsplit(')',1)[1].split();return [int(x)/os.sysconf('SC_CLK_TCK') for x in a[11:15]]
 def runs(self):return self.sql('select revision,end_state from runs order by started_at')
 def hook(self,event):
  name={'SessionStart':'session-start','PreToolUse':'pre-tool-use','PostToolBatch':'post-tool-batch'}[event];data=dict(cwd=str(self.r),session_id=self.sid,hook_event_name=event)
  if event=='SessionStart':data.update(source='startup')
  if event=='PreToolUse':data.update(tool_name='Read',tool_input={'file_path':str(self.r/'db/x')})
  if event=='PostToolBatch':data.update(tool_calls=[dict(tool_name='Read',tool_use_id=str(uuid.uuid4()),tool_input={'file_path':str(self.r/'db/x')})])
  t=now();cmd=[self.exe,'hook','claude-code',name]
  try:
   res=sp.run(cmd,cwd=self.r,env=dict(self.env,CLAUDE_PROJECT_DIR=str(self.r),CLAUDE_PLUGIN_ROOT=str(src/'plugins/claude-code')),text=True,input=json.dumps(data),capture_output=True,timeout=4);elapsed=round(now()-t,3)
   self.out('HOOK',event,res.returncode,elapsed,repr((res.stdout+res.stderr)[:250]));return elapsed
  except sp.TimeoutExpired:self.out('HOOK TIMEOUT',event);return 4
 def go(self):
  self.simple();self.put('db/x','P0');self.put('branch','P');self.put('test/a.test.mjs',"""import test from 'node:test';import fs from 'node:fs';
test('d',async()=>{let t=fs.readFileSync('db/x','utf8');if(t==='P1'){fs.writeFileSync('../started','1');while(!fs.existsSync('../free'))await new Promise(r=>setTimeout(r,15));fs.writeFileSync('../ended','1')}if(t[0]==='F')throw Error('failure after git comes back')});""");self.init();self.start('P');self.hook('SessionStart');sleep(.65);self.put('db/x','P1');assert wait(lambda:(self.base/'started').exists(),10),self.say('status','--full');self.out('GATED',self.runs());cpu0=self.cpu();first=len(lines(self.calls));self.start_time=now();verb='status' if self.kind=='hang' else self.kind
  self.gate(0,verb,'hang' if self.kind=='hang' else 'permanent');self.put('db/x','F2');self.put('new','x');(self.r/'empty').mkdir();hit=wait(lambda:self.hits.exists(),3);self.out('HIT',hit,lines(self.hits)[:1]);(self.base/'free').touch();hooks=[];last=0
  for j,point in enumerate([1,4,11,22,36,55,80,105,113]):
   sleep(max(0,self.start_time+point-now()));self.out('READ',self.vec() or '-',self.runs(),len(lines(self.hits)),(self.base/'ended').exists());hooks.append(self.hook('PreToolUse' if j%2==0 else 'PostToolBatch'))
   try:
    t=now();say=self.sq(self.r,'status',ok=False,wait=6);self.out('STATUS',round(now()-t,3),repr(say[:820]));last=say
   except sp.TimeoutExpired:self.out('STATUS timeout')
  sleep(max(0,self.start_time+120-now()));cpu=[round(a-b,3) for a,b in zip(self.cpu(),cpu0)];calls=lines(self.calls)[first:];self.out('MEASURE',len(calls),dict(collections.Counter(calls)),len(lines(self.hits)),cpu,round(sum(cpu),3),max(hooks),self.runs());self.off()
  t=now();res=sp.run([self.exe,'status','--wait','20000','test/a.test.mjs'],cwd=self.r,env=self.env,text=True,capture_output=True,timeout=25);self.out('REPAIRED',res.returncode,round(now()-t,3),self.vec(),self.runs(),repr((res.stdout+res.stderr)[:700]))
  sleep(2);self.out('AFTER',self.vec(),self.runs(),repr(self.say('status')[:550]))
def job(side,kind):
 b=Probe(side,kind)
 try:b.go()
 except Exception:b.out('ERROR',repr(traceback.format_exc()));raise
 finally:(b.base/'free').touch();b.end()
if __name__=='__main__':
 with ThreadPoolExecutor(4) as pool:
  tasks=[pool.submit(job,sys.argv[1],kind) for kind in ['status','ls-files','check-ignore','hang']]
  for task in tasks:task.result()

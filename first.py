from scene import *
class Slow(Scene):
 def cli(self,r,*a):
  if a[0]=='start':
   self.t=now();self.label='firstlook_marker'
   (r/'x.test.mjs').write_text("import test from 'node:test';test('fail',()=>{throw Error('firstlook_marker')});")
   cfg=r/'squeal.config.json';cfg.write_text(json.dumps({**json.loads(cfg.read_text()),'baseline':dict(onStart='lookup-then-run-missing')}))
   git=self.d/'git';self.trigger=self.d/'git.hold'
   git.write_text('''#!/bin/sh
case " $* " in *" ls-files "*)
 if mkdir "$0.hold" 2>/dev/null; then
   sleep '''+str(self.delay)+'''
   touch "$0.open"
 fi;;
esac
exec /usr/bin/git "$@"
''');git.chmod(0o700)
   self.env['PATH']=str(self.d)+':'+self.env['PATH']
   start=sp.Popen([exe[self.v],'start'],cwd=r,env=self.env,text=True,stdout=sp.PIPE,stderr=sp.PIPE)
   self.start=start
   wait=threading.Event()
   for _ in range(500):
    if self.trigger.exists():break
    wait.wait(.01)
   self.held=now();print('HELD',self.v,self.delay,self.trigger.exists(),round(self.held-self.t,3),start.poll());return
  return super().cli(r,*a)
class Track(Relay):
 def __init__(self,a):
  self.closed=[];self.answers=[];self.ready=threading.Event();super().__init__(a,'track')
 def forward(self,c):
  try:
   with c,socket.socket(socket.AF_UNIX) as u:
    u.connect(str(self.real));c.sendall(frame(u));req=frame(c);body=req[5:];poll=b'"poll"' in body
    if poll:self.polls.append(now()); self.started.set()
    u.sendall(req);resp=frame(u);c.sendall(resp)
    if poll:
     self.answers.append(now());self.ready.set();u.recv(1);self.closed.append(now())
  except (OSError, EOFError):pass

def first(v,delay):
 Slow.delay=delay;a=Slow(v,1);r=a.roots[0];s='fast';p=None
 ms=lambda x:round(1000*(x-a.held))
 try:
  print('SESSION',v,a.hook(r,s,'session-start')[:180],ms(now()));print('PROMPT',v,a.hook(r,s,'user-prompt-submit')[:180],ms(now()))
  q=Track(a);p=a.hook(r,s,'waiter','UserPromptSubmit',more=dict(XDG_RUNTIME_DIR=str(q.folder)),ms=25000)
  print('start poll',q.ready.wait(3),ms(now()),p.poll());time.sleep(.12)
  wt=hashlib.sha256(str(r).encode()).hexdigest()[:16]
  with sqlite3.connect(a.db) as c:
   c.execute('begin immediate');k,t=c.execute("select key,value from meta where key like 'turn:%' and key like ?",('%'+wt+'%',)).fetchone();row=json.loads(t);print('BEFORE',v,ms(now()),row);assert row[s+'\nmain']['turn']=='in-turn'
   row[s+'\nmain']=dict(turn='idle',testFiles=[],newTestFiles=True,keys={});c.execute('update meta set value=? where key=?',(json.dumps(row),k))
  print('FOREIGN END',v,delay,ms(now()),turn(a,r,s), 'still held',not (a.d/'git.open').exists())
  try:rc=p.wait(19)
  except sp.TimeoutExpired:
   print('UNREADY',v,delay,'polls',list(map(ms,q.polls)),'answers',list(map(ms,q.answers)),'closed',list(map(ms,q.closed)),turn(a,r,s));print(call([exe[v],'status','--full'],r,a.env,check=False).stdout[:900]);rc=p.wait(44)
  ended=ms(now());err=p.stderr.read();out=p.stdout.read();after=a.hook(r,s,'post-tool-batch');print('FIRST',v,delay,rc,ended,'once' if a.label in err and not out and a.label not in after else 'MISS', 'polls',list(map(ms,q.polls)), 'answers',list(map(ms,q.answers)), 'closed',list(map(ms,q.closed)),err[:220],out[:140],after[:140]);q.done.set();q.server.close()
 finally:
  print('START output',a.start.communicate(timeout=31)[0][:280]);
  if p and p.poll() is None:a.hook(r,s,'user-prompt-submit');p.wait(4)
  a.stop()
bad=0
for delay in [8,5,10]:
 for version in ['head','base']:
  try:first(version,delay)
  except Exception:
   import traceback;traceback.print_exc();bad+=1
assert not bad

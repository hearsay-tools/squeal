import os,sys,shutil,json,subprocess as sp,time,tempfile,pty,select,threading,traceback,hashlib,signal
from pathlib import Path as P
T=P(os.environ['TMPDIR']); src=P.cwd(); wh=os.environ['WH']; native=src/'rust/target/debug/squeal'; stable=src/'plugins/pi/dist/cli/squeal.mjs'
now=time.monotonic
class Case:
 def __init__(self):
  self.h=h=P(tempfile.mkdtemp(dir=T,prefix='s'))
  self.e={'HOME':str(h),'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1','SQUEAL_RELEASE_SOURCE':str(T/'assets'),'SQUEAL_RUNNER_HOST':str(src/'plugins/claude-code/dist/cli/squeal.mjs')}
  for key,d in dict(TMPDIR='t',XDG_RUNTIME_DIR='r',XDG_CONFIG_HOME='cfg',XDG_CACHE_HOME='c',XDG_STATE_HOME='state',XDG_DATA_HOME='data',SQUEAL_NATIVE_HOME='native',SQUEAL_BIN_DIR='bin',CLAUDE_CONFIG_DIR='claude',CODEX_HOME='codex').items():
   self.e[key]=str(h/d)
   if d in ('r','t','bin'): (h/d).mkdir(mode=0o700)
  assert len(str(h/'r/squeal/squeal-1234567890123456.sock'))<104
  self.launch=h/'bin/squeal';self.link=h/'native/current';shutil.copy2(src/'plugins/claude-code/bin/squeal-launcher',self.launch)
  self.ver=['--version','0.1.812'];self.sh=['sh',src/'install.sh','--native',*self.ver,'--antigravity'];self.rs=[native,'update',*self.ver]
 def run(self,*a,cwd=None,inp=b'',check=True,timeout=30):
  x=sp.run(a,cwd=cwd or self.h,env=self.e,input=inp,capture_output=True,timeout=timeout)
  if check and x.returncode:raise Exception(a,x.returncode,x.stdout[-500:],x.stderr[-1000:])
  return x
 def repo(self,name):
  p=self.h/name;p.mkdir();(p/'node_modules').mkdir();(p/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'interrupt':{'onRegression':True}}));(p/'a.test.mjs').write_text("import test from 'node:test';test('transition',()=>{});")
  self.run('git','init','-q',cwd=p);self.run('git','add','.',cwd=p);self.run('git','-c','user.name=Review','-c','user.email=test@example.org','commit','-qm','setup',cwd=p);return p

def ordinary(k):
 f=Case();a=f.sh if k=='sh' else f.rs;t=now();x=f.run(*a,'--yes');print('ORDINARY',k,round(now()-t,3),x.returncode,f.link.readlink(),x.stderr.decode()[-160:])

def wait(pred,label,t=12):
 until=now()+t
 while not pred():
  if now()>until: raise Exception(label)
  time.sleep(.025)

def race(k,mode):
 f=Case();h=f.h;main=f.repo('main');linked=h/'linked';f.run('git','worktree','add','-q','--detach',linked,cwd=main);(linked/'node_modules').mkdir();orig=f.launch.read_bytes();cmd=f.rs if k=='rs' else f.sh
 oldlog=h/'old.log'; preload=h/'linger.mjs';exitmark=h/'leaving';go=h/'go';done=h/'done';kids=[];frozen=[]
 preload.write_text('''import fs from 'node:fs';
if(process.argv[2]==='daemon') process.on('exit',()=>{
 fs.writeFileSync(process.env.HOME+'/leaving',String(process.pid));
 const a=new Int32Array(new SharedArrayBuffer(4));
 for(let t=Date.now();Date.now()-t<25000 && !fs.existsSync(process.env.HOME+'/go');) Atomics.wait(a,0,0,15);
});''')
 def spawn(args,cwd=h,log=oldlog):
  p=sp.Popen(args,cwd=cwd,env=f.e,stdin=sp.DEVNULL,stderr=open(log,'wb'),stdout=sp.DEVNULL);kids.append(p);return p
 id=hashlib.sha256(str(linked).encode()).hexdigest()[:16];socket=h/f'r/squeal-{id}.sock';lock=main/f'.git/squeal/locks/{id}.sqlite'
 def fake(where,so,lk,label):
  script=h/'squeal.mjs';script.write_text('''import fs from 'node:fs';import net from 'node:net';
const fd=fs.openSync(process.env.LOCK,'a');const s=net.createServer(x=>x.end('serving'));s.listen(process.env.SOCK);
if(process.env.LABEL==='old') {const timer=setInterval(()=>{if(fs.existsSync(process.env.HOME+'/drop')){clearInterval(timer);fs.closeSync(fd);fs.writeFileSync(process.env.HOME+'/leaving',String(process.pid))}},10)}
setTimeout(()=>process.exit(0),45000);''')
  lk.parent.mkdir(parents=True,exist_ok=True);f.e.update(LOCK=str(lk),SOCK=str(so),LABEL=label);return spawn(['node',script,'daemon',where],log=h/(label+'.log'))
 try:
  if mode=='live':old=fake(linked,socket,lock,'old')
  else:old=spawn(['node','--import',preload,stable,'daemon',linked],linked)
  wait(lambda: socket.exists() and lock.exists() or old.poll()!=None,'old not listening');time.sleep(.45);assert old.poll()==None and socket.exists(),oldlog.read_text()[-500:]
  if mode in ('rename','return','before'):
   other=f.repo('other');live=spawn([native,'--serve-live',other/'.git'],other,h/'native.log');wait(lambda:bool(list((h/'r/squeal').glob('*.sock'))),'no native');f.run(native,'start',cwd=other);time.sleep(.6)
  if mode=='before':
   live.send_signal(signal.SIGSTOP);frozen.append(live);other.rename(h/'moved');go.touch()
   x=f.run(*cmd,'--yes',check=False);print('BEFORE',x.returncode,'current',f.link.is_symlink(),'launcher unchanged',orig==f.launch.read_bytes(),'daemon',live.poll(),x.stderr.decode()[-530:]);return
  master,slave=pty.openpty();x=sp.Popen(cmd,cwd=h,env=f.e,stdin=slave,stdout=sp.PIPE,stderr=sp.STDOUT);kids.append(x);os.close(slave);lines=b'';seen=0;start=now();first=None;extra=None
  while x.poll() is None:
   assert now()-start<45,lines[-900:]
   if not select.select([x.stdout],[],[],.2)[0]:continue
   lines+=os.read(x.stdout.fileno(),65536)
   if lines.count(b'[y/N] ')>seen:
    seen+=1;print('PROMPT',mode,seen,lines.decode()[-530:]);
    if seen==1:
     assert f'PID {old.pid}:'.encode() in lines
     if mode in ('rename','return'): assert f'PID {live.pid}:'.encode() in lines
     if mode=='live':(h/'drop').touch()
     else:f.run('git','worktree','remove','--force',linked,cwd=main)
     wait(exitmark.exists,'no exit marker',15);assert exitmark.read_text()==str(old.pid)
     first=now()
    os.write(master,b'y\n')
    if seen==1:
     if mode in ('rename','return','replacement'):
      time.sleep(1.35);print('AT MUTATION',mode,x.poll(),old.poll())
      if mode in ('rename','return'):
       live.send_signal(signal.SIGSTOP);frozen.append(live);other.rename(h/'moved');extra=live
       if mode=='return':
        time.sleep(.18);(h/'moved').rename(other);live.send_signal(signal.SIGCONT);frozen.clear();print('BACK AT ORIGINAL',live.poll())
      else:
       j=hashlib.sha256(str(main).encode()).hexdigest()[:16];so=h/f'r/squeal-{j}.sock';lk=main/f'.git/squeal/locks/{j}.sqlite';extra=fake(main,so,lk,'new');wait(so.exists,'no new socket')
     if mode!='live':
      def release():
       time.sleep(1.8 if mode in ('replacement','rename','return') else 3.2);go.touch();old.wait(timeout=7)
      threading.Thread(target=release,daemon=True).start()
  lines+=x.stdout.read();os.close(master);print('RESULT',k,mode,x.returncode,'secs',round(now()-(first or start),2),'prompts',seen,'current',f.link.is_symlink(),'launcher unchanged',orig==f.launch.read_bytes(),'old',old.poll(),'other',extra.poll() if extra else '-',lines.decode()[-850:]);print('OLD',oldlog.read_text()[-320:])
  if mode=='live':
   import socket as net
   with net.socket(net.AF_UNIX) as s:s.connect(str(socket));print('STILL',s.recv(50))
  if mode=='rename':
   print('ALIVE',extra.poll(),[os.readlink(a) for a in P('/proc',str(extra.pid),'fd').glob('*') if a.exists() and 'daemon-lifetime' in os.readlink(a)])
  assert seen>=1
 except Exception:
  for file in h.glob('*.log'):print(file.name,file.read_text()[-600:])
  raise
 finally:
  go.touch()
  for p in frozen:
   if p.poll()==None:p.send_signal(signal.SIGCONT)
  for p in kids:
   if p.poll()==None:
    p.terminate()
    try:p.wait(timeout=2)
    except sp.TimeoutExpired:p.kill();p.wait()

errors=[]
def trial(fn,*args):
 print('CASE',fn.__name__,*args,flush=True)
 try:fn(*args)
 except Exception:traceback.print_exc();errors.append((fn.__name__,args))


def hook():
 f=Case();f.e.pop('SQUEAL_RUNNER_HOST');plug=f.h/'.gemini/config/plugins/squeal';shutil.copytree(src/'plugins/antigravity',plug);run=plug/'hooks/run';original=run.read_bytes();declarations=json.loads((plug/'hooks.json').read_text())['squeal']
 def call(ev,inp):
  name={'start':'SessionStart','tool':'PreToolUse','pre':'PreInvocation','stop':'Stop','slow':'Stop'}[ev];item=declarations[name][int(ev=='slow')];cmd=(item['hooks'][0] if ev=='tool' else item)['command'];return f.run('sh','-c',cmd,cwd=plug,inp=inp,timeout=24).stdout
 def payload(ev,n=1):return (json.dumps(dict(cwd=str(repo),conversationId=sid,hookEventName={'start':'SessionStart','tool':'PreToolUse','pre':'PreInvocation','stop':'Stop','slow':'Stop'}[ev],invocationNum=n,toolCall={'name':'edit_file','args':{}},fullyIdle=True,terminationReason='NO_TOOL_CALL',extra='"$foo \\ %s 雪 café '+('z'*70000)),separators=(',',':'),ensure_ascii=False)+'\n\n').encode()
 def switch():print('UPDATE',f.run(*f.rs,'--yes').stdout.decode()[-150:])
 def back():
  print('BACK',f.run(f.launch,'update','--rollback','--yes').stdout.decode()[-160:]);assert run.read_bytes()==original and not f.link.exists();print('RESTORED',hashlib.sha256(original).hexdigest())
 switch();back();switch()
 f.e['PLUGIN_ROOT']=str(plug);f.e['PLUGIN_DATA']=str(f.h/'plugdata');(f.h/'plugdata').mkdir();f.e.pop('CLAUDE_CONFIG_DIR');f.e.pop('CODEX_HOME')
 for ev in ['pre','tool','stop','slow']:
  repo=f.repo('r'+ev);sid='session-'+ev
  if ev=='slow':
   cf=repo/'squeal.config.json';cfg=json.loads(cf.read_text());cfg.update(slow={'include':['a.test.mjs'],'trigger':'idle','maxLoadPerCpu':1000},stop={'requireSlowSuite':True,'blockOnKnownFailures':True,'slowWaitMs':12000});cf.write_text(json.dumps(cfg));(repo/'fast.test.mjs').write_text("import test from 'node:test';test('fast',()=>{});")
   f.run('git','add','.',cwd=repo);f.run('git','-c','user.name=Review','-c','user.email=test@example.org','commit','-qm','slow',cwd=repo)
  def status():return json.loads(f.run(f.launch,'status','--json',cwd=repo,check=False).stdout)
  def verdict(goal):
   x=f.run(f.launch,'status','--wait','12000','--json','a.test.mjs',cwd=repo,check=False);v=json.loads(x.stdout)['selection'];print('VERDICT',ev,goal,v.get('result'),x.returncode);assert v['result']==goal,str(v)[:520]
  def receive(k,n=1):
   out=call(k,payload(k,n));print('HOOK',ev,k,n,len(out),out.decode()[:1100]);return out
  try:
   print('START',f.run(f.launch,'start',cwd=repo).stdout[:120]);
   if ev=='slow':
    z=f.run(f.launch,'run','--slow','--wait','15000',cwd=repo,check=False);print('SLOW BASE',z.returncode,z.stdout[-210:],status().get('slowTier'));assert z.returncode==0 and status()['slowTier']['current']==1
   else:verdict('pass')
   receive('start');receive('pre',0);receive('pre',1)
   for failed in [True,False]:
    if not failed:receive('pre',0)
    (repo/'a.test.mjs').write_text("import test from 'node:test';test('transition',async()=>{"+('await new Promise(r=>setTimeout(r,1400));' if ev=='slow' else '')+("throw Error('BROKE');" if failed else 'return 42;')+'});\n');time.sleep(1)
    if ev=='slow':print('SLOW PRE',status().get('slowTier'));receive('stop')
    else:verdict('fail' if failed else 'pass');time.sleep(.65)
    msg=receive(ev)
    if ev=='slow':print('SLOW AFTER',status().get('slowTier'),len(status()['knownFailures']))
    if ev in ['tool','slow'] or not msg:receive('pre',2)
  except Exception:
   traceback.print_exc();errors.append(ev);print('DIAG',str(status())[:3500]);print('WHY',f.run(f.launch,'why','a.test.mjs',cwd=repo,check=False).stdout[-1400:]);
   for path in f.h.rglob('*.log'):
    if path.is_file():print('LOG',path.name,path.read_bytes()[-700:])
  finally:f.run(f.launch,'stop',cwd=repo,check=False)
 back()
trial(hook)
if wh=='head':
 for m in ['before','rename','return','ending']:trial(race,'sh',m)
print('ERRORS',errors);sys.exit(bool(errors))

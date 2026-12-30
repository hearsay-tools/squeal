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

def hook():
 f=Case(); plug=f.h/'.gemini/config/plugins/squeal';shutil.copytree(src/'plugins/antigravity',plug);run=plug/'hooks/run';original=run.read_bytes();declarations=json.loads((plug/'hooks.json').read_text())['squeal']
 def call(ev,inp):
  name={'start':'SessionStart','tool':'PreToolUse','pre':'PreInvocation','stop':'Stop','slow':'Stop'}[ev];item=declarations[name][int(ev=='slow')];cmd=(item['hooks'][0] if ev=='tool' else item)['command'];return f.run('sh','-c',cmd,cwd=plug,inp=inp,timeout=8).stdout
 def payload(ev,n=1):return (json.dumps(dict(cwd=str(repo),conversationId=sid,hookEventName={'start':'SessionStart','tool':'PreToolUse','pre':'PreInvocation','stop':'Stop','slow':'Stop'}[ev],invocationNum=n,toolCall={'name':'edit_file','args':{}},fullyIdle=True,terminationReason='NO_TOOL_CALL',extra='"$foo \\ %s 雪 café '+('z'*70000)),separators=(',',':'),ensure_ascii=False)+'\n\n').encode()
 def switch():print('UPDATE',f.run(*f.rs,'--yes').stdout.decode()[-150:])
 def back():
  print('BACK',f.run(f.launch,'update','--rollback','--yes').stdout.decode()[-160:]);assert run.read_bytes()==original and not f.link.exists();print('RESTORED',hashlib.sha256(original).hexdigest())
 switch();back();switch()
 for ev in ['pre','tool','stop','slow']:
  repo=f.repo('r'+ev);sid='session-'+ev
  def verdict(goal):
   x=f.run(f.launch,'status','--wait','15000','--json','a.test.mjs',cwd=repo,check=False);v=json.loads(x.stdout)['selection'];print('VERDICT',ev,goal,v.get('result'),x.returncode);assert v['result']==goal,str(v)[:520]
  def receive(k,n=1):
   out=call(k,payload(k,n));print('HOOK',ev,k,len(out),out.decode()[:340]);return out
  try:
   print('START',f.run(f.launch,'start',cwd=repo).stdout[:120]);verdict('pass');receive('start');receive('pre',0)
   for failed in [True,False]:
    (repo/'a.test.mjs').write_text("import test from 'node:test';test('transition',()=>{"+("throw Error('BROKE');" if failed else 'return 42;')+'});\n');time.sleep(.8);verdict('fail' if failed else 'pass');time.sleep(.35)
    if ev=='slow':receive('stop')
    msg=receive(ev)
    if ev in ['tool','slow'] or not msg:receive('pre',2)
  except Exception: traceback.print_exc()
  finally: f.run(f.launch,'stop',cwd=repo,check=False)
 back()
 # Observe exact guard bytes separately from the semantic checks above, in a copy of the generated script.
 switch();w=plug/'hooks/record';tap=f.h/'tap';tap.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >&2\ncat\n');tap.chmod(0o755);script=run.read_text();path=str(f.link/'bin/squeal');assert path in script;w.write_text(script.replace(path,str(tap)));w.chmod(0o755)
 for ev in ['start','pre','tool','stop','slow']:
  for inp in [b'',payload(ev),b'"$ \\ %s \n\n']:
   arg={'pre':'pre-invocation','tool':'pre-tool-use','stop':'stop','slow':'stop-slow','start':'session-start'}[ev];z=f.run(w,*([] if ev=='start' else ['--if-squeal']),'node','--disable-warning=ExperimentalWarning','./dist/'+arg+'.mjs',cwd=plug,inp=inp);print('BYTES',arg,len(inp),len(z.stdout),inp==z.stdout,z.stderr.decode().strip())
 back()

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

def folder():
 def pair():
  f=Case();data=f.h/'data/squeal';pi=data/'pi/0.1.812';op=data/'opencode/0.1.812'
  for d in [pi,op]:d.parent.mkdir(parents=True,exist_ok=True)
  return f,pi,op
 def files(f,pi,op):
  return {str(a.relative_to(f.h)):(a.stat().st_mode & 0o7777,a.read_bytes().replace(bytes(f.h),b'HOME')) for d in [pi,op] for a in d.rglob('*') if a.is_file()}
 def sh(f):return f.run(*f.sh[:-1],'--pi','--opencode','--yes',check=False)
 def rs(f):return f.run(*f.rs,'--yes',check=False)
 def note(tag,x):print('FOLDER',tag,x.returncode,x.stderr.decode()[-220:])
 f,pi,op=pair();x=sh(f);note('sh',x);a=files(f,pi,op);assert a
 x=rs(f);note('sh->rs',x);print('SH RS DELTA',[k for k in set(a)|set(files(f,pi,op)) if a.get(k)!=files(f,pi,op).get(k)])
 g,p,o=pair();x=rs(g);note('rs',x);b=files(g,p,o);assert b
 print('WRITER DIFF',len(a),len(b),[k for k in set(a)|set(b) if a.get(k)!=b.get(k)])
 for fault in ['bytes','missing','mode','binary','partial']:
  path={'bytes':p/'entry.mjs','missing':o/'bin/squeal','mode':p/'package.json','binary':g.link.resolve()/'dist/cli/lint-worker.mjs','partial':o/'shims/client/index.mjs'}[fault];data=path.read_bytes();mode=path.stat().st_mode
  if fault=='mode':path.chmod(0o600)
  elif fault=='missing':path.rename(g.h/'aside')
  else:path.write_bytes(data[:6])
  before=files(g,p,o);hist=(g.h/'native/previous.json').read_bytes();x=sh(g);note('bad-'+fault,x);print('REFUSAL',fault,before==files(g,p,o),hist==(g.h/'native/previous.json').read_bytes())
  if fault=='missing':(g.h/'aside').rename(path)
  else:path.write_bytes(data);path.chmod(mode)
 x=sh(g);note('rs->sh',x);print('TAKEOVER INTACT',b==files(g,p,o));note('repeat',sh(g));note('rollback',g.run('sh',src/'install.sh','--rollback','--yes',check=False))
 # A versioned file present before the first update has a rollback original.
 f,pi,op=pair();pi.mkdir();entry=pi/'entry.mjs';orig=b'// before native switch\n';entry.write_bytes(orig);x=rs(f);note('saved',x)
 hist=f.h/'native/previous.json'
 def backup():return next((r['original'] for r in json.loads(hist.read_text())['originals'] if r['path']==str(entry)),None)
 print('ORIGINAL BEFORE',backup());x=sh(f);note('adopt',x);print('ORIGINAL AFTER',backup());x=f.run('sh',src/'install.sh','--rollback','--yes',check=False);note('restore',x);print('ORIGINAL RESTORED',entry.exists() and entry.read_bytes()==orig,'exists',entry.exists())
for m in ['before','rename','return','ending']:trial(race,'sh',m)
trial(folder)
print('ERRORS',errors);sys.exit(bool(errors))

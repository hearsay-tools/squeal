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


import socket, sqlite3

def frame(sock):
 def get(n):
  b=b''
  while len(b)<n:
   data=sock.recv(n-len(b))
   if not data:raise EOFError()
   b+=data
  return b
 return get(int.from_bytes(get(4),'big'))
def pack(b):return len(b).to_bytes(4,'big')+b
def sessions():
 f=Case();f.e.pop('SQUEAL_RUNNER_HOST');f.run(*f.rs,'--yes');repo=f.repo('test');path=repo/'squeal.config.json';cfg=json.loads(path.read_text());cfg['env']={'allowlist':['SAMPLE_PROJECT_FLAG','HOME']};path.write_text(json.dumps(cfg));f.e['SAMPLE_PROJECT_FLAG']='original-fixture';h=f.h
 def status(goal):
  x=f.run(f.launch,'status','--wait','12000','--json','a.test.mjs',cwd=repo,check=False);v=json.loads(x.stdout)['selection'];print('VERDICT',goal,v.get('result'),x.returncode,str(v)[:380]);return v.get('result')==goal
 def hook(sid,name='session-start',env={},harness='claude-code',extra={}):
  payload={'cwd':str(repo),'session_id':sid,'source':'startup','hook_event_name':''.join(x.title() for x in name.split('-')),'tool_name':'Read','tool_input':{},**extra}
  if harness=='antigravity':payload=dict(cwd=str(repo),conversationId=sid,hookEventName=payload['hook_event_name'],invocationNum=1,toolCall={'name':'edit_file','args':{}},fullyIdle=True,terminationReason='NO_TOOL_CALL')
  start=now()
  x=sp.run([f.launch,'hook',harness,name],env={**f.e,**env},cwd=repo,input=json.dumps(payload).encode(),capture_output=True,timeout=6);ms=int((now()-start)*1000)
  print('EVENT',sid,name,x.returncode,ms,'output',len(x.stdout),'leak',any(s in x.stdout+x.stderr for s in [b'original-fixture',b'changed-fixture']),'hash',hashlib.sha256(x.stdout).hexdigest()[:14],x.stdout.decode()[:205],x.stderr.decode()[:100]);return x.stdout
 def active(sid):
  db=repo/'.git/squeal/store.sqlite';
  with sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True) as c:return c.execute('SELECT count(*) FROM consumers WHERE session_id=?',(sid,)).fetchone()[0]
 print('START',f.run(f.launch,'start',cwd=repo).stdout[:110]);good=status('pass');real=next((h/'r/squeal').glob('*.sock')); print('SOCKET',real.name,active('x'))
 def relay(mode,sid,source="startup"):
  alt=P(tempfile.mkdtemp(dir=h,prefix='ro'));(alt/'squeal').mkdir(mode=0o700);pth=alt/'squeal'/real.name;listener=socket.socket(socket.AF_UNIX);listener.bind(str(pth));pth.chmod(0o600);listener.listen(32);tags=[];actions=[]
  def conn(client):
   try:
    with client,socket.socket(socket.AF_UNIX) as upstream:
     upstream.connect(str(real));client.sendall(pack(frame(upstream)));query=frame(client);tag=query[0];tags.append(tag)
     if mode=='slow':time.sleep(2.4);return
     if mode=='after' and tag==12 and 11 in tags and not actions:
      actions.append('drop-post');return
     if mode=='last' and tag==9 and not actions:
      actions.append('drop-completion');return
     refusal=mode in ['once','always','twice','slow650','slow920','slow1600','slow2200'] and b'["preflight"' in query and (not actions or mode=='always' or (mode=='twice' and len(actions)<2) or mode in ['slow650','slow920'])
     if refusal:
      actions.append('refuse');body=json.loads(query[1:]);body[-1]=None;query=bytes([7])+json.dumps(body,separators=(',',':'),ensure_ascii=False).encode()
     upstream.sendall(pack(query));reply=frame(upstream);r=json.loads(reply)
     if refusal and mode.startswith('slow'):time.sleep(int(mode[4:])/1000)
     if refusal:reply=json.dumps(r[:2]+[False,1],separators=(',',':')).encode()
     if mode in ['lost','ended','ended-seen'] and tag==11 and not actions and r[2]:
      actions.append('opened');print('OPEN',mode,active(sid))
      if mode in ['ended','ended-seen']:
       hook(sid,'session-end');print('ENDED',mode,active(sid))
      if mode!='ended-seen':actions.append('lost');return
     client.sendall(pack(reply))
   except (EOFError,BrokenPipeError,ConnectionResetError):pass
   except Exception:traceback.print_exc();errors.append(mode)
  def serve():
   while True:
    try:c,_=listener.accept()
    except OSError:return
    threading.Thread(target=conn,args=(c,),daemon=True).start()
  threading.Thread(target=serve,daemon=True).start();out=hook(sid,env={'XDG_RUNTIME_DIR':str(alt)},extra={'source':source});listener.close();print('RELAY',mode,tags[:40],actions,'opens',tags.count(11),'active',active(sid));return out
 try:
  for harness in ['claude-code','codex','antigravity']:
   post={'claude-code':'post-tool-batch','codex':'post-tool-use','antigravity':'pre-invocation'}[harness]
   for key in ['ordinary','CI','HOME','node','git','SAMPLE_PROJECT_FLAG']:
    val='changed-fixture';env={key:val} if key!='ordinary' else {}
    if key=='HOME':
     p=h/val;p.mkdir(exist_ok=True);env={key:str(p)}
    if key in ['node','git']:
     p=h/(key+val);p.mkdir(exist_ok=True)
     if not (p/key).exists():(p/key).symlink_to(shutil.which(key))
     env={'PATH':str(p)+':'+f.e['PATH']}
    sid=harness+'-'+key;seq=['session-start','session-start','pre-tool-use',post,'stop'];outs=[hook(sid,n,env,harness,{'tool_calls':[{'tool_name':'Read','tool_input':{}}]}) for n in seq]
    print('MATRIX',sid,[len(v) for v in outs], 'mentions',[(v.count(b'No results'),(b'`'+key.encode()+b'`') in v) for v in outs if v], 'same-norm',hashlib.sha256(outs[0].replace(bytes(h),b'PLACE')).hexdigest()[:14]);
    if harness!='antigravity' and key in ['HOME','CI','SAMPLE_PROJECT_FLAG']:
     child={'agent_id':'read','agent_type':'Explore','tool_calls':[{'tool_name':'Read','tool_input':{}}]};c=harness=='codex'
     events=[('subagent-start' if c else 'session-start','SubagentStart'),('pre-tool-use','PreToolUse'),(post,'PostToolUse' if c else 'PostToolBatch'),('subagent-stop' if c else 'stop','SubagentStop')]
     outs=[hook('read-'+sid,n,env,harness,{**child,'hook_event_name':ev}) for n,ev in events];print('READONLY',sid,[len(v) for v in outs]);hook('compact-'+sid,'session-start',env,harness,{'source':'compact'})
  for mode in ['twice','slow650','slow920','slow1600','slow2200','after','last']:relay(mode,'test-'+mode)
  if good:
   cases=[(source+'-'+mode,mode,source) for mode in ['ordinary','once','lost','after'] for source in ['startup','reload']]
   for sid,mode,source in cases:hook(sid)
   for fail in [True,False]:
    (repo/'a.test.mjs').write_text("import test from 'node:test';test('transition',()=>{"+("throw Error('BROKE');" if fail else 'return 1;')+'});\n');time.sleep(1);status('fail' if fail else 'pass');time.sleep(.7)
    for sid,mode,source in cases:
     messages=[relay(mode,sid,source),hook(sid,'post-tool-use'),hook(sid,'post-tool-use')];print('DELIVER',sid,fail,[(o.count(b'PASS -> FAIL'),o.count(b'FAIL -> PASS'),o.count(b'transition'),o.count(b'Known failures: 0')) for o in messages])
 finally:f.run(f.launch,'stop',cwd=repo,check=False)
trial(sessions);print('ERRORS',errors);sys.exit(bool(errors))

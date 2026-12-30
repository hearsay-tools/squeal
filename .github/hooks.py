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
  print('EVENT',harness,sid,name,x.returncode,ms,'output',len(x.stdout),'format',('empty' if not x.stdout else list(json.loads(x.stdout)) if x.stdout.lstrip().startswith(b'{') else 'text'),'leak',any(s in x.stdout+x.stderr for s in [b'original-fixture',b'changed-fixture']),'hash',hashlib.sha256(x.stdout).hexdigest()[:14],x.stdout.decode()[:205],x.stderr.decode()[:100]);return x.stdout
 def active(sid):
  db=repo/'.git/squeal/store.sqlite';
  with sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True) as c:return c.execute('SELECT count(*) FROM consumers WHERE session_id=?',(sid,)).fetchone()[0]
 print('START',f.run(f.launch,'start',cwd=repo).stdout[:110]);good=status('pass');real=next((h/'r/squeal').glob('*.sock')); print('SOCKET',real.name,active('x'))
 def relay(mode,sid,source="startup",harness="claude-code"):
  alt=P(tempfile.mkdtemp(dir=h,prefix='ro'));(alt/'squeal').mkdir(mode=0o700);pth=alt/'squeal'/real.name;listener=socket.socket(socket.AF_UNIX);listener.bind(str(pth));pth.chmod(0o600);listener.listen(32);tags=[];actions=[]
  def conn(client):
   try:
    with client,socket.socket(socket.AF_UNIX) as upstream:
     upstream.connect(str(real));client.sendall(pack(frame(upstream)));query=frame(client);tag=query[0];tags.append(tag)
     if mode=='slow':time.sleep(2.4);return
     if mode=='late' and tag==11:time.sleep(.65)
     if mode=='after' and tag==12 and 11 in tags and not actions:
      actions.append('drop-post');return
     if mode=='last' and tag==9 and not actions:
      actions.append('drop-completion');return
     refusal=mode in ['once','always','twice','slow650','slow920','slow1600','slow2200','end-before','end-late'] and b'["preflight"' in query and (not actions or mode=='always' or (mode=='twice' and len(actions)<2) or mode in ['slow650','slow920'])
     if refusal:
      actions.append('refuse');body=json.loads(query[1:]);body[-1]=None;query=bytes([7])+json.dumps(body,separators=(',',':'),ensure_ascii=False).encode()
     upstream.sendall(pack(query));reply=frame(upstream);r=json.loads(reply)
     if refusal and mode in ['end-before','end-late']:
      print('BEFORE END',mode,active(sid));hook(sid,'session-end',harness=harness);print('ENDED',mode,active(sid))
      if mode=='end-late':time.sleep(.6)
     if refusal and mode.startswith('slow'):time.sleep(int(mode[4:])/1000)
     if refusal:reply=json.dumps(r[:2]+[False,1],separators=(',',':')).encode()
     if mode in ['lost','ended','ended-seen','ended-late','ended-refused'] and tag==11 and not actions and r[2]:
      actions.append('opened');print('OPEN',mode,active(sid))
      if mode in ['ended','ended-seen','ended-late','ended-refused']:
       hook(sid,'session-end',harness=harness);print('ENDED',mode,active(sid))
      if mode=='ended-late':time.sleep(.75)
      elif mode=='ended-refused':reply=json.dumps(r[:2]+[False,1],separators=(',',':')).encode()
      elif mode!='ended-seen':actions.append('lost');return
     client.sendall(pack(reply))
   except (EOFError,BrokenPipeError,ConnectionResetError):pass
   except Exception:traceback.print_exc();errors.append(mode)
  def serve():
   while True:
    try:c,_=listener.accept()
    except OSError:return
    threading.Thread(target=conn,args=(c,),daemon=True).start()
  threading.Thread(target=serve,daemon=True).start();out=hook(sid,harness=harness,env={'XDG_RUNTIME_DIR':str(alt)},extra={'source':source});listener.close();print('RELAY',mode,tags[:40],actions,'opens',tags.count(11),'active',active(sid));return out
 try:
  assert good
  dead=[]
  for mode in ('ended','ended-refused','ended-late','ended-seen','end-before','end-late'):
   for source in (['startup','reload'] if mode.startswith('end-') else ['startup']):
    sid=mode+'-'+source
    if source=='reload':hook(sid)
    out=relay(mode,sid,source);dead.append(sid);print('DEAD',mode,source,active(sid),len(out),b'registered' in out)
  for harness in ['claude-code','codex']:
   for mode in ['once','lost','after','twice','slow650','slow920','slow1600','slow2200','slow','late']:
    relay(mode,harness+'-'+mode,harness=harness)
  import concurrent.futures
  sid='simultaneous'
  with concurrent.futures.ThreadPoolExecutor(2) as pool:
   start=threading.Barrier(2);outs=list(pool.map(lambda i:(start.wait(),hook(sid))[1],range(2)));print('TWO',list(map(len,outs)),active(sid))
  cases=[('live-'+mode,mode) for mode in ['ordinary','once','lost','after']]
  for s,m in cases:hook(s)
  for fail in [True,False]:
   (repo/'a.test.mjs').write_text("import test from 'node:test';test('transition',()=>{"+("throw Error('BROKE');" if fail else 'return 1;')+'});\n');time.sleep(1);status('fail' if fail else 'pass');time.sleep(.7)
   print('RECIPIENTS',[(s,active(s)) for s in dead]);
   for s,m in cases+[(sid,None)]:
    msgs=[relay(m,s,'reload') if m else b'',hook(s,'post-tool-use'),hook(s,'post-tool-use')];print('DELIVER',s,fail,[(o.count(b'PASS -> FAIL'),o.count(b'FAIL -> PASS')) for o in msgs])
 finally:f.run(f.launch,'stop',cwd=repo,check=False)
trial(sessions);print('ERRORS',errors);sys.exit(bool(errors))

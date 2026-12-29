import os,sys,pathlib,time,json,socket,struct,threading,subprocess,importlib.util
os.environ['PROBE_PART']='none'
spec=importlib.util.spec_from_file_location('probe',pathlib.Path(__file__).with_name('review-1132-r2-common.py'))
p=importlib.util.module_from_spec(spec);spec.loader.exec_module(p)

def recv(s,n):
 out=b''
 while len(out)<n:
  b=s.recv(n-len(out))
  if not b:raise EOFError()
  out+=b
 return out
def frame(s):
 h=recv(s,4);return h+recv(s,struct.unpack('>I',h)[0])

r=p.Repo();timeline=[];paused=threading.Event();resume=threading.Event();ending=threading.Event()
def mark(what,**kw):timeline.append(dict(at=round(time.monotonic()*1000),what=what,**kw))
try:
 r.gate();r.write('lib0.mjs','export const v=-1;');r.test('x0.test.mjs',0,'first',True)
 old=r.status('--wait=200','x0.test.mjs');mark('first-pending',code=old[0],revision=old[1].get('revision'))
 env=r.env.copy();env['CLAUDE_CODE_SESSION_ID']='a'
 if True:
  real=next((r.home if p.MODE=='stable' else r.home/'squeal').glob('squeal-????????????????.sock' if p.MODE=='stable' else '*.sock'))
  if p.MODE=='stable':
   actual=real.with_name(real.name+'.up');real.rename(actual);proxy=real
  else:
   actual=real;runtime=r.home/'proxy';runtime.mkdir(mode=0o700);(runtime/'squeal').mkdir(mode=0o700)
   proxy=runtime/'squeal'/real.name;env['XDG_RUNTIME_DIR']=str(runtime)
  listener=socket.socket(socket.AF_UNIX);listener.bind(str(proxy));proxy.chmod(0o600);listener.listen();listener.settimeout(.1)
  def serve(c):
   try:
    with c,socket.socket(socket.AF_UNIX) as upstream:
     upstream.connect(str(actual))
     if p.MODE=='stable':
      def line(s):
       buf=b''
       while not buf.endswith(b'\n'):buf+=recv(s,1)
       return buf
      data=line(c);upstream.sendall(data);reply=line(upstream)
      req=json.loads(data);answer=json.loads(reply)
      if req.get('type') in ['sync','sync-status'] and answer.get('revision') is not None and not paused.is_set():
       mark('sync-reply-paused',revision=answer['revision']);paused.set();resume.wait(20)
      c.sendall(reply)
     else:
      c.sendall(frame(upstream));data=frame(c)
      tag=data[4];payload=json.loads(data[5:]);params=payload[-1]
      if p.MODE!='base' and tag==15 and params[-1][0]=='page' and not paused.is_set():
       mark('page-paused',revision=params[-1][1]);paused.set();resume.wait(20)
      upstream.sendall(data);reply=frame(upstream)
      if p.MODE=='base' and tag==4 and not paused.is_set():
       mark('refresh-reply-paused');paused.set();resume.wait(20)
      c.sendall(reply)
   except Exception as e:mark('relay-error',error=str(e))
  def accept():
   while not ending.is_set():
    try:c,_=listener.accept();threading.Thread(target=serve,args=(c,),daemon=True).start()
    except socket.timeout:pass
  thread=threading.Thread(target=accept);thread.start()
 t=time.monotonic()
 child=subprocess.Popen([*p.BIN,'status','--json','--wait=15000'],env=env,cwd=r.root,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
 if not paused.wait(10):
  out,err=child.communicate(timeout=20);print(json.dumps(dict(kind='harness-error',mode=p.MODE,timeline=timeline,stdout=out,stderr=err)),flush=True);raise RuntimeError('no boundary intercepted')
 r.release();v=r.status('--wait=3000','x0.test.mjs');mark('first-failure',code=v[0],revision=v[1].get('revision'),failures=len(v[1].get('knownFailures',[])))
 r.write('lib0.mjs','export const v=77;')
 # The new body has its own gate. Resolving the first never releases it.
 r.write('x0.test.mjs',(r.root/'x0.test.mjs').read_text().replace("../release","../release-second"))
 v=r.status('--wait=150','x0.test.mjs');mark('second-pending',code=v[0],revision=v[1].get('revision'),selection=v[1].get('selection',{}).get('reason'))
 resume.set()
 out,err=child.communicate(timeout=20);v=json.loads(out)
 print(json.dumps(dict(kind='race',mode=p.MODE,code=child.returncode,ms=round(1000*(time.monotonic()-t)),wait=v.get('wait'),counts=v.get('testFileCounts'),failures=v.get('knownFailures'),timeline=timeline,stderr=err)),flush=True)
finally:
 resume.set();ending.set();(r.home/'release-second').touch()
 if 'thread' in globals():
  thread.join();listener.close()
  if p.MODE=='stable':
   proxy.unlink(missing_ok=True);actual.rename(proxy)
 r.close()

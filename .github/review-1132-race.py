import os,sys,pathlib,time,json,socket,struct,threading,subprocess,importlib.util
os.environ['PROBE_PART']='none'
spec=importlib.util.spec_from_file_location('probe',pathlib.Path(__file__).with_name('review-1132.py'))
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
 if p.MODE!='stable':
  real=next((r.home/'squeal').glob('*.sock'))
  runtime=r.home/'proxy';runtime.mkdir(mode=0o700);(runtime/'squeal').mkdir(mode=0o700)
  listener=socket.socket(socket.AF_UNIX);listener.bind(str(runtime/'squeal'/real.name));listener.listen();listener.settimeout(.1)
  env['XDG_RUNTIME_DIR']=str(runtime)
  def serve(c):
   try:
    with c,socket.socket(socket.AF_UNIX) as upstream:
     upstream.connect(str(real));c.sendall(frame(upstream));data=frame(c)
     tag=data[4];payload=json.loads(data[5:]);params=payload[-1]
     if tag==15 and params[-1][0]=='page' and not paused.is_set():
      mark('page-paused',revision=params[-1][1]);paused.set();resume.wait(10)
     upstream.sendall(data);reply=frame(upstream);c.sendall(reply)
   except Exception as e:mark('relay-error',error=str(e))
  def accept():
   while not ending.is_set():
    try:c,_=listener.accept();threading.Thread(target=serve,args=(c,),daemon=True).start()
    except socket.timeout:pass
  thread=threading.Thread(target=accept);thread.start()
 t=time.monotonic()
 child=subprocess.Popen([*p.BIN,'status','--json','--wait=5000'],env=env,cwd=r.root,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
 if p.MODE=='stable':time.sleep(.45);mark('stable-after-sync-delay')
 elif not paused.wait(6):raise RuntimeError('no phase page intercepted')
 r.release();v=r.status('--wait=3000','x0.test.mjs');mark('first-failure',code=v[0],revision=v[1].get('revision'),failures=len(v[1].get('knownFailures',[])))
 r.write('lib0.mjs','export const v=77;')
 # The new body has its own gate. Resolving the first never releases it.
 r.write('x0.test.mjs',(r.root/'x0.test.mjs').read_text().replace("../release","../release-second"))
 v=r.status('--wait=150','x0.test.mjs');mark('second-pending',code=v[0],revision=v[1].get('revision'),selection=v[1].get('selection',{}).get('reason'))
 resume.set()
 out,err=child.communicate(timeout=10);v=json.loads(out)
 print(json.dumps(dict(kind='race',mode=p.MODE,code=child.returncode,ms=round(1000*(time.monotonic()-t)),wait=v.get('wait'),counts=v.get('testFileCounts'),failures=v.get('knownFailures'),timeline=timeline,stderr=err)),flush=True)
finally:
 resume.set();ending.set();(r.home/'release-second').touch()
 if p.MODE!='stable' and 'thread' in globals():thread.join();listener.close()
 r.close()

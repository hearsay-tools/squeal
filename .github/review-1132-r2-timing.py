import os,pathlib,time,json,threading,subprocess,importlib.util
os.environ['PROBE_PART']='none'
def module(name,file):
 s=importlib.util.spec_from_file_location(name,pathlib.Path(__file__).with_name(file));m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m
p=module('common','review-1132-r2-common.py');rel=module('relay','review-1132-r2-relay.py')
def emit(v):print(json.dumps(v),flush=True)
# Ten completed edit spans in one registered turn; no relays or intermediate hooks.
r=p.Repo()
try:
 for n in range(10):
  r.hook('a');answers=[]
  for k in range(10):
   r.write('lib0.mjs',f'export const v={100*n+k+10};');r.test('x0.test.mjs',0,f'seq{n}-{k}')
   code,v,ms,e=r.status('--wait=5000','x0.test.mjs');answers.append(dict(code=code,ms=ms,revision=v.get('revision'),selection=v.get('selection'),stderr=e))
   if code!=0:raise RuntimeError('sequential edit did not settle: '+json.dumps(answers[-1]))
  code,v,ms,e=r.status('--wait=15000',session='a')
  emit(dict(kind='ten-completed',mode=p.MODE,n=n,answers=answers,code=code,ms=ms,wait=v.get('wait'),counts=v.get('testFileCounts'),stderr=e))
finally:r.close()
# Causal timing control: same gate as the random relay, deliberately held 7 s.
r=p.Repo();relay=None
try:
 r.gate();r.write('lib0.mjs','export const v=-1;');r.test('x0.test.mjs',0,'timing',True);r.status('--wait=150','x0.test.mjs')
 relay=rel.Relay(r,p.MODE);t=time.monotonic();events=[]
 original=relay.pause
 def timed(kind):
  if not relay.paused.is_set():events.append(dict(at=round(1000*(time.monotonic()-t)),what='pause',detail=kind))
  original(kind)
  events.append(dict(at=round(1000*(time.monotonic()-t)),what='pause-return',detail=kind))
 relay.pause=timed
 env=relay.env.copy();env['CLAUDE_CODE_SESSION_ID']='a'
 child=subprocess.Popen([*p.BIN,'status','--json','--wait=15000'],env=env,cwd=r.root,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
 if not relay.paused.wait(10):raise RuntimeError('relay did not intercept')
 r.release();code,v,ms,e=r.status('--wait=3000','x0.test.mjs');events.append(dict(at=round(1000*(time.monotonic()-t)),what='named-settled',code=code))
 if code!=1:raise RuntimeError('failure not observed')
 r.write('lib0.mjs','export const v=77;');r.test('x0.test.mjs',0,'second',True);r.status('--wait=100','x0.test.mjs')
 # Gate remains held after the first client pass's five-second budget.
 def release_at_seven():
  time.sleep(max(0,7-(time.monotonic()-t)));events.append(dict(at=round(1000*(time.monotonic()-t)),what='release-relay'));relay.resume.set()
 thread=threading.Thread(target=release_at_seven);thread.start()
 out,err=child.communicate(timeout=20);events.append(dict(at=round(1000*(time.monotonic()-t)),what='client-exit'));thread.join()
 emit(dict(kind='held-seven',mode=p.MODE,code=child.returncode,wait=json.loads(out).get('wait'),stderr=err,timeline=events,relay=relay.timeline))
finally:
 if relay:relay.close()
 r.close()

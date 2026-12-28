"""Independent second-round probes. GitHub only; no real store, HOME or SSH."""
import concurrent.futures, importlib.util, json, os, pathlib, signal, socket, struct, subprocess, sys, time, traceback
assert os.environ.get('GITHUB_ACTIONS') == 'true'
spec=importlib.util.spec_from_file_location('probe',pathlib.Path(__file__).with_name('review-1097-cases.py'))
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p)
MODE=sys.argv[1]

def frame_read(s):
 def read(n):
  b=b''
  while len(b)<n:
   part=s.recv(n-len(b))
   if not part: raise EOFError('fixture daemon hung up')
   b+=part
  return b
 return json.loads(read(struct.unpack('>I',read(4))[0]))

def raw(f,tag,params=None):
 path=next((f.home/'squeal').glob('squeal-*.sock'))
 with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as s:
  s.settimeout(4); s.connect(str(path)); hello=frame_read(s)
  body=[1,hello[1],hello[2],hello[3],int(time.time()*1000)+3500,params]
  data=bytes([tag])+json.dumps(body,separators=(',',':'),ensure_ascii=False).encode()
  s.sendall(struct.pack('>I',len(data))+data)
  reply=frame_read(s)
  assert reply[0]==1 and reply[1]==hello[3], 'fixture owner changed'
  if not reply[2]: raise RuntimeError(('fixture refusal',tag,reply[3]))
  return reply[3]

def registered(f):
 roots=raw(f,7)['roots']
 return next(r['registration'] for r in roots if r.get('registration'))

def announce(f):
 reg=registered(f)
 raw(f,15,[str(f.root),reg,['wake',False]])
 return {'announced':True}

def control_view(f):
 return raw(f,3,[str(f.root),registered(f)])

def wire_methods(f):
 ids={}; out=[]
 file=f.home/'wire-in.jsonl'
 if file.exists():
  for line in file.read_text().splitlines():
   row=json.loads(line); value=row['value']
   try:
    msg=json.loads(value.split(' ',1)[1] if value.startswith('\x01squeal-runner-host ') else value)
   except Exception: continue
   if 'm' in msg: ids[msg.get('id')]=msg['m']; out.append((row['at'],msg['m']))
 return out

def warm(f):
 f.open(); r=f.call('run','--all','--wait','20000'); assert r['exit']==0,r
 f.call('stop',timeout=20); (f.home/'go').unlink(); f.call('start',timeout=20)
 return f.count(),f.executions()

def race(build,initial_force,live_force,order,round_no,quiet=1):
 f=p.Fixture(build,f'R2-race-{initial_force}-{live_force}-{order}-{round_no}')
 result={'case':'R2-race','build':build,'round':round_no,'keptForce':initial_force,'liveForce':live_force,'order':order}
 try:
  before=(0,0)
  if initial_force: before=warm(f)
  args=['run','--all']+(['--force'] if live_force else [])+['--wait','20000']
  if order=='live-first':
   live=f.spawn(*args)
   assert p.wait_for(lambda:(f.home/'ssh-entered').exists(),5)
   time.sleep(.2)
   left=p.retained(f,initial_force)
  else:
   left=p.retained(f,initial_force)
   live=f.spawn(*args); time.sleep(.2)
  opened=time.monotonic(); f.open(); answer=f.finish(live,25)
  current_ms,snap=f.wait_current(20)
  time.sleep(quiet)
  result.update({'left':left,'live':answer,'runs':f.count(),'executions':f.executions(),
                 'newRuns':f.count()-before[0],'newExecutions':f.executions()-before[1],
                 'poolCalls':f.wakes(),'allCurrentMs':current_ms,'after':snap,'sinceOpenMs':round((time.monotonic()-opened)*1000),
                 'pass':answer['exit']==0 and f.count()-before[0]==1 and f.executions()-before[1]==1})
 except Exception as e: result.update({'unfinished':True,'error':repr(e),'trace':traceback.format_exc()})
 finally: f.close()
 p.emit(result); return result

def announcement(build,name,round_no=1):
 f=p.Fixture(build,f'R2-ann-{name}-{round_no}')
 result={'case':'R2-announcement','build':build,'name':name,'round':round_no}
 children=[]
 try:
  force=name in ('timeout-again','one-dies-one-timeout')
  before=warm(f) if force else (0,0)
  left=p.retained(f,force)
  details=[]
  if name in ('dies','suspended','one-dies-one-timeout'):
   client=f.spawn('run','--all','--wait','30000'); children.append(client); time.sleep(.3)
   if name=='suspended': os.kill(client.pid,signal.SIGSTOP)
   else: client.kill(); details.append(f.finish(client))
   if name=='one-dies-one-timeout': details.append(p.retained(f,False))
  elif name=='timeout-again': details.append(p.retained(f,False))
  elif name=='two-live':
   for _ in range(2): children.append(f.spawn('run','--all','--force','--wait','30000'))
   time.sleep(.4)
  else:
   details.append(announce(f))
   if name=='two-announce': details.append(announce(f))
  opened=time.monotonic(); f.open()
  if name=='daemon-stop':
   # Stop is a cancellation, so it must not replay retained work on restart.
   details.append(f.call('stop',timeout=20)); details.append(f.call('start',timeout=20)); time.sleep(2)
   snap=f.snapshot(); listed_at=None; dispatch_delay=None; current_ms=None
  else:
   # An actual owner read tells when it is ready, without requesting validation.
   ready_observation=None
   by=time.monotonic()+8
   while time.monotonic()<by:
    view=control_view(f)
    observation=view.get('observation',{})
    if observation.get('ready'):
     ready_observation=view; break
    time.sleep(.04)
   listed_at=time.monotonic()
   if name=='expiry-refresh':
    time.sleep(8)
    details.append({'refresh':raw(f,4,[str(f.root),registered(f),True])})
   current_ms,snap=f.wait_current(22)
   run_times=[at for at,m in wire_methods(f) if m=='run']
   # Current runs are known from the wire request, before test launch/completion.
   ready_wall=time.time()-(time.monotonic()-listed_at)
   dispatch_delay=round((run_times[-1]-ready_wall)*1000) if run_times else None
   result['readyObserved']=ready_observation is not None
   result['ownerObservationKeys']=sorted((ready_observation or {}).keys())
   if name=='suspended':
    os.kill(children[0].pid,signal.SIGCONT); details.append(f.finish(children[0],8))
   if name=='two-live':
    for child in children: details.append(f.finish(child,8))
   time.sleep(1)
  new_runs=f.count()-before[0]; new_exec=f.executions()-before[1]
  expected=0 if name=='daemon-stop' else 1
  okay=new_runs==expected and new_exec==expected
  if name in ('dies','suspended','never-asks','two-announce','expiry-refresh'):
   okay=okay and dispatch_delay is not None and dispatch_delay<=15500
  result.update({'left':left,'details':details,'runs':f.count(),'executions':f.executions(),'newRuns':new_runs,'newExecutions':new_exec,
                 'poolCalls':f.wakes(),'dispatchAfterReadyMs':dispatch_delay,'allCurrentMs':current_ms,'after':snap,
                 'sinceOpenMs':round((time.monotonic()-opened)*1000),'pass':okay})
 except Exception as e: result.update({'unfinished':True,'error':repr(e),'trace':traceback.format_exc()})
 finally:
  for child in children:
   if child.poll() is None:
    try: os.kill(child.pid,signal.SIGCONT)
    except ProcessLookupError: pass
    child.kill(); f.finish(child,5)
  f.close()
 p.emit(result); return result

def listing_long(build,round_no):
 f=p.Fixture(build,f'R2-listing240-{round_no}', 'wait','during-listing')
 result={'case':'R2-listing240','build':build,'round':round_no,'observationSeconds':240}
 try:
  f.open(); client=f.call('run','--all','--wait','20000')
  hit=(f.home/'hit-during-listing').exists()
  (f.home/'refuse').unlink(missing_ok=True)
  current,snap=f.wait_current(240)
  result.update({'client':client,'lossHit':hit,'runs':f.count(),'executions':f.executions(),'poolCalls':f.wakes(),'allCurrentMs':current,'after':snap,'unfinished':not hit})
 except Exception as e: result.update({'unfinished':True,'error':repr(e)})
 finally: f.close()
 p.emit(result);return result

if MODE=='smoke':
 p.smoke()
elif MODE=='race':
 initial,live,order=sys.argv[3:6]
 with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
  rows=list(pool.map(lambda n:{b:race(b,initial=='force',live=='force',order,n) for b in ('r2-base','r2-head')},range(1,11)))
 p.emit({'case':'R2-race-summary','rounds':len(rows),'headPassed':sum(bool(r['r2-head'].get('pass')) for r in rows),'unfinished':sum(any(v.get('unfinished') for v in r.values()) for r in rows)})
 if not all(r['r2-head'].get('pass') for r in rows):sys.exit(1)
elif MODE=='announce':
 row=announcement('r2-head',sys.argv[3])
 if not row.get('pass'):sys.exit(1)
elif MODE=='A':
 # The shared A helper labels the new pinned base/head through local artifact aliases.
 row=p.a_round(sys.argv[3],sys.argv[4],1)
 if any(v.get('unfinished') for v in row['values'].values()):sys.exit(1)
elif MODE=='listing240':
 with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
  rows=list(pool.map(lambda n:listing_long(sys.argv[3],n),range(1,4)))
 if any(r.get('unfinished') for r in rows):sys.exit(1)
elif MODE=='mutation':
 mutant,test=sys.argv[3:5]
 if test=='announcement-prevents-duplicate':
  run=lambda b:race(b,False,True,'kept-first',1)
 elif test in ('admission-settles-kept','kept-force-is-preserved'):
  run=lambda b:race(b,True,False,'kept-first',1)
 else:
  assert test=='announcement-expires-in-15s';run=lambda b:announcement(b,'never-asks')
 control=run('r2-head'); changed=run(mutant)
 p.emit({'case':'R2-mutation','name':test,'controlPasses':control.get('pass'), 'mutantRed':not changed.get('pass'), 'unfinished':bool(control.get('unfinished') or changed.get('unfinished'))})
 if not control.get('pass') or changed.get('pass') or changed.get('unfinished'):sys.exit(1)

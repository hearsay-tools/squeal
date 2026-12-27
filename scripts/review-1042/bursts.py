"""Equal base/head series; no status/run/hook request until SQL sees new current state."""
import json,os,pathlib,sqlite3,statistics,subprocess,threading,time,traceback
from common import World,emit,OUT

def db_read(w):
 with sqlite3.connect('file:'+str(w.dbPath)+'?mode=ro',uri=True,timeout=2) as db:
  return db.execute("SELECT c.full_name,s.outcome,s.validity,k.key,s.pending_phase FROM known_states s JOIN checks c ON c.id=s.check_id JOIN test_file_keys k ON k.worktree_id=s.worktree_id AND k.project=c.project AND k.path=c.test_path WHERE c.kind='test' ORDER BY c.full_name").fetchall()

def wait_state(w,want,oldkey,by):
 last=[]
 while time.monotonic()<by:
  if w.process.poll() is not None:raise AssertionError(('DAEMON_EXIT',w.process.returncode))
  last=db_read(w)
  active=[r for r in last if r[0]=='ROOT_0_active']
  if len(active)==1 and active[0][1:3]==(want,'current') and active[0][3] and active[0][3]!=oldkey and active[0][4] is None:return last
  time.sleep(.025)
 raise AssertionError(('NO_NEW_CURRENT_STATE',want,last))

def pulse(w,count,trial,phase,part,mode):
 root=w.roots[0];folder=root/('node_modules/flood' if mode=='install' else ('bulk' if part==1 else 'bulk-second'));folder.mkdir(exist_ok=True,parents=True)
 started=time.monotonic();change=None;ops=0
 for n in range(count):
  f=folder/f'f{n:05d}.txt'
  if mode=='recreate' and f.exists():f.unlink();ops+=1
  f.write_text(f'{trial}-{phase}-{part}-{n}\n');ops+=1
  if n==count//2:
   value=f'bad-{trial}-{part}' if phase=='break' else 'good'
   (root/'dep0.mjs').write_text(f"export default {json.dumps(value)}; // {trial}-{phase}-{part}\n");change=time.monotonic()
 return dict(part=part,mode=mode,files=count,noise_operations=ops,started=started,tested_change=change,ended=time.monotonic())

def phase(w,leg,trial,kind):
 mode=['write','install','recreate'][trial%3];double=trial>=30
 # Recreate counts include deletion and recreation, each within 3k..20k operations.
 count=[3000,6000,10000,16000,20000][trial%5]
 if mode=='recreate':count=max(1500,count//2)
 old=db_read(w);oldkey=next(r[3] for r in old if r[0]=='ROOT_0_active')
 began=time.monotonic();pulses=[];errors=[]
 def second():
  time.sleep(.1)
  try:pulses.append(pulse(w,count,trial,kind,2,mode))
  except BaseException as e:errors.append(repr(e))
 thread=threading.Thread(target=second) if double else None
 if thread:thread.start()
 pulses.append(pulse(w,count,trial,kind,1,mode))
 if thread:thread.join()
 assert not errors,errors
 emit('burst-written',leg=leg,trial=trial,phase=kind,double=double,pulses=pulses)
 time.sleep(.3) # same physical quiet boundary for both versions
 want='fail' if kind=='break' else 'pass'
 rows=wait_state(w,want,oldkey,time.monotonic()+35);ready=time.monotonic();emit('burst-current',leg=leg,trial=trial,phase=kind,at=ready,state=rows)
 plain=w.plain(w.roots[0]);assert plain['ROOT_0_active']==want,('PLAIN_MISMATCH',plain,rows)
 expected='PASS -> FAIL' if kind=='break' else 'FAIL -> PASS'
 hooks=[];by=time.monotonic()+10
 while time.monotonic()<by:
  h=w.hook(w.roots[0],marked=len(hooks)==0);hooks.append(h)
  assert h['code']==0,('HOOK_FAILED',h)
  if expected in h['text']:
   assert h['text'].count(expected)==1 and 'ROOT_0_active' in h['text'],('BAD_DELIVERY',h)
   break
  assert not any(s in h['text'] for s in ('PASS -> FAIL','FAIL -> PASS')),('WRONG_TRANSITION',h)
  time.sleep(.05)
 else:raise AssertionError(('NEWS_MISSING',expected,hooks))
 told=time.monotonic();quiet=w.hook(w.roots[0],marked=False);assert not any(s in quiet['text'] for s in ('PASS -> FAIL','FAIL -> PASS')),('DUPLICATE',quiet)
 status=w.call(w.roots[0],['status','active.test.mjs','quiet.test.mjs','--json']);state=json.loads(status.stdout);assert state['selection']['result']==want,('QUIET_STATUS',state)
 source_at=max(p['tested_change'] for p in pulses)
 return dict(kind='burst-phase',leg=leg,trial=trial,phase=kind,double=double,pulses=sorted(pulses,key=lambda p:p['part']),state=rows,plain=plain,hook_attempts=len(hooks),ready_ms=(ready-source_at)*1000,told_ms=(told-source_at)*1000,whole_ms=(told-began)*1000)

allrows=[];bad=[]
for leg in ('base',):
 w=World(leg,'node',1,'bursts-'+leg)
 try:
  for trial in range(40):
   for kind in ('break','fix'):
    try:row=phase(w,leg,trial,kind)
    except BaseException as error:
     row=dict(kind='burst-phase',leg=leg,trial=trial,phase=kind,status='failed',error=repr(error),trace=traceback.format_exc());bad.append(row)
     # A failed observation stays failed. Recovery is for equal subsequent counts.
     try:
      w.restart()
      while True:
       h=w.hook(w.roots[0],marked=False)
       if not any(t in h['text'] for t in ('PASS -> FAIL','FAIL -> PASS')):break
     except BaseException as recovery:row['recovery_error']=repr(recovery)
    allrows.append(row);emit('burst-result',**{k:v for k,v in row.items() if k!='kind'})
 finally:
  import shutil
  logs=w.roots[0]/'.git/squeal/logs'
  if logs.exists():shutil.copytree(logs,w.out/'hook-traces',dirs_exist_ok=True)
  w.close()
summary={leg:dict(phases=sum(r['leg']==leg for r in allrows),failures=sum(r['leg']==leg for r in bad)) for leg in ('base','head')}
(OUT/'burst-summary.json').write_text(json.dumps(dict(summary=summary,rows=allrows),indent=2));emit('burst-summary',**summary)
raise SystemExit(bool(bad))

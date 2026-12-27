"""Classify original burst delivery probe on Linux, stable Mac, and single edits."""
import json,os,pathlib,sqlite3,subprocess,time
from common import World,emit,OUT

def states(w):
 with sqlite3.connect('file:'+str(w.dbPath)+'?mode=ro',uri=True) as db:
  return db.execute("SELECT c.full_name,s.outcome,s.validity,k.key,s.pending_phase FROM known_states s JOIN checks c ON c.id=s.check_id JOIN test_file_keys k ON k.worktree_id=s.worktree_id AND k.project=c.project AND k.path=c.test_path WHERE c.kind='test' ORDER BY c.full_name").fetchall()
def hook(w,event='post-tool-batch',marked=None):
 payload={'cwd':str(w.roots[0]),'session_id':w.sessions[str(w.roots[0])],'hook_event_name':{'post-tool-batch':'PostToolBatch','session-start':'SessionStart','stop':'Stop'}[event],'source':'startup'}
 if marked is not None:payload['tool_calls']=[{'tool_name':'Write' if marked else 'Read','tool_input':{'file_path':str(w.roots[0]/'dep0.mjs')}}]
 command=([w.node,str(pathlib.Path(__file__).resolve().parents[2]/'stable/plugins/claude-code/dist'/(event+'.mjs'))] if w.leg=='stable' else [str(w.cli),'hook','claude-code',event])
 began=time.monotonic();p=subprocess.run(command,cwd=w.roots[0],env=w.env,input=json.dumps(payload),text=True,capture_output=True,timeout=12)
 text=p.stdout
 try:
  v=json.loads(text);text=v.get('hookSpecificOutput',{}).get('additionalContext',v.get('systemMessage',text))
 except ValueError:pass
 row=dict(code=p.returncode,text=text,stderr=p.stderr,ms=(time.monotonic()-began)*1000,payload=payload);emit('diag-hook',leg=w.leg,label=w.label,**row);return row

def scenario(leg,burst,marked):
 label='diag-'+('burst' if burst else 'single')+('-marked' if marked else '-original')
 w=World(leg,'node',1,label);w.env['SQUEAL_HOOK_DEBUG']='1'
 try:
  for phase,want,value in [('break','fail','bad'),('fix','pass','good')]:
   old=next(x[3] for x in states(w) if x[0]=='ROOT_0_active');folder=w.roots[0]/'bulk';folder.mkdir(exist_ok=True)
   start=time.monotonic()
   for n in range(3000 if burst else 1):
    if burst:(folder/f'f{n:05d}.txt').write_text(phase+str(n))
    if n==(1500 if burst else 0):(w.roots[0]/'dep0.mjs').write_text(f'export default {json.dumps(value)}; // {phase}\n');changed=time.monotonic()
   time.sleep(.3);by=time.monotonic()+35
   while time.monotonic()<by:
    rows=states(w);a=next(x for x in rows if x[0]=='ROOT_0_active')
    if a[1:3]==(want,'current') and a[3]!=old and a[4] is None:break
    time.sleep(.025)
   else:raise AssertionError(('NO_CURRENT',rows))
   ready=time.monotonic();plain=w.plain(w.roots[0]);assert plain['ROOT_0_active']==want
   expected='PASS -> FAIL' if phase=='break' else 'FAIL -> PASS';by=time.monotonic()+10;first=True;found=None
   while time.monotonic()<by:
    h=hook(w,marked=(first if marked else None));first=False
    if expected in h['text']:found='original-window';break
    time.sleep(.05)
   if found is None:
    # The original window stays failed. This rescue diagnoses payload behavior.
    by=time.monotonic()+10
    while time.monotonic()<by:
     h=hook(w,marked=False)
     if expected in h['text']:found='read-payload-rescue';break
     time.sleep(.05)
   if found is None:
    h=hook(w,'stop')
    if expected in h['text']:found='stop-rescue'
   emit('diag-result',leg=leg,label=label,phase=phase,burst=burst,marked=marked,ready_ms=(ready-changed)*1000,delivery=found,told_ms=(time.monotonic()-changed)*1000,plain=plain,states=states(w))
   # Preserve all possible session/receipt slots and witnesses for diagnosis.
   with sqlite3.connect('file:'+str(w.dbPath)+'?mode=ro',uri=True) as db:
    data=db.execute('SELECT key,value FROM meta ORDER BY key').fetchall()
   (w.out/(phase+'-meta.json')).write_text(json.dumps(data,indent=2))
 finally:w.close()

cases=[('base',True,False),('head',True,False)] if os.environ['RUNNER_OS']=='Linux' else [('base',False,False),('head',False,False),('base',True,False),('head',True,False),('stable',True,False),('base',True,True),('head',True,True)]
errors=[]
for leg,burst,marked in cases:
 try:scenario(leg,burst,marked)
 except BaseException as e:errors.append(dict(leg=leg,burst=burst,marked=marked,error=repr(e)));emit('diag-error',**errors[-1])
(OUT/'diag-summary.json').write_text(json.dumps(dict(cases=cases,errors=errors),indent=2))
raise SystemExit(bool(errors))

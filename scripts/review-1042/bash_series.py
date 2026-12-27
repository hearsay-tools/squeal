"""Real Claude tool packets; retain every hook and every timed case, including silence."""
import json,os,pathlib,shutil,sqlite3,subprocess,time,traceback
from common import World,emit,OUT

os.environ['SQUEAL_HOOK_DEBUG']='1'
version=os.environ['REVIEW_VERSION']

def states(w):
 with sqlite3.connect('file:'+str(w.dbPath)+'?mode=ro',uri=True) as db:
  return db.execute("SELECT c.full_name,s.outcome,s.validity,k.key,s.pending_phase FROM known_states s JOIN checks c ON c.id=s.check_id JOIN test_file_keys k ON k.worktree_id=s.worktree_id AND k.project=c.project AND k.path=c.test_path WHERE c.kind='test' ORDER BY c.full_name").fetchall()

def packet(w,tool,phase,start,event='post-tool-batch'):
 root=w.roots[0];payload=dict(cwd=str(root),session_id=w.sessions[str(root)],hook_event_name='Stop' if event=='stop' else 'PostToolBatch')
 if event!='stop':
  tool_input=({'file_path':str(root/'dep0.mjs'),'content':(root/'dep0.mjs').read_text()} if tool=='Write' else {'command':'true'} if tool=='Bash' else {'path':str(root/'dep0.mjs')})
  payload['tool_calls']=[dict(tool_name=tool,tool_input=tool_input,tool_use_id='toolu_review_'+str(w.serial),tool_output='ok',tool_output_error=False)]
 began=time.monotonic();p=subprocess.run([str(w.cli),'hook','claude-code',event],cwd=root,env=w.env,input=json.dumps(payload),text=True,capture_output=True,timeout=12);text=p.stdout
 try:
  obj=json.loads(text);text=obj.get('hookSpecificOutput',{}).get('additionalContext',obj.get('systemMessage',obj.get('reason',text)))
 except ValueError:pass
 row=dict(version=version,label=w.label,phase=phase,event=event,tool=tool,code=p.returncode,text=text,stderr=p.stderr,hook_ms=(time.monotonic()-began)*1000,at_ms=(time.monotonic()-start)*1000,payload=payload)
 emit('series-hook',**row);return row

if os.environ.get('REVIEW_FUNCTIONS_ONLY')!='1':
 results=[];errors=[]
 for burst in (False,True):
  for tool in ('Bash','mcp__review__inspect'):
   for interval in (.5,1,3,10):
    label=f'{version}-'+('burst' if burst else 'single')+f'-{tool}-{interval}'
    w=None
    try:
     w=World('base','node',1,label)
     for phase,want,value in [('break','fail','bad'),('fix','pass','good')]:
      old=next(r[3] for r in states(w) if r[0]=='ROOT_0_active');root=w.roots[0];folder=root/'bulk';folder.mkdir(exist_ok=True)
      start=time.monotonic()
      for n in range(3000 if burst else 1):
       if burst:(folder/f'f{n:05d}.txt').write_text(phase+str(n))
       if n==(1500 if burst else 0):(root/'dep0.mjs').write_text(f'export default {json.dumps(value)}; // {label}-{phase}\n');changed=time.monotonic()
      hooks=[packet(w,'Write',phase,changed)]
      by=time.monotonic()+35
      while time.monotonic()<by:
       current=states(w);active=next(r for r in current if r[0]=='ROOT_0_active')
       if active[1:3]==(want,'current') and active[3]!=old and active[4] is None:break
       if w.process.poll() is not None:raise AssertionError(('DAEMON_EXIT',w.process.returncode))
       time.sleep(.025)
      else:raise AssertionError(('NO_CURRENT',current))
      ready=time.monotonic();plain=w.plain(root);assert plain['ROOT_0_active']==want,plain
      # Four actual tool boundaries at this cadence. The first hook follows the
      # confirmed result; all later packets remain the same real tool type.
      for n in range(4):
       time.sleep(interval)
       if tool=='Bash':subprocess.run(['/bin/sh','-c','true'],cwd=root,env=w.env,check=True)
       hooks.append(packet(w,tool,phase,changed))
      stop=packet(w,None,phase,changed,'stop')
      transition='PASS -> FAIL' if phase=='break' else 'FAIL -> PASS'
      first=next((h for h in hooks if transition in h['text']),None)
      summary=dict(version=version,burst=burst,tool=tool,interval=interval,phase=phase,ready_ms=(ready-changed)*1000,delivery_event=first['tool'] if first else 'Stop' if transition in stop['text'] else None,told_ms=first['at_ms'] if first else stop['at_ms'] if transition in stop['text'] else None,silent_tool_hooks=sum(not h['text'] for h in hooks[1:]),tool_hooks=len(hooks)-1,write_text=hooks[0]['text'],stop_text=stop['text'],stop_code=stop['code'],states=current,plain=plain)
      results.append(summary);emit('series-result',**summary)
      (OUT/'series-results.json').write_text(json.dumps(results,indent=2))
    except BaseException as e:
     err=dict(version=version,label=label,error=repr(e),trace=traceback.format_exc());errors.append(err);emit('series-error',**err)
    finally:
     if w:
      for logs in (w.roots[0]/'.git/squeal/logs',):
       if logs.exists():shutil.copytree(logs,w.out/'hook-traces',dirs_exist_ok=True)
      w.close()
 (OUT/'series-summary.json').write_text(json.dumps(dict(version=version,sha=os.environ['REVIEW_SHA'],planned_phases=32,completed_phases=len(results),errors=errors),indent=2))
 raise SystemExit(bool(errors) or len(results)!=32)

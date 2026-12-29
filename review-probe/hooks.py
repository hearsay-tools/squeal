import json
import os
from pathlib import Path
import signal
import subprocess as sp
import time
import probe

SOURCE=Path('source').resolve()
events=[('claude-code','session-start','SessionStart'),('claude-code','post-tool-use','PostToolUse'),
        ('codex','session-start','SessionStart'),('codex','post-tool-use','PostToolUse'),
        ('antigravity','session-start','SessionStart'),('antigravity','pre-invocation','PreInvocation')]
if os.environ.get('REVIEW_ONLY_CODEX')=='1':events=[row for row in events if row[0]=='codex']
for harness,event,event_name in events:
    for state in ['marked','unmarked','sibling_mark','just_started','marked_sibling_alive']:
        r=probe.Repo()
        try:
            setup=[]
            if state in ['marked','marked_sibling_alive']:setup.append(r.cmd(['stop','--until-start']))
            if state in ['sibling_mark','marked_sibling_alive']:
                b=r.sibling();setup.append(r.cmd(['stop','--until-start'] if state=='sibling_mark' else ['start'],b))
            if state=='just_started':setup.append(r.cmd(['start']))
            r.env['CLAUDE_PROJECT_DIR']=str(r.root)
            r.env['SQUEAL_HOOK_DEBUG']='1'
            if harness=='antigravity':
                payload={'hookEventName':event_name,'conversationId':'review-a','cwd':str(r.root),
                         'workspacePaths':[str(r.root)],'invocationNum':0,'fullyIdle':True}
            else:
                payload={'session_id':'review-a','cwd':str(r.root),'hook_event_name':event_name,
                         'source':'startup','tool_name':'Read','tool_input':{'file_path':'x.test.mjs'}}
            if probe.VERSION=='stable':
                plugin={'claude-code':probe.ART,'codex':SOURCE/'plugins/codex-runtime','antigravity':SOURCE/'plugins/antigravity'}[harness]
                command=[probe.CLI[0],str(plugin/'dist'/((event if event!='post-tool-use' or harness!='claude-code' else 'post-tool-batch')+'.mjs'))]
            else:command=probe.CLI+['hook',harness,event]
            p=sp.Popen(command,cwd=r.root,env=r.env,stdin=sp.PIPE,stdout=sp.PIPE,stderr=sp.PIPE,text=True,start_new_session=True)
            try:out,err=p.communicate(json.dumps(payload),timeout=7)
            except sp.TimeoutExpired:p.kill();out,err=p.communicate();err+=' [PROBE HOOK LIMIT]'
            time.sleep(.5)
            probe.emit(kind='valid_hook',harness=harness,event=event,state=state,payload=payload,
                       command=command,setup=setup,code=p.returncode,text=out+err,counts=r.counts(),status=r.cmd(['status','--json']))
        except Exception as e:probe.emit(kind='valid_hook_error',harness=harness,event=event,state=state,error=repr(e))
        finally:r.close()

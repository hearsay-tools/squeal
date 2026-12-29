import json
import os
from pathlib import Path
import signal
import subprocess as sp
import sys
import time
import probe

def wait(path,seconds=12):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        if path.exists():return True
        time.sleep(.02)
    return False

def stop_before_registration():
    r=probe.Repo();p=None
    try:
        marker=r.tmp/'register-marker'
        r.env.update(LD_PRELOAD=str(Path('interpose.so').resolve()),REVIEW_REGISTER='1',REVIEW_MARKER=str(marker))
        p=r.spawn(['run','e2e','x.test.mjs','--wait','12000'])
        r.env.pop('LD_PRELOAD');r.env.pop('REVIEW_REGISTER');r.env.pop('REVIEW_MARKER')
        paused=wait(marker,5)
        stop=r.cmd(['stop','--until-start'])
        if p.poll() is None:p.send_signal(signal.SIGCONT)
        try:out,err=p.communicate(timeout=14)
        except sp.TimeoutExpired:p.kill();out,err=p.communicate()
        time.sleep(2)
        probe.emit(kind='stop_registration_seam',paused=paused,stop=stop,code=p.returncode,text=out+err,
                   counts=r.counts(),status=r.cmd(['status','--json']))
    finally:
        if p and p.poll() is None:p.kill();p.wait()
        r.close()

def claim_then_die():
    r=probe.Repo(gated=True);p=None
    try:
        start=r.cmd(['start']);listed=r.wait_listed()
        marker=r.tmp/'claim-marker'
        r.env.update(LD_PRELOAD=str(Path('interpose.so').resolve()),REVIEW_RECV='"claimed":true',REVIEW_MARKER=str(marker))
        p=r.spawn(['run','e2e','x.test.mjs','--wait','15000'])
        r.env.pop('LD_PRELOAD');r.env.pop('REVIEW_RECV');r.env.pop('REVIEW_MARKER')
        time.sleep(.5)
        if probe.VERSION=='stable':
            # Stable has already returned a request id while the listing is held.
            p.kill();out,err=p.communicate();r.gate();paused=False
        else:
            r.gate();paused=wait(marker,8)
            if p.poll() is None:p.kill()
            out,err=p.communicate()
        time.sleep(6)
        probe.emit(kind='claim_death_seam',start=start,listed=listed,paused=paused,
                   matched=marker.read_text(errors='replace') if marker.exists() else None,
                   code=p.returncode,text=out+err,counts=r.counts(),status=r.cmd(['status','--json']))
    finally:
        if p and p.poll() is None:p.kill();p.wait()
        r.close()

def warmup_and_mark_controls():
    for action in ['warmup','start','plain_stop','clear_start','crash','concurrent_run']:
        r=probe.Repo()
        try:
            setup=[r.cmd(['start']),r.cmd(['status','--wait','900'])]
            if action=='plain_stop':setup.append(r.cmd(['stop']))
            elif action=='crash':
                # The PID in machine-readable status identifies only this fixture's daemon.
                snapshot=r.cmd(['status','--json']);setup.append(snapshot)
                value=json.loads(snapshot['text'])
                pid=value.get('daemon',{}).get('pid')
                if isinstance(pid,int):os.kill(pid,signal.SIGKILL);time.sleep(.4)
            else:setup.append(r.cmd(['stop','--until-start']))
            if action=='clear_start':setup.append(r.cmd(['start']))
            if action in ['warmup','start']:result=r.cmd([action],timeout=25)
            elif action=='concurrent_run':
                children=[r.spawn(['run','e2e','--wait','1200']),r.spawn(['run','--all','--wait','1200'])]
                rows=[]
                for p in children:
                    out,err=p.communicate(timeout=5);rows.append({'code':p.returncode,'text':out+err})
                result={'concurrent':rows}
            else:result=r.cmd(['run','e2e','--wait','1200'])
            probe.emit(kind='supplemental_control',action=action,setup=setup,result=result,
                       counts=r.counts(),status=r.cmd(['status','--json']))
        except Exception as e:probe.emit(kind='supplemental_error',action=action,error=repr(e))
        finally:r.close()

warmup_and_mark_controls()
stop_before_registration()
claim_then_die()

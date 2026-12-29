import concurrent.futures as cf
import fcntl
import json
import os
from pathlib import Path
import pty
import random
import signal
import subprocess as sp
import sys
import termios
import time
import probe

def terminal(r,root,args,trace):
    master,slave=pty.openpty()
    def own_terminal():
        os.setsid();fcntl.ioctl(0,termios.TIOCSCTTY,0)
    env=dict(r.env,LD_PRELOAD=str(Path('interpose.so').resolve()),REVIEW_CAPTURE=str(trace))
    p=sp.Popen(probe.CLI+args,cwd=root,env=env,stdin=slave,stdout=sp.PIPE,stderr=sp.PIPE,text=True,preexec_fn=own_terminal)
    os.close(slave)
    return p,master

def series(i):
    rng=random.Random(7411400+i);r=probe.Repo(gated=True);started=[];clients=[];t0=None
    try:
        targets=[r.root]
        if i%2:targets.append(r.sibling())
        # A naturally completing cold listing, never released by the signal.
        for root in targets:
            p=root/'vitest.config.mjs'
            p.write_text("import fs from 'node:fs';import path from 'node:path';\n"
                "const gate=path.resolve('..','gate-'+path.basename(process.cwd()));fs.writeFileSync(gate+'.listed','');\n"
                "await new Promise(r=>setTimeout(r,1200));fs.writeFileSync(gate,'');\n"
                "export default {test:{include:['*.test.mjs'],maxWorkers:1}};")
        t0=time.monotonic()
        for root in targets:
            # Registration compares the full environment. Capture both callers identically.
            r.env.update(LD_PRELOAD=str(Path('interpose.so').resolve()),REVIEW_CAPTURE=str(r.tmp/('wire-'+root.name)))
            started.append(r.spawn(['start'],root))
        r.env.pop('LD_PRELOAD');r.env.pop('REVIEW_CAPTURE')
        mode='terminal-SIGINT' if (i//2)%2==0 else 'SIGKILL'
        delay=rng.uniform(0,3.5)
        for j,root in enumerate(targets):
            trace=r.tmp/('wire-'+root.name)
            args=['run','e2e',('x' if j==0 else 'y')+'.test.mjs','--wait','12000']
            p,master=terminal(r,root,args,trace);clients.append((root,p,master,trace))
        time.sleep(max(0,t0+delay-time.monotonic()))
        phase={root.name:('ready' if (r.tmp/('gate-'+root.name)).exists() else 'listing' if (r.tmp/('gate-'+root.name+'.listed')).exists() else 'pre-listing') for root in targets}
        killed=[]
        for root,p,master,trace in clients:
            live=p.poll() is None
            killed.append(live)
            if live:
                if mode=='terminal-SIGINT':os.write(master,b'\x03')
                else:p.kill()
        answers=[]
        for j,(root,p,master,trace) in enumerate(clients):
            try:out,err=p.communicate(timeout=14)
            except sp.TimeoutExpired:p.kill();out,err=p.communicate();err+=' [PROBE CLIENT LIMIT]'
            os.close(master)
            wire=trace.read_text(errors='replace') if trace.exists() else ''
            # Match only this caller's complete response chunks, not runners or siblings.
            chunks=wire.split('\nPID ')
            own='\n'.join(c for c in chunks if c.startswith(str(p.pid)+' '))
            receipt='"id":"' in own or '"claimed":true' in own
            # Base has no early ticket; an Again request followed by a successful answer proves admission.
            sent=own.find('\x05[1,')
            admitted=sent>=0 and ',true,{' in own[sent:]
            answers.append(dict(root=root.name,pid=p.pid,code=p.returncode,text=out+err,
                received_ticket=receipt,queue_admitted=admitted,interrupted=killed[j],wire=own))
        start_answers=[]
        for p in started:
            try:out,err=p.communicate(timeout=14)
            except sp.TimeoutExpired:p.kill();out,err=p.communicate();err+=' [PROBE START LIMIT]'
            start_answers.append(dict(code=p.returncode,text=out+err))
        end=time.monotonic()+9
        expected=[root.name+'-'+('x' if j==0 else 'y') for j,root in enumerate(targets)]
        while time.monotonic()<end:
            counts=r.counts()
            if all(counts[k]>=1 for k in expected):break
            time.sleep(.1)
        time.sleep(.25)
        counts=r.counts()
        for j,a in enumerate(answers):
            a['ran']=counts[expected[j]]
            a['accepted']=a['received_ticket'] or a['queue_admitted'] or a['ran']>0
            a['lost']=a['accepted'] and a['ran']==0
        probe.emit(kind='uniform_series',i=i,seed=7411400+i,mode=mode,window_s=3.5,
                   delay_s=delay,phase_at_signal=phase,starts=start_answers,answers=answers,counts=counts)
    except Exception as e:probe.emit(kind='uniform_error',i=i,error=repr(e))
    finally:
        for _,p,master,_ in clients:
            if p.poll() is None:p.kill();p.wait()
        for p in started:
            if p.poll() is None:p.kill();p.wait()
        r.close()

def stops():
    for i,delay in enumerate([.05,.075,.1,.15,.25,.5,.75,1,1.25,1.5,2,2.5]):
        if i%6!=probe.PART:continue
        r=probe.Repo(gated=True);p=None
        try:
            config=r.root/'vitest.config.mjs'
            text=config.read_text().replace("while(!fs.existsSync(gate)&&Date.now()<end)await new Promise(r=>setTimeout(r,10));", "await new Promise(r=>setTimeout(r,1200));")
            config.write_text(text)
            t0=time.monotonic();p=r.spawn(['run','e2e','x.test.mjs','--wait','12000'])
            time.sleep(max(0,t0+delay-time.monotonic()))
            issued=time.monotonic()-t0;stop=r.cmd(['stop','--until-start'],timeout=20)
            at_stop=r.counts()
            try:out,err=p.communicate(timeout=14)
            except sp.TimeoutExpired:p.kill();out,err=p.communicate();err+=' [PROBE CLIENT LIMIT]'
            time.sleep(2)
            status=r.cmd(['status','--json'])
            probe.emit(kind='timed_stop',delay_s=delay,issued_s=issued,stop=stop,code=p.returncode,text=out+err,
                       at_stop=at_stop,counts=r.counts(),status=status)
        except Exception as e:probe.emit(kind='timed_stop_error',i=i,error=repr(e))
        finally:
            if p and p.poll() is None:p.kill();p.wait()
            r.close()

if os.environ.get('REVIEW_SKIP_STOPS')!='1':stops()
# One fixture at a time avoids preexec_fn/PTY use from a multithreaded process.
for i in range(probe.PART*50,(probe.PART+1)*50):series(i)

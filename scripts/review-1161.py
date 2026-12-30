#!/usr/bin/env python3
"""Independent installer probes. Only disposable inputs below RUNNER_TEMP."""
import argparse, concurrent.futures, fcntl, hashlib, json, os, pathlib, shutil, signal, sqlite3, statistics, subprocess, tarfile, tempfile, threading, time, traceback
P=pathlib.Path
ROOT=P(__file__).resolve().parents[1]
SUB=ROOT/'subject'
BASE=ROOT/'control'
OUT=ROOT/'evidence'
OUT.mkdir(exist_ok=True)
START=time.monotonic()
RAW=[]
LOCK=threading.Lock()
def emit(kind, **v):
    row=dict(kind=kind,elapsed=round(time.monotonic()-START,3),**v)
    with LOCK:
        RAW.append(row)
        with (OUT/'observations.jsonl').open('a') as f: f.write(json.dumps(row)+'\n')
        print(json.dumps(row),flush=True)
def run(cmd,env=None,cwd=None,timeout=90):
    t=time.monotonic()
    try:
        r=subprocess.run(list(map(str,cmd)),env=env,cwd=cwd, input=b'' ,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
        return dict(rc=r.returncode,ms=round((time.monotonic()-t)*1000,3),out=r.stdout.decode(errors='replace'),err=r.stderr.decode(errors='replace'))
    except subprocess.TimeoutExpired as e:
        return dict(rc=124,ms=round((time.monotonic()-t)*1000,3),out=(e.stdout or b'').decode(errors='replace'),err=(e.stderr or b'').decode(errors='replace'))
def need(r,what):
    if r['rc']: raise RuntimeError(what+': '+json.dumps(r))
    return r
class Home:
    def __init__(self,name):
        self.h=P(tempfile.mkdtemp(prefix=name+'-',dir=os.environ['TMPDIR'])).resolve()
        self.env={k:v for k,v in os.environ.items() if k in ['PATH','LANG','LC_ALL','SHELL']}
        self.env.update(HOME=str(self.h),GIT_NO_REPLACE_OBJECTS='1')
        dirs={'TMPDIR':'tmp','XDG_DATA_HOME':'data space','XDG_CONFIG_HOME':'config space','XDG_STATE_HOME':'state space','XDG_CACHE_HOME':'cache space','XDG_RUNTIME_DIR':'run','CODEX_HOME':'codex','CLAUDE_CONFIG_DIR':'claude','SQUEAL_BIN_DIR':'bin','SQUEAL_NATIVE_HOME':'native','PI_CODING_AGENT_DIR':'pi'}
        for k,v in dirs.items():
            (self.h/v).mkdir(mode=0o700)
            self.env[k]=str(self.h/v)
        self.env['SQUEAL_RELEASE_SOURCE']=str(ROOT/'assets-head')
        self.launch=self.h/'bin/squeal'
        self.plugin=self.h/'claude/plugins/cache/hearsay/squeal/0.1.812'
        shutil.copytree(ROOT/'stable/plugins/claude-code',self.plugin,symlinks=True)
        # The installed release needs its optional watcher, as a normal installation has.
        (self.plugin/'node_modules').symlink_to(SUB/'node_modules',target_is_directory=True)
        reg=self.h/'claude/plugins/installed_plugins.json'
        reg.write_text(json.dumps({'version':2,'plugins':{'squeal@hearsay':[{'scope':'user','installPath':str(self.plugin),'version':'0.1.812'}]}}))
        self.launch.write_text('#!/bin/sh\n# squeal-launcher format 10\nexec '+shlex_quote(shutil.which('node'))+' --disable-warning=ExperimentalWarning '+shlex_quote(str(self.plugin/'dist/cli/squeal.mjs'))+' "$@"\n')
        self.launch.chmod(0o755)
        self.repos=[]
        self.repo=self.h/'r';self.repo.mkdir()
        self.repos=[self.repo]
        cfg={'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}
        (self.repo/'squeal.config.json').write_text(json.dumps(cfg))
        (self.repo/'package.json').write_text('{"type":"module"}')
        (self.repo/'a.test.mjs').write_text("import test from 'node:test';import assert from 'node:assert/strict';test('independent-check',()=>assert.equal(1,1));\n")
        (self.repo/'node_modules').mkdir()
        need(self.call(['git','init','-q']),'init')
        need(self.call(['git','add','.']),'add')
        need(self.call(['git','-c','user.name=Probe','-c','user.email=probe@example.org','commit','-qm','fixture']),'commit')
        for i in range(1,4):
            q=self.h/('w'+str(i));need(self.call(['git','worktree','add','--detach','-q',q]),'worktree');(q/'node_modules').mkdir();self.repos.append(q)
    def call(self,cmd,cwd=None,timeout=90,extra=None):
        return run(cmd,env=self.env| (extra or {}),cwd=cwd or self.repo,timeout=timeout)
    def switch(self,who='head',method='shell',back=False,version=None,extra=None,timeout=90):
        source=SUB if who=='head' else BASE
        assets=ROOT/('assets-head' if who=='head' else 'assets-base')
        if version=='0.2.0-beta.255': assets=ROOT/'assets-beta'
        if method=='shell':
            cmd=['sh',source/'install.sh','--yes']+(['--rollback'] if back else ['--native','--version',version or '0.1.812','--claude-code'])
        else:
            cmd=[source/'rust/target/debug/squeal','update','--yes']+(['--rollback'] if back else ['--version',version or '0.1.812'])
        return self.call(cmd,timeout=timeout,extra={'SQUEAL_RELEASE_SOURCE':str(assets)}| (extra or {}))
    def hook(self,i,event='session-start'):
        payload=json.dumps({'session_id':'s'+str(i),'cwd':str(self.repos[i%4]),'hook_event_name':'SessionStart' if event=='session-start' else 'PreToolUse','tool_name':'Bash','tool_input':{'command':'true'}}).encode()
        t=time.monotonic()
        cmd=[str(self.plugin/'hooks/run'),'node','--disable-warning=ExperimentalWarning',str(self.plugin/('dist/'+event+'.mjs'))]
        try:
            r=subprocess.run(cmd,input=payload,env=self.env,cwd=self.repos[i%4],stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=5)
            return dict(rc=r.returncode,ms=round((time.monotonic()-t)*1000,3),out=r.stdout.decode(errors='replace'),err=r.stderr.decode(errors='replace'))
        except subprocess.TimeoutExpired:
            return dict(rc=124,ms=5000,out='',err='hook timeout')
    def stop(self):
        for q in self.repos:
            self.call([self.launch,'stop'],cwd=q,timeout=15)
            self.call([SUB/'rust/target/debug/squeal','stop'],cwd=q,timeout=15)
            self.call(['node','--disable-warning=ExperimentalWarning',self.plugin/'dist/cli/squeal.mjs','stop'],cwd=q,timeout=15)
    def close(self):
        self.stop()
        # Only processes whose argv names our private tree. Never touch another install.
        rows=subprocess.check_output(['ps','-axo','pid=,args=']).decode(errors='replace').splitlines()
        for row in rows:
            words=row.strip().split(None,1)
            if len(words)==2 and str(self.h) in words[1]:
                try: os.kill(int(words[0]),signal.SIGTERM)
                except ProcessLookupError: pass
        shutil.rmtree(self.h)
def shlex_quote(s):
    return "'"+s.replace("'","'\\''")+"'"
def smoke():
    h=Home('smoke')
    try:
        emit('smoke-stable-version',**h.call([h.launch,'--version']))
        need(h.call([h.launch,'start']),'stable start')
        emit('smoke-stable-status',**h.call([h.launch,'status','--json','--wait','20000','a.test.mjs']))
        h.stop()
        for method in ['shell','cli']:
            a=h.switch(method=method);emit('smoke-forward',method=method,**a);need(a,'forward')
            need(h.call([h.launch,'start']),'native start')
            emit('smoke-native-status',method=method,**h.call([h.launch,'status','--json','--wait','20000','a.test.mjs']))
            b=h.switch(method=method,back=True);emit('smoke-rollback',method=method,restart='restart' in (b['out']+b['err']).lower(),**b);need(b,'rollback')
        b=h.switch(version='0.2.0-beta.255');emit('smoke-beta255',**b);need(b,'beta255 install')
        emit('smoke-beta-version',**h.call([h.launch,'--version']))
        emit('smoke-over-beta',**h.switch())
    finally: h.close()
def inventory(h):
    # ps evidence plus Linux kernel lock owners (flock excludes simultaneous holders).
    rows=subprocess.check_output(['ps','-axo','pid=,args=']).decode(errors='replace').splitlines()
    rows=[r.strip() for r in rows if str(h.h) in r and ('--serve-live' in r or ' daemon ' in r or ' store-process ' in r)]
    locks=P('/proc/locks').read_text() if P('/proc/locks').exists() else ''
    return rows,locks
def busy(who,old,method,n,timeout=90):
    h=Home('busy')
    quit=threading.Event();samples=[];hooks=[[] for _ in range(16)]
    try:
        if old=='beta': need(h.switch(version='0.2.0-beta.255'),'prepare beta')
        # Establish all four registrations before starting hot sessions.
        for i,q in enumerate(h.repos):
            need(h.call([h.launch,'start'],cwd=q),'start busy')
            emit('busy-initial-status',who=who,old=old,method=method,worktree=i,**h.call([h.launch,'status','--json','--wait','20000','a.test.mjs'],cwd=q))
        def client(i):
            while not quit.is_set():
                t=time.monotonic();r=h.hook(i,'session-start' if len(hooks[i])%2==0 else 'pre-tool-use');r['at']=t;hooks[i].append(r)
                quit.wait(max(0,.2-(time.monotonic()-t)))
        def sample():
            while not quit.is_set():
                t=time.monotonic();rows,locks=inventory(h);samples.append(dict(at=t,processes=rows,locks=locks));quit.wait(.04)
        threads=[threading.Thread(target=client,args=(i,)) for i in range(16)]+[threading.Thread(target=sample)]
        for t in threads:t.start()
        results=[]
        for j in range(n):
            f=h.switch(who=who,method=method,timeout=timeout);results.append(f['rc']);emit('busy-switch',who=who,old=old,method=method,index=j,direction='forward',current=os.readlink(h.h/'native/current') if (h.h/'native/current').is_symlink() else None,pending=(h.h/'native/pending.json').exists(),**f)
            b=h.switch(who=who,method=method,back=old=='stable',version='0.2.0-beta.255' if old=='beta' else None,timeout=timeout);results.append(b['rc']);emit('busy-switch',who=who,old=old,method=method,index=j,direction='back',current=os.readlink(h.h/'native/current') if (h.h/'native/current').is_symlink() else None,pending=(h.h/'native/pending.json').exists(),**b)
            # Never repeat a failed product result until it passes. The next cycle is separately numbered evidence.
        quit.set()
        for t in threads:t.join(7)
        gaps=[max([0]+[(a['at']+a['ms']/1000)-(b['at']+b['ms']/1000) for b,a in zip(seq,seq[1:])]) for seq in hooks]
        flat=[r for seq in hooks for r in seq]
        native_dupes=[s for s in samples if sum('--serve-live' in r for r in s['processes'])>1]
        (OUT/f'busy-{who}-{old}-{method}.json').write_text(json.dumps(dict(hooks=hooks,samples=samples)))
        emit('busy-summary',who=who,old=old,method=method,attempts=len(results),failed=sum(x!=0 for x in results),hooks=len(flat),failed_hooks=sum(r['rc']!=0 for r in flat),slow_hooks=sum(r['ms']>1800 for r in flat),max_hook_ms=max([0]+[r['ms'] for r in flat]),longest_session_gaps_s=gaps,native_process_overlap_samples=len(native_dupes))
        for i,q in enumerate(h.repos):emit('busy-final-status',who=who,old=old,method=method,worktree=i,**h.call([h.launch,'status','--json','--wait','20000','a.test.mjs'],cwd=q))
    finally:
        quit.set();h.close()
def normal():
    homes={who:Home('normal-'+who) for who in ['head','base']}
    try:
        vals={k:[] for k in ['head-hook','base-hook','head-start','base-start']}
        for who,h in homes.items():need(h.switch(who=who,method='cli'),'normal install')
        for j in range(30):
            for who,h in homes.items():
                need(h.call([h.launch,'stop']),'normal stop')
                r=h.call([h.launch,'start']);vals[who+'-start'].append(r['ms']);need(r,'normal start')
                r=h.hook(0,'pre-tool-use');vals[who+'-hook'].append(r['ms'])
        for k,v in vals.items():emit('normal-cost',cell=k,n=len(v),median_ms=statistics.median(v),max_ms=max(v))
        h=homes['head']
        before={str(p.relative_to(h.h/'native')):(p.stat().st_size,p.stat().st_mtime_ns) for p in (h.h/'native').rglob('*') if p.is_file()}
        for j in range(30):h.hook(0,'pre-tool-use')
        after={str(p.relative_to(h.h/'native')):(p.stat().st_size,p.stat().st_mtime_ns) for p in (h.h/'native').rglob('*') if p.is_file()}
        emit('normal-native-writes',changed=[k for k in before.keys()|after.keys() if before.get(k)!=after.get(k)])
        nd=h.h/'native';nd.chmod(0o555)
        emit('normal-readonly-hook',**h.hook(0,'pre-tool-use'));nd.chmod(0o700)
    finally:
        for h in homes.values():h.close()
def kill_shell():
    for back in [False,True]:
        stages=['first-journal','sealed','full-journal','history','current','entrypoint','before-journal-removal','enospc'] if not back else ['first-journal','entrypoint','current','before-journal-removal','enospc']
        for stage in stages:
            h=Home('kill')
            try:
                if back:need(h.switch(),'kill prep')
                need(h.call([h.launch,'start']),'pre-kill start')
                trace=OUT/('kill-'+str(back)+'-'+stage+'.jsonl')
                extra={'NODE_OPTIONS':'--require='+str(ROOT/'scripts/review-1161-kill.cjs'),'REVIEW_STAGE':stage,'REVIEW_TRACE':str(trace)}
                r=h.switch(back=back,extra=extra)
                emit('kill-shell',back=back,stage=stage,trace=trace.read_text() if trace.exists() else '',**r)
                # Nothing but sessions after the interruption. Capture immediate and bounded recovery.
                a=h.hook(0);emit('kill-session-alone',back=back,stage=stage,**a)
                emit('kill-session-status',back=back,stage=stage,**h.call([h.launch,'status','--json','--wait','5000','a.test.mjs'],timeout=10))
                r=h.switch(back=back);emit('kill-next-installer',back=back,stage=stage,pending=(h.h/'native/pending.json').exists(),**r)
            finally:h.close()
    # First journal interrupted, then a reboot clears runtime sockets only.
    h=Home('reboot')
    try:
        trace=OUT/'reboot.jsonl'
        emit('reboot-kill',**h.switch(extra={'NODE_OPTIONS':'--require='+str(ROOT/'scripts/review-1161-kill.cjs'),'REVIEW_STAGE':'sealed','REVIEW_TRACE':str(trace)}))
        h.stop();shutil.rmtree(h.h/'run');(h.h/'run').mkdir(mode=0o700)
        emit('reboot-next-installer',**h.switch())
    finally:h.close()
    # A stale dead-owner record and a record whose PID is a later process.
    for owner in ['dead','reused']:
        h=Home('stale')
        sleeper=subprocess.Popen(['sleep','30'])
        try:
            j=h.h/'native/pending.json'
            j.write_text(json.dumps({'schemaVersion':1,'pid':99999999 if owner=='dead' else sleeper.pid,'changes':[],'made':[],'gone':[]}))
            if owner=='reused':os.utime(j,(time.time()-30,time.time()-30))
            emit('stale-next-installer',owner=owner,**h.switch())
        finally:sleeper.terminate();sleeper.wait();h.close()
    h=Home('two')
    try:
        def one():return h.switch()
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            results=list(pool.map(lambda _:one(),range(2)))
        emit('two-installers',results=results)
        emit('two-installers-recover',**h.switch())
    finally:h.close()
def seam():
    h=Home('seam')
    try:
        need(h.switch(version='0.2.0-beta.255'),'old beta prep')
        # A new clone not in the installer's census: old binaries ignore the directory flock.
        new=h.h/'unseen';new.mkdir()
        for f in ['a.test.mjs','squeal.config.json','package.json']:shutil.copy2(h.repo/f,new/f)
        (new/'node_modules').mkdir()
        need(h.call(['git','init','-q'],cwd=new),'new init')
        need(h.call(['git','add','.'],cwd=new),'new add')
        need(h.call(['git','-c','user.name=Probe','-c','user.email=probe@example.org','commit','-qm','fixture'],cwd=new),'new commit')
        nd=os.open(h.h/'native',os.O_RDONLY);fcntl.flock(nd,fcntl.LOCK_EX)
        emit('old-beta-unseen-with-switch-lock',**h.call([h.launch,'start'],cwd=new,timeout=10))
        emit('old-beta-unseen-status',**h.call([h.launch,'status','--json'],cwd=new))
        fcntl.flock(nd,fcntl.LOCK_UN);os.close(nd)
        h.call([h.launch,'stop'],cwd=new)
        # Actual published updater is separate from the candidate updater over old state.
        emit('published-beta-updater',**h.call([h.launch,'update','--version','0.1.812','--yes']))
        emit('candidate-shell-after-published-updater',**h.switch())
    finally:h.close()
    h=Home('helper')
    try:
        helper=h.h/'bin/flock'
        helper.write_text("#!/bin/sh\nexec /usr/bin/perl -e 'flock(STDIN,6) or exit 1; kill 9,$$'\n");helper.chmod(0o755)
        emit('killed-lock-helper',**h.switch(extra={'PATH':str(h.h/'bin')+':'+h.env['PATH']}))
        helper.unlink()
        emit('after-killed-lock-helper',**h.switch())
    finally:h.close()
def rustkill(idle=False):
    for back in [False,True]:
        n=20
        for step in range(21):
            h=Home('rust-kill')
            try:
                if back:need(h.switch(method='cli'),'rust kill prep')
                if back or not idle:need(h.call([h.launch,'start']),'rust pre-kill start')
                r=h.switch(method='cli',back=back,extra={'SQUEAL_TEST_CRASH_AT':str(step)})
                journal=h.h/'native/pending.json'
                record=json.loads(journal.read_text()) if journal.exists() else {}
                emit('kill-rust',back=back,step=step,changes=len(record.get('changes',[])),**r)
                emit('kill-rust-session-alone',back=back,step=step,**h.hook(0))
                emit('kill-rust-next-installer',back=back,step=step,**h.switch(method='cli',back=back))
                # commit() runs one crash point before each change and one after all.
                if step==0 and record:
                    changes=record['changes'];n=len({c['path'] for c in changes})
                if step>=n:break
            finally:h.close()
def seam2():
    h=Home('seam2')
    try:
        need(h.switch(version='0.2.0-beta.255'),'old beta prep')
        need(h.call([h.launch,'start']),'old beta start')
        new=h.h/'unseen';new.mkdir()
        for f in ['a.test.mjs','squeal.config.json','package.json']:shutil.copy2(h.repo/f,new/f)
        (new/'node_modules').mkdir()
        need(h.call(['git','init','-q'],cwd=new),'new init')
        need(h.call(['git','add','.'],cwd=new),'new add')
        need(h.call(['git','-c','user.name=Probe','-c','user.email=probe@example.org','commit','-qm','fixture'],cwd=new),'new commit')
        trace=OUT/'actual-unseen.json'
        r=h.switch(extra={'NODE_OPTIONS':'--require='+str(ROOT/'scripts/review-1161-unseen.cjs'),'REVIEW_UNSEEN':str(new),'REVIEW_TRACE':str(trace)})
        emit('actual-switch-unseen-clone',old_start=json.loads(trace.read_text()) if trace.exists() else None,**r)
        h.call([h.launch,'stop'],cwd=new)
        # Installed candidate rejects the same new clone while its home lock is held.
        need(h.switch(),'candidate prep')
        nd=os.open(h.h/'native',os.O_RDONLY);fcntl.flock(nd,fcntl.LOCK_EX)
        emit('candidate-unseen-with-switch-lock',**h.call([h.launch,'start'],cwd=new,timeout=10))
        if os.uname().sysname=='Linux':
            env_args=[k+'='+v for k,v in h.env.items()]
            emit('separate-pid-namespace',**run(['sudo','unshare','--pid','--fork','--mount-proc','--','setpriv','--reuid='+str(os.getuid()),'--regid='+str(os.getgid()),'--init-groups','env','-i',*env_args,str(h.launch),'start',str(new)],timeout=20))
        fcntl.flock(nd,fcntl.LOCK_UN);os.close(nd)
        h.call([h.launch,'stop'],cwd=new)
    finally:h.close()
def quotes_and_delivery():
    h=Home("quote's home ")
    try:
        emit('shell-version',**h.call(['/bin/bash','--version']))
        emit('shell-syntax',**h.call(['sh','-n',SUB/'install.sh']))
        for method in ['shell','cli']:
            emit('quote-path-forward',method=method,**h.switch(method=method))
            emit('quote-path-start',method=method,**h.call([h.launch,'start']))
            emit('quote-path-hook',method=method,**h.hook(0))
            emit('quote-path-back',method=method,**h.switch(method=method,back=True))
        # A registered session must receive one failure and one recovery around a switch.
        need(h.switch(),'delivery prep')
        for i in range(16):h.hook(i)
        phases=[]
        for outcome in ['fail','pass']:
            for q in h.repos:
                (q/'a.test.mjs').write_text("import test from 'node:test';import assert from 'node:assert/strict';test('independent-check',()=>assert.equal(1,"+('2' if outcome=='fail' else '1')+"));\n")
            # Switch while the change is being observed; do not make a manual run.
            emit('delivery-switch',outcome=outcome,**h.switch())
            for q in h.repos:
                emit('delivery-status',outcome=outcome,**h.call([h.launch,'status','--json','--wait','20000','a.test.mjs'],cwd=q))
            got=[[] for _ in range(16)]
            for j in range(6):
                for i in range(16):
                    r=h.hook(i,'pre-tool-use')
                    if r['out']:got[i].append(r['out'])
                time.sleep(.2)
            emit('delivery-hook-texts',outcome=outcome,texts=got)
        if os.uname().sysname=='Linux':
            # Installation remains owned by runner; another uid receives a separate private HOME/repo.
            other=Home('other-user')
            try:
                need(run(['sudo','chown','-R','nobody:nogroup',str(other.h)]),'chown private other home')
                env=other.env|{'SQUEAL_NATIVE_HOME':h.env['SQUEAL_NATIVE_HOME']}
                # Traverse the installed tree but keep it unwritable to the other user.
                h.h.chmod(0o755)
                cmd=['sudo','-u','nobody','env','-i',*[k+'='+v for k,v in env.items()],str(h.h/'native/current/bin/squeal'),'start',str(other.repo)]
                emit('different-user-installation',**run(cmd,timeout=20))
                emit('different-user-stop',**run(cmd[:-2]+['stop',str(other.repo)],timeout=20))
            finally:
                run(['sudo','chown','-R',str(os.getuid())+':'+str(os.getgid()),str(other.h)])
                other.close()
    finally:h.close()
def final_checks():
    # Compare ordinary stable startup with the pre-change updater, no fault injection.
    for who in ['base','head']:
        for trial in range(5):
            h=Home('immediate-control')
            try:
                need(h.call([h.launch,'start']),'immediate stable start')
                r=h.switch(who=who,method='cli');emit('immediate-start-control',who=who,trial=trial,**r)
                if r['rc']:emit('immediate-start-retry',who=who,trial=trial,**h.switch(who=who,method='cli'))
            finally:h.close()
    # Base has no directory lock: start the unseen clone just after its first census.
    for who in ['base','head']:
        h=Home('unseen-control')
        try:
            need(h.switch(version='0.2.0-beta.255'),'published beta prep')
            need(h.call([h.launch,'start']),'published beta start')
            new=h.h/'unseen';shutil.copytree(h.repo,new,ignore=shutil.ignore_patterns('.git'))
            need(h.call(['git','init','-q'],cwd=new),'unseen init')
            need(h.call(['git','add','.'],cwd=new),'unseen add')
            need(h.call(['git','-c','user.name=Probe','-c','user.email=probe@example.org','commit','-qm','fixture'],cwd=new),'unseen commit')
            trace=OUT/('unseen-control-'+who+'.json')
            r=h.switch(who=who,extra={'NODE_OPTIONS':'--require='+str(ROOT/'scripts/review-1161-unseen.cjs'),'REVIEW_CENSUS':'1','REVIEW_UNSEEN':str(new),'REVIEW_TRACE':str(trace)})
            emit('unseen-control',who=who,old_start=json.loads(trace.read_text()) if trace.exists() else None,**r)
            if r['rc']:emit('unseen-control-retry',who=who,**h.switch(who=who))
            h.call([h.launch,'stop'],cwd=new)
        finally:h.close()
    for interrupted in [False,True]:
        h=Home('rollback-advice')
        try:
            need(h.switch(),'rollback advice prep')
            if interrupted:
                trace=OUT/'rollback-advice-kill.jsonl'
                r=h.switch(back=True,extra={'NODE_OPTIONS':'--require='+str(ROOT/'scripts/review-1161-kill.cjs'),'REVIEW_STAGE':'before-journal-removal','REVIEW_TRACE':str(trace)})
                emit('rollback-advice-kill',**r)
                assert r['rc']==137,r
            r=h.switch(back=True);emit('rollback-advice',recovered=interrupted,**r)
            need(r,'rollback advice')
            assert r['out'].endswith('Restart open harness sessions.\n'),r
        finally:h.close()
    # Wait until stable's store is current, then every forward publication kill is real.
    n=20
    for step in range(21):
        h=Home('settled-rust-kill')
        try:
            need(h.call([h.launch,'start']),'settled start')
            need(h.call([h.launch,'status','--json','--wait','20000','a.test.mjs']),'settled store')
            r=h.switch(method='cli',extra={'SQUEAL_TEST_CRASH_AT':str(step)})
            journal=h.h/'native/pending.json';record=json.loads(journal.read_text()) if journal.exists() else {}
            emit('settled-forward-kill',step=step,changes=len(record.get('changes',[])),**r)
            if r['rc']!=-9:
                # Refusal preceded publication; retry the same real update after settling.
                r=h.switch(method='cli',extra={'SQUEAL_TEST_CRASH_AT':str(step)})
                emit('settled-forward-kill-retry',step=step,**r)
            emit('settled-kill-hook',step=step,**h.hook(0))
            emit('settled-kill-repair',step=step,**h.switch(method='cli'))
            if step==0 and record:n=len({c['path'] for c in record['changes']})
            if step>=n:break
        finally:h.close()

def retry_kill():
    for step in [0,1]:
        for trial in range(3):
            h=Home('retry-kill')
            try:
                r=h.switch(method='cli',extra={'SQUEAL_TEST_CRASH_AT':str(step)})
                emit('retry-kill',step=step,trial=trial,**r);assert r['rc']==-9,r
                emit('retry-kill-hook',step=step,trial=trial,**h.hook(0))
                for attempt in range(3):
                    r=h.switch(method='cli')
                    emit('retry-kill-ordinary-update',step=step,trial=trial,attempt=attempt+1,pending=(h.h/'native/pending.json').exists(),**r)
                    if not r['rc']:break
                assert r['rc']==0,('all ordinary retries refused',step,trial,r)
            finally:h.close()

def row1181():
    # First update: actual old registrations refresh; removed/moved registrations stay put.
    for variant in ['registered','removed','moved']:
        h=Home('row1181-'+variant)
        try:
            op=P(h.env['XDG_CONFIG_HOME'])/'opencode/opencode.json';op.parent.mkdir(parents=True)
            pi=P(h.env['PI_CODING_AGENT_DIR'])/'settings.json'
            data=P(h.env['XDG_DATA_HOME'])/'squeal'
            for name in ['pi','opencode']:
                base=data/name;(base/'old').mkdir(parents=True);(base/'current').symlink_to('old')
            target='file:'+str(data/'opencode/current')
            old='file:'+str(data/'opencode/old')
            oc={'plugin':[['other',{'keep':1}],[old,{'option':2}]]} if variant=='registered' else {'plugin':['other']}
            pc={'packages':[{'source':str(data/'pi/old'),'option':3},'other']} if variant=='registered' else {'packages':['other']}
            op.write_text(json.dumps(oc));pi.write_text(json.dumps(pc))
            moved=op.with_suffix('.jsonc');moved_bytes='// moved\n'+json.dumps({'plugin':[target]})
            if variant=='moved':moved.write_text(moved_bytes)
            original=(op.read_bytes(),pi.read_bytes())
            r=h.switch(method='cli');emit('1181-registration',variant=variant,**r);need(r,'registration switch')
            got=(json.loads(op.read_text()),json.loads(pi.read_text()))
            if variant=='registered':
                assert got[0]['plugin']==[['other',{'keep':1}],[target,{'option':2}]],got
                assert got[1]['packages']==[{'source':str(data/'pi/current'),'option':3},'other'],got
            else:
                assert (op.read_bytes(),pi.read_bytes())==original,got
                if variant=='moved':assert moved.read_text()==moved_bytes
            emit('1181-registration-checked',variant=variant,opencode=got[0],pi=got[1])
        finally:h.close()
    h=Home('row1181-noop')
    try:
        codex=P(h.env['CODEX_HOME'])/'plugins/cache/hearsay/squeal/1.0.4'
        shutil.copytree(SUB/'plugins/codex',codex)
        def tree_hash(root):return {str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest() for p in root.rglob('*') if p.is_file()}
        trusted=tree_hash(codex)
        need(h.switch(method='cli'),'noop install')
        assert tree_hash(codex)==trusted,'Codex trusted plugin changed'
        need(h.call([h.launch,'start']),'noop start')
        need(h.call([h.launch,'status','--json','--wait','20000','a.test.mjs']),'noop current')
        before=inventory(h)[0]
        r=h.switch(method='cli');after=inventory(h)[0]
        emit('1181-noop',before=before,after=after,codex_plugin_unchanged=tree_hash(codex)==trusted,**r)
        need(r,'noop');assert 'up to date' in r['out'] and before==after and before,r
        assert tree_hash(codex)==trusted,'Codex changed at noop'
        h.stop()
        # A newly installed plugin's hook must still join the update plan.
        new=h.plugin.parent/'0.1.813';(new/'hooks').mkdir(parents=True)
        shutil.copy2(ROOT/'stable/plugins/claude-code/hooks/run',new/'hooks/run')
        r=h.switch(method='cli');emit('1181-new-hook',**r);need(r,'new hook refresh')
        assert 'up to date' not in r['out'] and '# Native hook' in (new/'hooks/run').read_text(),r
        # Missing version is rebuilt, never optimistically skipped.
        runtime=h.h/'native/versions/0.1.812';runtime.rename(h.h/'aside')
        r=h.switch(method='cli');emit('1181-missing-runtime',**r);need(r,'missing runtime')
        assert 'up to date' not in r['out'] and (runtime/'bin/squeal').is_file(),r
        # Damaged immutable bytes must give a refusal, never a no-op claim.
        binary=runtime/'bin/squeal';binary.write_bytes(binary.read_bytes()+b'probe-damage')
        r=h.switch(method='cli');emit('1181-damaged-runtime',**r)
        assert r['rc']!=0 and 'up to date' not in r['out'],r
    finally:h.close()

def main():
    args=argparse.ArgumentParser();args.add_argument('mode');a=args.parse_args()
    if a.mode=='slowcell':
        busy('head','beta','cli',5,timeout=300)
        busy('base','beta','cli',1,timeout=300)
        busy('base','stable','cli',5,timeout=300)
    if a.mode=='row1181':row1181()
    if a.mode=='retrykill':retry_kill()
    if a.mode=='final':final_checks()
    if a.mode=='smoke':smoke()
    if a.mode=='busy':
        smoke()
        n=20 if os.uname().sysname=='Linux' else 10
        for who in ['head','base']:
            for old in ['stable','beta']:
                for method in ['shell','cli']:busy(who,old,method,n if who=='head' else 2)
    if a.mode=='normal':
        smoke();normal()
    if a.mode=='kill':
        smoke();kill_shell()
    if a.mode=='seam':
        smoke();seam()
    if a.mode=='rustkill':
        smoke();rustkill()
    if a.mode=='seam2':
        smoke();seam2()
    if a.mode=='quotes':
        smoke();quotes_and_delivery()
    if a.mode=='rustkillidle':
        smoke();rustkill(idle=True)
try:main()
except Exception as e:
    emit('probe-error',error=str(e),traceback=traceback.format_exc());raise

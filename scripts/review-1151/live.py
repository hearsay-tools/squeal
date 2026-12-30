"""Shipping daemon supplement and exact stable-tag controls. Private fixtures only."""
import json, os, pathlib, signal, subprocess, sys, tempfile, time
import probe as p

SIDE=os.environ['PROBE_SIDE']
CALL=([p.NODE,os.environ['STABLE_CLI']] if SIDE=='stable' else [os.environ['PROBE_CLI']])

def command(root, args, env):
    r=subprocess.run(CALL+args,cwd=root,env=env,text=True,capture_output=True,timeout=90)
    p.emit(kind='command',side=SIDE,args=args,exit=r.returncode,stdout=r.stdout,stderr=r.stderr)
    return r

def snapshot(root):
    file=root/'.git/squeal/store.sqlite'
    return json.loads(p.cmd([sys.executable,str(p.HERE/'read.py'),str(file)],root))

def run(base,case,cut,rep):
    root=p.fixture(base,f'{case}-{cut or "live"}-{rep}')
    p.prepare_case(root,case)
    runtime=pathlib.Path(tempfile.mkdtemp(prefix='r',dir=os.environ['TMPDIR']))
    env=dict(os.environ,HOME=str(runtime),XDG_RUNTIME_DIR=str(runtime),SQUEAL_RUNNER_HOST=os.environ.get('PROBE_BUNDLE',''),SQUEAL_CLI=os.environ.get('STABLE_CLI',''))
    log=(p.OUT/f'{root.name}-daemon.log').open('w')
    daemon=None
    def launch():
        return subprocess.Popen(CALL+['daemon',str(root)],cwd=root,env=env,stdout=log,stderr=log,start_new_session=True)
    try:
        daemon=launch()
        names=['t'+str(n)+'.test.mjs' for n in range(7)]+['sub/t7.test.mjs']
        end=time.monotonic()+60
        while time.monotonic()<end:
            try:
                observed=snapshot(root)
                if len(observed['states'])==8 and all(s[2:]==['pass','current'] for s in observed['states']): break
            except (subprocess.CalledProcessError, ValueError): pass
            if daemon.poll() is not None: raise RuntimeError(f'daemon exited {daemon.returncode}')
            time.sleep(.1)
        first=command(root,['status','--wait','60000',*names,'--json'],env)
        initial=snapshot(root)
        assert len(initial['states'])==8 and all(s[2:]==['pass','current'] for s in initial['states']), initial
        if cut=='before-reconcile': os.kill(daemon.pid,signal.SIGSTOP)
        p.put(root,'v0.mjs','export default 1;\n// shipping edit\n')
        if cut=='after-commit':
            end=time.monotonic()+15
            while time.monotonic()<end:
                now=snapshot(root)
                if now['revision']>initial['revision']: break
                time.sleep(.01)
            assert now['revision']>initial['revision'], 'no revision committed'
            os.kill(daemon.pid,signal.SIGSTOP)
        if cut:
            # This is the shipping foreground daemon, not a dropped Journal.
            os.killpg(daemon.pid,signal.SIGKILL);daemon.wait(timeout=10)
            p.mutate(root,case)
            daemon=launch()
        else: p.mutate(root,case)
        window_wait=command(root,['status','--wait','60000',*names,'--json'],env)
        window=snapshot(root)
        # Preserve the immediate CLI answer separately from the later sample.
        time.sleep(2)
        final_wait=command(root,['status','--wait','60000',*names,'--json'],env)
        final=snapshot(root)
        plain={}
        for path in names:
            r=subprocess.run([p.NODE,'--test',path],cwd=root,env=env,capture_output=True,text=True)
            plain[path]=r.returncode==0
        wrong=[s for s in final['states'] if s[1] in plain and not plain[s[1]] and s[2:]==['pass','current']]
        p.emit(kind='live-control',side=SIDE,case=case,cut=cut,rep=rep,initial=initial,window=window,window_exit=window_wait.returncode,final=final,final_exit=final_wait.returncode,plain=plain,false_passes=wrong)
    finally:
        if daemon is not None and daemon.poll() is None:
            os.killpg(daemon.pid,signal.SIGKILL);daemon.wait(timeout=10)
        log.close()

with tempfile.TemporaryDirectory(prefix='review-live-',dir=os.environ['TMPDIR']) as raw:
    base=pathlib.Path(raw)
    cases=([(case,None,n) for case in p.CASES for n in range(5)] if SIDE=='stable' else
        [(case,cut,n) for case in ['link-target','lock-and-install','workspace-content'] for cut in ['before-reconcile','after-commit'] for n in range(5)])
    if os.environ.get('PROBE_LIVE_KILL'):
        cases=[(case,cut,n) for case in ['link-target','lock-and-install','workspace-content'] for cut in ['before-reconcile','after-commit'] for n in range(5)]
    for args in cases:
        try: run(base,*args)
        except Exception as error:
            import traceback
            p.emit(kind='error',side=SIDE,case=args,error=str(error),trace=traceback.format_exc())
    p.emit(kind='live-complete',side=SIDE,requested=len(cases))

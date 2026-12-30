import concurrent.futures as cf
import hashlib, json, os, pathlib, pty, select, shutil, signal, statistics, subprocess as sp, sys, tempfile, time, traceback
P = pathlib.Path
T = P(os.environ['TMPDIR'])
OUT = T/'results'
NODE = shutil.which('node')
GIT = shutil.which('git')
HEAD = '0bd1df5d7d61667a40d1db57a3016992fd46efdf'
DIST = T/'head/plugins/claude-code/dist'
STABLE = T/'stable/plugins/claude-code/dist'
BINS = {'head':[str(T/'head-squeal')], 'base':[str(T/'base-squeal')], 'stable':[NODE,str(STABLE/'cli/squeal.mjs')]}
WRITER = r'''
const fs=require('node:fs'), cp=require('node:child_process'), path=require('node:path');
const root=process.env.BEATS_ROOT, role=process.argv[2]==='child'?'child':'leader';
fs.appendFileSync(root+'/pids',JSON.stringify({pid:process.pid,role})+'\n');
process.on('SIGTERM',()=>fs.appendFileSync(root+'/term','x'));
if(role==='leader')cp.spawn(process.execPath,[__filename,'child'],{stdio:'ignore'});
setInterval(()=>fs.appendFileSync(root+'/'+role,'x'),20);
setTimeout(()=>process.exit(1),10000);
'''
TRAP = "process.on('SIGTERM',()=>{});\n"
LAUNCH = r'''
import os,subprocess,sys
p=subprocess.Popen([sys.executable,'-c',"import os,signal,time,pathlib; p=pathlib.Path(os.environ['BEATS_ROOT']);(p/'bystander').write_text(str(os.getpid()));[(signal.signal(s,signal.SIG_IGN)) for s in (signal.SIGINT,signal.SIGTERM,signal.SIGHUP)];time.sleep(120)"])
os.execvpe(sys.argv[1],sys.argv[1:],os.environ)
'''
def run(cmd,cwd=None,env=None,timeout=20):
    return sp.run(cmd,cwd=cwd,env=env,stdout=sp.PIPE,stderr=sp.PIPE,timeout=timeout)
def git(root,*args):
    r=run([GIT,*args],root)
    if r.returncode: raise RuntimeError(('git',args,r.stderr.decode()))
    return r.stdout

def procs():
    r=run(['ps','-axo','pid=,ppid=,pgid=,stat=,command='])
    rows=[]
    for line in r.stdout.decode(errors='replace').splitlines():
        a=line.strip().split(None,4)
        if len(a)==5:
            try: rows.append(dict(pid=int(a[0]),ppid=int(a[1]),pgid=int(a[2]),stat=a[3],cmd=a[4]))
            except ValueError: pass
    return rows

def fixture(phase,variant='resistant'):
    d=P(tempfile.mkdtemp(prefix='case-',dir=T)); root=d/'repo'; root.mkdir()
    for n in ['home','tmp','run','beats']: (d/n).mkdir()
    env={k:os.environ[k] for k in ['PATH','SystemRoot'] if k in os.environ}
    env.update(HOME=str(d/'home'),TMPDIR=str(d/'tmp'),XDG_RUNTIME_DIR=str(d/'run'),BEATS_ROOT=str(d/'beats'),GIT_NO_REPLACE_OBJECTS='1',CI='true',SQUEAL_CI_DIST=str(DIST),SQUEAL_RUNNER_HOST=str(DIST/'cli/squeal.mjs'))
    (root/'package.json').write_text(json.dumps({'name':'signal-probe','version':'1.0.0','private':True}))
    (root/'package-lock.json').write_text(json.dumps({'name':'signal-probe','version':'1.0.0','lockfileVersion':3,'requires':True,'packages':{'':{'name':'signal-probe','version':'1.0.0'}}}))
    (root/'writer.cjs').write_text(WRITER)
    (root/'trap.cjs').write_text(TRAP)
    (root/'x.cjs').write_text('module.exports=1;\n')
    entry={'name':'node','include':['*.test.cjs']}
    if variant=='resistant': entry['argv']=['--require',str(root/'trap.cjs')]
    if 'prepare' in phase: entry['prepare']={'command':[NODE,str(root/'writer.cjs')],'timeoutSeconds':30}
    (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[entry]}))
    (root/'.gitignore').write_text('squeal-parts/\n')
    test="const x=require('./x.cjs');require('node:test')('value',()=>require('node:assert').equal(x,2));\n"
    if 'test' in phase or phase.startswith('proof-') and 'prepare' not in phase:
        side='1' if phase=='proof-red' else '2'
        test="const x=require('./x.cjs');if(x==="+side+")require('./writer.cjs');require('node:test')('value',()=>require('node:assert').equal(x,2));\n"
    (root/'a.test.cjs').write_text(test)
    (root/'tracked.txt').write_text('saved before stash\n')
    git(root,'init','-q'); git(root,'add','.'); git(root,'-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','base')
    (root/'x.cjs').write_text('module.exports=2;\n')
    if phase.startswith('proof'):
        git(root,'add','x.cjs'); git(root,'-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','head')
    # Keep HEAD^ as source base for proof: added file doesn't affect explicit source selection.
    if phase.startswith('proof'):
        env['PROOF_BASE']=git(root,'rev-parse','HEAD^').decode().strip()
    (root/'tracked.txt').write_text('a prior stash\n'); git(root,'stash','push','-qm','prior user stash')
    if not phase.startswith('proof'): (root/'x.cjs').write_text('module.exports=2;\n')
    (root/'tracked.txt').write_text('staged user data\n'); git(root,'add','tracked.txt'); (root/'tracked.txt').write_text('unstaged user data\n')
    (root/'untracked.txt').write_text('untracked user data\n')
    if phase.startswith('ci-endpoint'):
        shim=d/'shim';shim.mkdir()
        wrapper='''#!'''+sys.executable+'''\nimport os,sys,subprocess,pathlib\nb=pathlib.Path(os.environ['BEATS_ROOT'])\nblock=('ls-tree' in sys.argv and os.environ['END_PHASE']=='before') or ((b/'command-done').exists() and any(x in sys.argv for x in ['ls-tree','cat-file','rev-parse']))\nif block:\n (b/'endpoint-wrapper').write_text(str(os.getpid()))\n subprocess.run(['''+repr(NODE)+''','''+repr(str(root/'writer.cjs'))+'''])\nelse: os.execv('''+repr(GIT)+''',['git']+sys.argv[1:])\n'''
        (shim/'git').write_text(wrapper); (shim/'git').chmod(0o700)
        env['PATH']=str(shim)+os.pathsep+env['PATH'];env['END_PHASE']=phase.rsplit('-',1)[-1]
    return d,root,env

def state(root):
    return {'head':git(root,'rev-parse','HEAD').decode().strip(),'index':git(root,'ls-files','--stage','-z').decode(),'stash':git(root,'stash','list','--format=%H').decode(),'status':git(root,'status','--porcelain=v1','-uall').decode(),'files':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir() if p.is_file()}}

def command(label,phase,root,env):
    cmd=BINS[label].copy()
    if label=='stable': env['SQUEAL_RUNNER_HOST']=str(STABLE/'cli/squeal.mjs');env['SQUEAL_CI_DIST']=str(STABLE)
    if phase.startswith('code'): return cmd+['code','--base','HEAD','--json']
    if phase.startswith('proof'): return cmd+['proof','a.test.cjs','--base',env['PROOF_BASE'],'--case','source','--source','x.cjs','--json']
    if phase=='ci-command': return cmd+['ci','record','--out','../parts','--',NODE,str(root/'writer.cjs')]
    return cmd+['ci','record','--out','../parts','--',NODE,'-e',"require('fs').writeFileSync(process.env.BEATS_ROOT+'/command-done','x')"]

def beats(d):
    return {n:(d/'beats'/n).stat().st_size if (d/'beats'/n).exists() else 0 for n in ['leader','child']}

def owned(d):
    key=str(d)
    pids=[]
    for row in procs():
        if key in row['cmd'] and row['pid']!=os.getpid() and not row['stat'].startswith('Z'): pids.append(row)
    return pids

def cleanup(d,p=None):
    if p is not None and p.poll() is None:
        try: os.killpg(p.pid,signal.SIGKILL)
        except ProcessLookupError: pass
        try:p.wait(timeout=3)
        except sp.TimeoutExpired:pass
    # Only unique fixture paths of processes this script started; never a bare global PID.
    for row in owned(d):
        try:os.kill(row['pid'],signal.SIGKILL)
        except ProcessLookupError:pass
    b=d/'beats/bystander'
    if b.exists():
        pid=int(b.read_text())
        rows={r['pid']:r for r in procs()}
        if pid in rows and 'BEATS_ROOT' in rows[pid]['cmd']:
            try:os.kill(pid,signal.SIGKILL)
            except ProcessLookupError:pass
    shutil.rmtree(d,ignore_errors=True)

def one_case(spec):
    label,phase,sig_name,target,twice,round_,variant=spec
    result=dict(label=label,phase=phase,signal=sig_name,target=target,twice=twice,round=round_,variant=variant)
    d=None;p=None
    try:
        d,root,env=fixture(phase,variant)
        before=state(root)
        (d/'launch.py').write_text(LAUNCH)
        cmd=command(label,phase,root,env)
        with open(d/'out','wb') as stdout,open(d/'err','wb') as stderr:
            p=sp.Popen([sys.executable,str(d/'launch.py')]+cmd,cwd=root,env=env,stdin=sp.DEVNULL,stdout=stdout,stderr=stderr,start_new_session=True)
            deadline=time.monotonic()+15
            while p.poll() is None and (not all(beats(d).values()) or not (d/'beats/bystander').exists()) and time.monotonic()<deadline: time.sleep(.01)
            result['ready']=all(beats(d).values())
            result['tree_before']=owned(d)
            if not result['ready']:
                result['early_rc']=p.poll();result['error']='not ready'
            else:
                sig=getattr(signal,'SIG'+sig_name)
                t=time.monotonic()
                if target=='group': os.killpg(p.pid,sig)
                else: p.send_signal(sig)
                if twice:
                    time.sleep(.02)
                    if p.poll() is None:
                        if target=='group':os.killpg(p.pid,sig)
                        else:p.send_signal(sig)
                try:p.wait(timeout=5)
                except sp.TimeoutExpired:result['hang']=True
                result['rc']=p.poll();result['exit_ms']=round((time.monotonic()-t)*1000,2)
                at=beats(d);time.sleep(.5);after=beats(d)
                result['writes_after_exit']={k:after[k]-at[k] for k in at}
                result['alive_after_exit']=owned(d)
                user=int((d/'beats/bystander').read_text())
                result['bystander_alive']=any(r['pid']==user and not r['stat'].startswith('Z') for r in procs())
                result['git_unchanged']=before==state(root)
        result['stdout']=(d/'out').read_text(errors='replace')[-6000:]
        result['stderr']=(d/'err').read_text(errors='replace')[-6000:]
    except Exception as e:result['error']=repr(e);result['traceback']=traceback.format_exc()
    finally:
        if d:cleanup(d,p)
    return result

def signal_matrix():
    phases=['code-prepare','code-test','proof-prepare','proof-red','proof-head','ci-endpoint-after']
    specs=[]
    for label in BINS:
        for phase in phases:
            for sig in ['INT','TERM','HUP']+(['KILL'] if phase.startswith('ci-endpoint') else []):
                for target in ['alone','group']:
                    for twice in [False,True]:
                        for n in range(10):specs.append((label,phase,sig,target,twice,n,'resistant'))
    # First run the discriminating second-interrupt case and report immediately.
    quick=[]
    for label in BINS:
        for phase in ['code-test','proof-red','proof-head']:
            quick.append(one_case((label,phase,'INT','alone',True,-1,'resistant')))
    (OUT/'quick.json').write_text(json.dumps(quick,indent=2));print('QUICK',json.dumps(quick),flush=True)
    rows=[]
    with cf.ThreadPoolExecutor(max_workers=4) as pool,open(OUT/'signals.jsonl','w') as f:
        for row in pool.map(one_case,specs):
            rows.append(row);f.write(json.dumps(row)+'\n');f.flush()
            if len(rows)%100==0:print('SIGNALS',len(rows),'/',len(specs),flush=True)
    summary={}
    for label in BINS:
        rs=[r for r in rows if r['label']==label]
        summary[label]={'cases':len(rs),'not_ready':sum(not r.get('ready') for r in rs),'errors':sum('error' in r for r in rs),'hangs':sum(r.get('hang',False) for r in rs),'writing_cases':sum(any(r.get('writes_after_exit',{}).values()) for r in rs),'git_changed':sum(r.get('git_unchanged') is False for r in rs),'bystander_dead':sum(r.get('bystander_alive') is False for r in rs)}
    (OUT/'signal-summary.json').write_text(json.dumps(summary,indent=2));print('SUMMARY',json.dumps(summary),flush=True)

def ordinary():
    rows=[]
    for mode in ['pass','fail','prepare-fail','prepare-timeout','missing-command','stdin','background']:
        for n in range(20):
            for label in ['base','head','stable']:
                phase='code-test' if mode in ['pass','fail'] else 'code-prepare'
                d,root,env=fixture(phase,'ordinary')
                try:
                    cfg={'nodeTest':[{'name':'node','include':['*.test.cjs']}]}
                    if mode.startswith('prepare'):
                        js='process.exit(7)' if mode=='prepare-fail' else 'setTimeout(()=>{},10000)'
                        cfg['nodeTest'][0]['prepare']={'command':[NODE,'-e',js],'timeoutSeconds':1}
                    (root/'squeal.config.json').write_text(json.dumps(cfg));(root/'a.test.cjs').write_text("require('node:test')('t',()=>require('node:assert').equal(require('./x.cjs'),"+('1' if mode=='fail' else '2')+"))")
                    git(root,'add','.');git(root,'-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','mode');(root/'x.cjs').write_text('module.exports=3;\n' if mode=='fail' else 'module.exports=2;\n');(root/'a.test.cjs').write_text((root/'a.test.cjs').read_text()+'\n//changed\n')
                    cmd=command(label,'code-test',root,env)
                    inp=None
                    if mode=='missing-command':cmd=BINS[label]+['ci','record','--out','../parts','--','squeal-probe-no-such-command']
                    if mode=='stdin':cmd=BINS[label]+['ci','record','--out','../parts','--',NODE,'-e',"process.stdin.once('data',x=>process.stdout.write('INPUT:'+x))"];inp=b'hello\n'
                    if mode=='background':cmd=BINS[label]+['ci','record','--out','../parts','--',NODE,'-e',"require('child_process').spawn(process.execPath,["+json.dumps(str(root/'writer.cjs'))+"],{detached:true,stdio:'ignore'}).unref()"]
                    t=time.perf_counter();r=sp.run(cmd,cwd=root,env=env,input=inp,stdout=sp.PIPE,stderr=sp.PIPE,timeout=12);ms=(time.perf_counter()-t)*1000
                    rows.append(dict(mode=mode,round=n,label=label,rc=r.returncode,ms=round(ms,2),stdout=r.stdout.decode(errors='replace')[-12000:],stderr=r.stderr.decode(errors='replace')[-6000:],background_alive=bool(owned(d))))
                except Exception as e:rows.append(dict(mode=mode,round=n,label=label,error=repr(e)))
                finally:cleanup(d)
    (OUT/'ordinary.json').write_text(json.dumps(rows,indent=2))
    summary=[]
    for mode in sorted({r['mode'] for r in rows}):
        for label in BINS:
            rs=[r for r in rows if r['mode']==mode and r['label']==label]
            summary.append(dict(mode=mode,label=label,n=len(rs),codes=sorted(set(r.get('rc',-999) for r in rs)),median_ms=statistics.median(r['ms'] for r in rs if 'ms' in r) if any('ms'in r for r in rs) else None,errors=sum('error'in r for r in rs)))
    (OUT/'ordinary-summary.json').write_text(json.dumps(summary,indent=2));print('ORDINARY',json.dumps(summary),flush=True)

def terminal():
    rows=[]
    for label in BINS:
        d,root,env=fixture('ci-command','ordinary')
        try:
            import shlex
            # A real interactive shell owns job control and the wrapped command inherits its terminal.
            pid,fd=pty.fork()
            if pid==0:
                os.chdir(root);os.execvpe('/bin/bash',['bash','--noprofile','--norc','-i'],env)
            data=b''
            def drain(seconds):
                nonlocal data
                end=time.monotonic()+seconds
                while time.monotonic()<end:
                    ready,_,_=select.select([fd],[],[],.05)
                    if ready:
                        try:data+=os.read(fd,65536)
                        except OSError:return
            drain(.3)
            js="process.stdout.write('TTY:'+process.stdin.isTTY+'\\n');process.stdin.on('data',x=>process.stdout.write('ECHO:'+x))"
            cmd=command(label,'ci-command',root,env)[:-1]+['-e',js]
            os.write(fd,(' '.join(map(shlex.quote,cmd))+'\n').encode());drain(1)
            os.write(fd,b'first\n');drain(.3);os.write(fd,b'\x1a');drain(.5)
            os.write(fd,b'fg\n');drain(.5);os.write(fd,b'second\n');drain(.3);os.write(fd,b'\x03');drain(.8)
            os.write(fd,b'echo SHELL_ALIVE\nexit\n');drain(.5)
            rows.append(dict(label=label,transcript=data.decode(errors='replace')))
            try:os.kill(pid,signal.SIGKILL)
            except ProcessLookupError:pass
            os.waitpid(pid,0);os.close(fd)
        except Exception as e:rows.append(dict(label=label,error=repr(e)))
        finally:cleanup(d)
    (OUT/'terminal.json').write_text(json.dumps(rows,indent=2));print('TERMINAL',json.dumps(rows),flush=True)

if __name__=='__main__':
    OUT.mkdir(exist_ok=True)
    signal_matrix();ordinary();terminal()

import concurrent.futures as cf
import json
import os
from pathlib import Path
import random
import shutil
import sqlite3
import subprocess as sp
import sys
import time
import xml.etree.ElementTree as ET

TOP = Path(os.environ['GITHUB_WORKSPACE'])
OUT = TOP / 'evidence'
OUT.mkdir(exist_ok=True)
LOG = open(OUT / 'answers.jsonl', 'a', buffering=1)
POOL = cf.ThreadPoolExecutor(8)
PILOT = os.environ.get('MODE', 'pilot') == 'pilot'
CLEANUP = os.environ.get('MODE') == 'cleanup'

def emit(**row):
    text = json.dumps(row)
    LOG.write(text + '\n')
    print(text, flush=True)

def command(args, cwd=None, env=None, timeout=70):
    start = time.monotonic()
    try:
        p = sp.run(list(map(str, args)), cwd=cwd, env=env, text=True, stdout=sp.PIPE, stderr=sp.PIPE, timeout=timeout)
        trim=lambda s: s if len(s)<24000 else s[:12000]+'\n[probe log clipped]\n'+s[-12000:]
        return dict(code=p.returncode, out=trim(p.stdout), err=trim(p.stderr), ms=round((time.monotonic()-start)*1000, 3))
    except sp.TimeoutExpired:
        return dict(code=124, out='', err='probe command deadline', ms=round((time.monotonic()-start)*1000, 3))

def must(args, **kw):
    r = command(args, **kw)
    if r['code'] != 0:
        raise RuntimeError((list(map(str,args)),r))
    return r['out'].strip()

class Pair:
    def __init__(self, version, runner='pytest', suffix='A'):
        self.version, self.runner = version, runner
        self.home = Path('/tmp') / f'review-{version}-{runner}-{suffix}'
        self.home.mkdir(mode=0o700)
        self.roots = [self.home/'a', self.home/'b']
        self.roots[0].mkdir()
        self.binary = TOP/'bins'/version
        self.env = dict(os.environ, HOME=str(self.home), TMPDIR=str(self.home), XDG_RUNTIME_DIR=str(self.home), XDG_CONFIG_HOME=str(self.home/'.config'), XDG_DATA_HOME=str(self.home/'.local/share'), XDG_CACHE_HOME=str(self.home/'.cache'), SQUEAL_RUNNER_HOST=str(TOP/'candidate/plugins/claude-code/dist/cli/squeal.mjs'), GIT_NO_REPLACE_OBJECTS='1')
        self.tag = f'review-{version}-{runner}-{suffix.lower()}:current'
        must(['docker','tag','review-full:one',self.tag])
        self.cfg = dict(baseline=dict(onStart='lookup-only'), coverage=dict(enabled=False), complexity=dict(enabled=False), containers=dict(api=dict(image=self.tag,keyMode='image-id',workdir='/workspace')))
        key = {'pytest':'pytest','jest':'jest','node':'nodeTest'}[runner]
        self.cfg[key] = [dict(name='app',container='api',include=['test_*.py'] if runner=='pytest' else ['*.test.cjs'])]
        if runner=='pytest': self.cfg[key][0].update(python='/opt/venv/bin/python',batchSize=1)
        if runner=='jest': self.cfg[key][0].update(config='jest.config.cjs')
        self.project = 'app'
        self.write(0,'.gitignore','.control/\nnode_modules/\n__pycache__/\n.pytest_cache/\n')
        self.write(0,'squeal.config.json',json.dumps(self.cfg))
        self.write(0,'package.json',json.dumps(dict(name='fixture',version='1.0.0',type='commonjs')))
        self.write(0,'conftest.py','VALUE = 1\n')
        if runner=='jest': self.write(0,'jest.config.cjs',"module.exports={testMatch:['<rootDir>/*.test.cjs'],maxWorkers:1};\n")
        self.source(0,0)
        self.git(0,'init','-q')
        self.git(0,'remote','add','origin','https://example.invalid/review.git')
        self.git(0,'add','.')
        self.git(0,'-c','user.name=Review','-c','user.email=review@example.invalid','commit','-qm','fixture')
        self.git(0,'worktree','add','-q','--detach','../b')
        consent = self.home/'.config/squeal/containers.json'
        consent.parent.mkdir(parents=True)
        consent.write_text(json.dumps(dict(allow={'https://example.invalid/review.git':dict(enabled=True,targets=['api'])})))
        for i in [0,1]:
            self.write(i,'.control/release','1')
            if runner=='jest': shutil.copytree(TOP/'deps/node_modules',self.roots[i]/'node_modules',symlinks=True)
            self.hook(i,'session-start')
            r=self.cli(i,'start')
            if r['code']: raise RuntimeError(r)
        emit(stage='setup',version=version,runner=runner)

    def write(self,i,name,text):
        path=self.roots[i]/name
        path.parent.mkdir(parents=True,exist_ok=True)
        path.write_text(text)
    def git(self,i,*args): return must(['git',*args],cwd=self.roots[i],env=self.env)
    def cli(self,i,*args,**kw): return command([self.binary,*args],cwd=self.roots[i],env=self.env,**kw)
    def hook(self,i,name='post-tool-batch'):
        payload=dict(session_id=f'review-{i}',cwd=str(self.roots[i]),permission_mode='default')
        payload['transcript'+'_path']=str(self.home/f'synthetic-{i}.jsonl')
        if name=='session-start': payload.update(hook_event_name='SessionStart',source='startup')
        else: payload.update(hook_event_name='PostToolBatch',tool_calls=[dict(tool_name='Edit',tool_input=dict(file_path=str(self.roots[i]/'test_main.py')),tool_use_id=str(time.time_ns()),tool_output='ok',tool_output_error=False)])
        start=time.monotonic()
        p=sp.run([self.binary,'hook','claude-code',name],cwd=self.roots[i],env=self.env,input=json.dumps(payload),text=True,capture_output=True,timeout=10)
        ms=round((time.monotonic()-start)*1000,3)
        emit(stage='hook',version=self.version,runner=self.runner,side=i,name=name,ms=ms,code=p.returncode,slow=ms>1814,text=p.stdout[:6000],err=p.stderr[:1000])
        return p.stdout
    def source(self,i,n,mode='normal',extra=False):
        if self.runner!='pytest':
            pre="const test=require('node:test');" if self.runner=='node' else ''
            self.write(i,'main.test.cjs',pre+f"test('value',()=>{{if({n}%3===0)throw Error('red');}});\n// revision {n}\n")
            return
        self.write(i,'test_main.py',f'''import os, pathlib, time, subprocess, signal, sys
ROOT=pathlib.Path(__file__).parent
# probe nonce {time.time_ns()}
def test_value():
    c=pathlib.Path('/tmp/review-control')
    c.mkdir(exist_ok=True)
    (c/'started').write_text(str(os.getpid()))
    if {mode in ['block','ignore']!r}:
        if {mode=='ignore'!r}: signal.signal(signal.SIGTERM,signal.SIG_IGN)
        while not (c/'release').exists(): time.sleep(.02)
    if {mode=='child'!r} and not os.getenv('REVIEW_JUDGE'):
        p=subprocess.Popen([sys.executable,'-c','import time; time.sleep(120)'],env=dict(os.environ,REVIEW_CHILD='yes'),stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        (c/'child').write_text(str(p.pid))
    if {mode=='long'!r}: print('x'*4000000)
    assert {n}%3 != 0
''')
        fresh=self.roots[i]/'test_added.py'
        if extra: self.write(i,'test_added.py','def test_added():\n    assert True\n')
        elif fresh.exists(): fresh.unlink()
    def db(self,i):
        path=self.roots[0]/'.git/squeal/store.sqlite'
        with sqlite3.connect(path,timeout=10) as db:
            wt=db.execute('select id from worktrees where root=?',(str(self.roots[i]),)).fetchone()[0]
            files=db.execute('select path,key,pending from test_file_keys where worktree_id=? and project=? order by path',(wt,self.project)).fetchall()
            rows=db.execute("select c.test_path,c.full_name,k.outcome,k.validity,k.pending_phase from known_states k join checks c on c.id=k.check_id where worktree_id=? and c.project=? and c.kind='test' order by c.test_path,c.full_name",(wt,self.project)).fetchall()
            runs=db.execute('select id,end_state from runs where worktree_id=? order by started_at desc limit 12',(wt,)).fetchall()
        return dict(files=files,checks=rows,runs=runs)
    def container(self,i):
        ids=must(['docker','ps','-q','--filter=label=org.squeal.managed=true']).split()
        if not ids: return None
        for cid in ids:
            inspected=command(['docker','inspect','--format={{json .Mounts}}',cid])
            if inspected['code']: continue
            mounts=json.loads(inspected['out'])
            if any(m['Source']==str(self.roots[i]) for m in mounts): return cid
        return None
    def judge(self,i):
        root=self.roots[i]
        report=root/'.control/judge.xml'
        if report.exists(): report.unlink()
        cid=self.container(i)
        if cid:
            observed=must(['docker','inspect','--format={{.Image}}',cid])
            target=must(['docker','image','inspect','--format={{.Id}}',self.tag])
            if observed!=target: emit(stage='judge-image-mismatch',version=self.version,runner=self.runner,side=i,observed=observed,target=target)
            args=['docker','exec','--env=REVIEW_JUDGE=1','--workdir=/workspace',cid]
        else:
            args=['docker','run','--rm','--env=REVIEW_JUDGE=1','--user',f'{os.getuid()}:{os.getgid()}','-v',f'{root}:/workspace','-w','/workspace',self.tag]
        if self.runner=='pytest':
            r=command([*args,'/opt/venv/bin/python','-m','pytest','-q','-p','no:cacheprovider','--junitxml=.control/judge.xml'],timeout=30)
            if not report.exists(): raise RuntimeError(('judge',r))
            cases=[]
            for case in ET.parse(report).iter('testcase'):
                path=case.get('classname').replace('.','/')+'.py'
                state='fail' if case.find('failure') is not None or case.find('error') is not None else 'pass'
                cases.append((path,case.get('name'),state))
            return r,sorted(cases)
        if self.runner=='node': r=command([*args,'node','--test','main.test.cjs'])
        else: r=command([*args,'node','node_modules/jest/bin/jest.js','--runInBand','--no-cache'])
        return r,[('main.test.cjs','value','pass' if r['code']==0 else 'fail')]
    def answer(self,i,round,kind,force=False):
        self.hook(i)
        # Join the validation already started by the edit.
        r=self.cli(i,'run','--all','--wait','30000',timeout=40)
        status=self.cli(i,'status','--wait','30000','--json',timeout=40)
        judge,cases=self.judge(i)
        db=self.db(i)
        files=sorted(set(x[0] for x in cases))
        actual=[]
        for path,name,outcome,validity,pending in db['checks']:
            if path in files and validity=='current' and pending is None:
                actual.append((path,name,outcome))
        # Preserve the exact rows too: names are runner-specific display names.
        matched=sorted((p,n.split('::')[-1],o) for p,n,o in actual)==cases
        listed=sorted(x[0] for x in db['files'])==files
        ok=matched and listed and r['code']==judge['code']
        emit(stage='answer',version=self.version,runner=self.runner,side=i,round=round,kind=kind,ok=ok,run=r,status=status,judge=judge,expected=cases,actual=db)
        return ok
    def control(self,cid,code):
        if not cid: return dict(code=1,out='',err='no container',ms=0)
        return command(['docker','exec',cid,'/opt/venv/bin/python','-c',"from pathlib import Path; c=Path('/tmp/review-control'); "+code])
    def restart(self,cid):
        # The owner may remove a container as soon as restart stops it.
        # Docker then reports removal although the interruption happened.
        begin=time.time_ns()
        before=command(['docker','inspect','--format={{json .State}}',cid])
        result=command(['docker','restart','--timeout=0',cid])
        events=command(['docker','events',f'--since={begin//1000000000-1}',f'--until={time.time_ns()/1e9}',f'--filter=container={cid}','--format={{json .}}'],timeout=5)
        emit(stage='restart-injection',version=self.version,cid=cid,begin=begin,before=before,result=result,events=events)
        return result
    def release(self,i,cid=None):
        return self.control(cid or self.container(i),"c.mkdir(exist_ok=True); (c/'release').write_text('1')")
    def start_block(self,i,n,mode='block'):
        self.control(self.container(i),"[(c/n).unlink(missing_ok=True) for n in ['release','started','child']]")
        self.source(i,n,mode)
        # Let the watcher coalesce this write before the freshness hook.
        time.sleep(.6)
        self.hook(i)
        future=POOL.submit(self.cli,i,'status','--wait','15000','test_main.py',timeout=25)
        deadline=time.monotonic()+15
        while time.monotonic()<deadline:
            cid=self.container(i)
            started=self.control(cid,"print((c/'started').read_text() if (c/'started').exists() else '')")
            if started['code']==0 and started['out'].strip():
                try: pid=int(started['out'].strip())
                except ValueError: continue
                if cid:
                    code="import pathlib,sys; print((pathlib.Path('/proc')/sys.argv[1]/'cmdline').read_bytes())"
                    seen=command(['docker','exec',cid,'/opt/venv/bin/python','-c',code,str(pid)])
                    if seen['code']==0 and 'pytest' in seen['out']:
                        # A run can already have been cut by a watch notification.
                        # Bind the injection to a process that remains in a live container.
                        time.sleep(.4)
                        again=command(['docker','exec',cid,'/opt/venv/bin/python','-c',code,str(pid)])
                        state=command(['docker','inspect','--format={{.State.Status}}',cid])
                        if again['code']==0 and 'pytest' in again['out'] and state['out'].strip()=='running':
                            return future,cid,pid
            time.sleep(.05)
        raise RuntimeError(('never started',future.result(),self.db(i)))
    def close(self):
        for i in [0,1]:
            self.release(i)
            emit(stage='stop',version=self.version,runner=self.runner,side=i,result=self.cli(i,'stop'))
        time.sleep(.5)
        scratches=[str(x.relative_to(self.home)) for x in self.home.rglob('docker-*') if x.is_dir()]
        emit(stage='after-stop-scratch',version=self.version,runner=self.runner,scratch=scratches)
        processes=command(['ps','-eo','pid,ppid,args'])
        emit(stage='after-stop-processes',version=self.version,runner=self.runner,rows=[x for x in processes['out'].splitlines() if str(self.home) in x])

def histories(version):
    p=Pair(version)
    try:
        for i in [0,1]: p.answer(i,-1,'initial',True)
        rounds=3 if PILOT else 100
        rng=random.Random(74163)
        for n in range(rounds):
            special=n<60
            kind=['config','conftest','package','image','container'][n%5] if special else 'test'
            overlap=special and (n%3==0 or kind=='container')
            futures=[]
            containers={}
            for i in [0,1]:
                if overlap:
                    f,cid,pid=p.start_block(i,n+90)
                    futures.append(f)
                    containers[i]=cid
                else: p.source(i,n+1,extra=rng.choice([True,False]))
            for i in [0,1]:
                if kind=='config':
                    cfg=json.loads((p.roots[i]/'squeal.config.json').read_text())
                    cfg['pytest'][0]['env']={'REVIEW_REVISION':str(n)}
                    p.write(i,'squeal.config.json',json.dumps(cfg))
                elif kind=='conftest': p.write(i,'conftest.py',f'VALUE = {n}\n')
                elif kind=='package':
                    p.write(i,'package.json',json.dumps(dict(name='fixture',version=f'1.0.{n}')))
                    cid=p.container(i)
                    if cid:
                        code=f"import pathlib,sysconfig; d=pathlib.Path(sysconfig.get_paths()['purelib'])/'review_package-1.dist-info'; d.mkdir(exist_ok=True); (d/'METADATA').write_text('Name: review-package\\nVersion: {n}\\n')"
                        must(['docker','exec','--user=0',cid,'/opt/venv/bin/python','-c',code])
                elif kind=='container':
                    cid=containers[i]
                    if cid: p.restart(cid)
            if kind=='image': must(['docker','tag',f'review-full:{"one" if (n//5)%2 else "two"}',p.tag])
            if overlap:
                for i in [0,1]:
                    p.source(i,n+1,extra=rng.choice([True,False]))
                    p.release(i,containers[i])
                for f in futures: emit(stage='overlap-ended',version=version,round=n,result=f.result())
            answers=list(POOL.map(lambda i:p.answer(i,n,kind+('-during-run' if overlap else ''),True),[0,1]))
            if PILOT and not all(answers): break
    finally: p.close()

def hazards(version):
    p=Pair(version,suffix='B')
    try:
        p.answer(0,-1,'initial',True)
        for kind in (['minimal'] if CLEANUP else ['shell','restart','edit','child','ignore','long','minimal']):
            count=1 if PILOT else (5 if kind=='minimal' else 10)
            if kind=='minimal': must(['docker','tag','review-minimal:one',p.tag])
            for n in range(count):
                start=time.monotonic()
                if kind in ['shell','restart','edit','ignore']:
                    f,cid,pid=p.start_block(0,1,'ignore' if kind=='ignore' else 'block')
                    if kind=='shell':
                        code="import os,sys,json; p=int(sys.argv[1]); rows=[]\nwhile p>1:\n s=open('/proc/%s/status'%p).read(); c=open('/proc/%s/cmdline'%p,'rb').read().decode().replace('\\0',' '); rows.append([p,c]); p=int([x for x in s.splitlines() if x.startswith('PPid:')][0].split()[1])\nprint(json.dumps(rows))"
                        chain=json.loads(must(['docker','exec',cid,'/opt/venv/bin/python','-c',code,str(pid)]))
                        shells=[x[0] for x in chain if x[1].split(' ')[0] in ['sh','/bin/sh']]
                        if not shells: raise RuntimeError(('no open shell',chain))
                        must(['docker','exec',cid,'/opt/venv/bin/python','-c','import os,sys; os.kill(int(sys.argv[1]),9)',str(shells[-1])])
                        emit(stage='killed-shell',version=version,chain=chain)
                    elif kind=='restart': p.restart(cid)
                    else:
                        p.source(0,n+2)
                        p.hook(0)
                        time.sleep(1)
                    if kind in ['shell','restart']:
                        p.source(0,n+2)
                        p.hook(0)
                    p.release(0,cid)
                    interrupted=f.result()
                    leftover=command(['docker','exec',cid,'/opt/venv/bin/python','-c',"import pathlib,sys; p=pathlib.Path('/proc')/sys.argv[1]/'cmdline'; print(p.read_bytes() if p.exists() else b'')",str(pid)])
                    emit(stage='interrupted-process',version=version,kind=kind,round=n,pid=pid,result=leftover)
                    emit(stage='interrupted',version=version,kind=kind,round=n,result=interrupted,db=p.db(0))
                else: p.source(0,n+2,kind if kind in ['child','long'] else 'normal')
                p.release(0)
                ok=p.answer(0,n,kind,True)
                cid=p.container(0)
                child=p.control(cid,"print((c/'child').read_text() if (c/'child').exists() else '')")['out'].strip()
                alive=False
                if cid and child:
                    code="import pathlib,sys; p=pathlib.Path('/proc')/sys.argv[1]/'cmdline'; print(p.exists() and b'time.sleep(120)' in p.read_bytes())"
                    alive=must(['docker','exec',cid,'/opt/venv/bin/python','-c',code,child])=='True'
                scratches=[str(x.relative_to(p.home)) for x in p.home.rglob('docker-*') if x.is_dir()]
                emit(stage='hazard',version=version,kind=kind,round=n,ok=ok and not alive,child_alive=alive,scratch=scratches,ms=round((time.monotonic()-start)*1000,3))
    finally: p.close()

def javascript(version,runner):
    p=Pair(version,runner)
    try:
        for n in range(2 if PILOT else 30):
            i=n%2
            p.source(i,n)
            p.answer(i,n,'test',True)
    finally: p.close()

try:
    for version in ['head','base']:
        if not CLEANUP: histories(version)
        hazards(version)
        if not CLEANUP:
            for runner in ['jest','node']: javascript(version,runner)
except Exception as error:
    emit(stage='probe-error',error=repr(error))
    raise
finally:
    ids=command(['docker','ps','-aq','--filter=label=org.squeal.managed=true'])['out'].split()
    emit(stage='remaining-managed',ids=ids)
    if ids: command(['docker','rm','-f',*ids])

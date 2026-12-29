import os, sys, json, time, random, tempfile, subprocess, pathlib, threading, traceback

BASE = pathlib.Path(os.environ['GITHUB_WORKSPACE'])
MODE = os.environ.get('PROBE_MODE', 'candidate')
BIN = [str(BASE / 'review-bin' / MODE / 'squeal')] if MODE != 'stable' else ['node', str(pathlib.Path(os.environ['RUNNER_TEMP']) / 'stable/plugins/claude-code/dist/cli/squeal.mjs')]
rows = []

def emit(**v):
    rows.append(v)
    print(json.dumps(v, separators=(',', ':')), flush=True)

class Repo:
    def __init__(self, checks=None, backlog=False, remote=False):
        self.tmp = tempfile.TemporaryDirectory(prefix='wait-review-')
        self.home = pathlib.Path(self.tmp.name)
        self.root = self.home / 'repo'
        self.root.mkdir()
        self.env = {'HOME':str(self.home),'PATH':os.environ['PATH'],'TMPDIR':str(self.home), 'XDG_RUNTIME_DIR':str(self.home), 'SQUEAL_RUNNER_HOST':str(BASE / 'plugins/claude-code/dist/cli/squeal.mjs')}
        self.git('init','-q')
        self.config = {'nodeTest':[{'name':'app','include':['**/*.test.mjs']}], 'coverage':{'enabled':False}, 'baseline':{'onStart':'lookup-only'}}
        if checks: self.config['checks'] = checks
        self.write('squeal.config.json', json.dumps(self.config))
        self.write('package.json', '{"type":"module"}')
        (self.root/'node_modules').mkdir()
        for i in range(3):
            self.write(f'lib{i}.mjs', f'export const v={i};')
            self.test(f'x{i}.test.mjs', i, 'initial')
        if backlog: self.write('back.test.mjs',"import test from 'node:test';import {existsSync} from 'node:fs';test('back',async()=>{while(!existsSync('../back-release'))await new Promise(r=>setTimeout(r,20));});")
        self.git('add','.')
        self.git('-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture')
        if remote:
            conf=self.home/'.config/squeal';conf.mkdir(parents=True)
            (conf/'pools.json').write_text(json.dumps({'repositories':{str(self.root):{'target':'fake','start':'on-demand','runners':['node-test'],'lanes':'all','planning':'local','whenLost':'not-run','diskCheck':{'enabled':False}}}}))
            bindir=self.home/'bin';bindir.mkdir()
            ssh=bindir/'ssh';ssh.write_text('#!/bin/sh\nset -eu\nfor cmd; do :; done\nHOME="$HOME/there"\nexport HOME\nmkdir -p "$HOME"\ncd "$HOME"\nexec sh -c "$cmd"\n');ssh.chmod(0o700)
            self.env['PATH']=str(bindir)+':'+self.env['PATH']
        self.cli('start', timeout=30)
        c,v,t,e = self.status('--wait=20000','x0.test.mjs','x1.test.mjs','x2.test.mjs')
        if not v.get('available') or v.get('testFileCounts',{}).get('current') != 3:
            raise RuntimeError(f'primer {c} {v} {e}')
        for s in ['a','b']: self.hook(s)
    def git(self,*a):
        return subprocess.run(['git',*a],cwd=self.root,env=self.env,capture_output=True,check=True)
    def write(self,p,text):
        (self.root/p).write_text(text)
    def test(self,p,i,nonce,blocked=False):
        gate = "while(!existsSync('../release')) await new Promise(r=>setTimeout(r,10));" if blocked else ''
        self.write(p, f"import test from 'node:test';import {{existsSync,writeFileSync}} from 'node:fs';import {{v}} from './lib{i}.mjs';test('t',async()=>{{writeFileSync('../entered','');{gate}if(v<0)throw Error('negative');}});//{nonce}\n")
    def cli(self,*a,session=None,timeout=30,payload=None):
        env = self.env.copy()
        if session: env['CLAUDE_CODE_SESSION_ID'] = session
        return subprocess.run([*BIN,*a],cwd=self.root,env=env,input=payload,text=True,capture_output=True,timeout=timeout)
    def status(self,*a,session=None):
        t = time.monotonic()
        p = self.cli('status','--json',*a,session=session)
        try: v = json.loads(p.stdout)
        except Exception: v = {'invalid':p.stdout}
        return p.returncode,v,round((time.monotonic()-t)*1000),p.stderr
    def hook(self,s,harness='claude-code'):
        # The event is synthesized by this probe, never a saved session log.
        payload = json.dumps(dict(session_id=s,cwd=str(self.root),hook_event_name='SessionStart',source='startup'))
        return self.cli('hook',harness,'session-start',payload=payload)
    def release(self): (self.home/'release').touch()
    def gate(self):
        for p in ['release','entered']:
            (self.home/p).unlink(missing_ok=True)
    def cold(self, paths):
        paths = [p for p in paths if (self.root/p).exists()]
        if not paths: return 0
        return subprocess.run(['node','--test',*paths],cwd=self.root,env=self.env,capture_output=True,timeout=10).returncode
    def close(self):
        self.release()
        try: self.cli('stop',timeout=15)
        except Exception: pass
        self.tmp.cleanup()

def record(name,r,args=('--wait=450',),session='a',**extra):
    c,v,ms,e = r.status(*args,session=session)
    emit(kind='case',mode=MODE,name=name,code=c,ms=ms,wait=v.get('wait'),counts=v.get('testFileCounts'),phases=v.get('testFilesByPhase'),revision=v.get('revision'),failures=len(v.get('knownFailures',[])),**extra)
    return c,v,ms,e

def edge_cases():
    for case in ['held','request-only','no-session','codex','antigravity','restart-before','restart-during','refused','unsaved','same-bytes','during-wait','lockfile','delete','rename','remote-asleep','group-order']:
        r=None
        try:
            checks = [{'name':'manual','runner':'nodeTest','tests':['**/*.test.mjs'],'at':'manual'}] if case=='request-only' else None
            r=Repo(checks,remote=case=='remote-asleep')
            if case=='remote-asleep':
                until=time.monotonic()+15
                while r.status()[1].get('pendingRetries') and time.monotonic()<until:time.sleep(.03)
                r.cli('stop');r.cli('start');record(case,r,args=('--wait=2000',));continue
            if case=='group-order':
                r.config['checks']=[{'name':'zeta','runner':'nodeTest','tests':['x0.test.mjs'],'at':'manual'},{'name':'alpha','runner':'nodeTest','tests':['x1.test.mjs'],'at':'manual'}]
                r.write('squeal.config.json',json.dumps(r.config))
                r.write('lib0.mjs','export const v=700;');r.write('lib1.mjs','export const v=701;')
                record(case,r,args=('--wait=2000',));continue
            r.gate(); r.test('x0.test.mjs',0,case,True)
            # First make the edit pending without opening an edit-wait window.
            r.status('--wait=150','x0.test.mjs')
            if case=='held':
                # hold runs its command while the wait is observed.
                thread=threading.Thread(target=lambda:r.cli('hold','--','sh','-c','sleep 2'))
                thread.start(); time.sleep(.2)
            if case=='no-session': record(case,r,session=None)
            elif case in ['codex','antigravity']:
                r.env['CODEX_SESSION_ID' if case=='codex' else 'ANTIGRAVITY_CONVERSATION_ID']='a'
                record(case,r,session=None)
            elif case=='restart-before':
                r.cli('stop'); r.cli('start'); record(case,r)
            elif case=='restart-during':
                def restart():
                    time.sleep(.15); r.cli('stop'); r.cli('start')
                thread=threading.Thread(target=restart);thread.start();record(case,r,args=('--wait=1500',));thread.join()
            elif case=='same-bytes':
                data=(r.root/'x0.test.mjs').read_text();r.write('x0.test.mjs',data+'//extra');r.write('x0.test.mjs',data);record(case,r)
            elif case=='during-wait':
                def edit():
                    time.sleep(.12);r.test('x1.test.mjs',1,'during',True)
                thread=threading.Thread(target=edit);thread.start();record(case,r);thread.join()
            elif case=='delete':
                (r.root/'lib0.mjs').unlink();record(case,r)
            elif case=='rename':
                (r.root/'lib0.mjs').rename(r.root/'renamed.mjs');record(case,r)
            elif case=='lockfile':
                r.write('pnpm-lock.yaml','lockfileVersion: "9.0"\n');record(case,r)
            elif case=='unsaved':
                r.release();r.write('x0.test.mjs',"import test from 'node:test';import fs from 'node:fs';test('x',()=>{fs.readdirSync('.git')});");record(case,r,args=('--wait=2500',))
            elif case=='refused':
                r.release();r.write('x0.test.mjs',"import test from 'node:test';import fs from 'node:fs';test('x',()=>{const p='package.json',was=fs.readFileSync(p);fs.writeFileSync('left',String(Math.random()));fs.renameSync('left',p);fs.readFileSync(p);fs.writeFileSync('left',was);fs.renameSync('left',p)});");record(case,r,args=('--wait=4000',))
            else: record(case,r)
            if case=='held': thread.join()
        except Exception as e: emit(kind='error',mode=MODE,name=case,error=str(e))
        finally:
            if r: r.close()

def random_series():
    r=Repo(backlog=True); rng=random.Random(1132)
    try:
        # A requested baseline backlog must not become one of the edit's moves.
        r.status('--wait=100','back.test.mjs')
        for n in range(300):
            session=rng.choice(['a','b']); i=rng.randrange(3); action=rng.choice(['source','test','new','delete','rename','same','during','config'])
            fail=rng.randrange(4)==0; blocked=rng.randrange(5)==0
            r.gate()
            paths=[f'x{i}.test.mjs']
            if action=='source':
                r.write(f'lib{i}.mjs',f'export const v={-1 if fail else n+1};')
                r.test(paths[0],i,f'n{n}',blocked)
            elif action=='same':
                p=r.root/f'lib{i}.mjs';data=p.read_text();p.write_text(data+'//temporary');p.write_text(data)
                r.test(paths[0],i,f'n{n}',blocked)
            elif action=='new':
                paths=[f'new{n}.test.mjs'];r.test(paths[0],i,f'n{n}',blocked)
            elif action=='delete':
                # Missing source reaches the file-load failure of its importer.
                (r.root/f'lib{i}.mjs').unlink(missing_ok=True)
            elif action=='rename':
                paths=[f'moved{n}.test.mjs'];(r.root/f'x{i}.test.mjs').rename(r.root/paths[0])
            elif action=='config':
                r.config['inputs']=['extra.txt'];r.write('extra.txt',str(n));r.write('squeal.config.json',json.dumps(r.config))
                paths=[p.name for p in r.root.glob('*.test.mjs') if p.name!='back.test.mjs']
                r.test(f'x{i}.test.mjs',i,f'n{n}',blocked)
            else: r.test(paths[0],i,f'n{n}',blocked)
            if action=='during':
                def during():
                    time.sleep(.1);r.write(f'lib{i}.mjs',f'export const v={-1 if fail else n+1};')
                th=threading.Thread(target=during);th.start()
            c,v,ms,e=r.status('--wait=450',session=session)
            unfinished=blocked and action not in ['delete','rename'] and not (r.home/'release').exists() and any((r.root/p).exists() for p in paths)
            r.release()
            if action=='during':th.join()
            oracle=r.cold(paths)
            emit(kind='random',mode=MODE,n=n,session=session,action=action,blocked=blocked,unfinished=unfinished,cold=oracle,code=c,ms=ms,wait=v.get('wait'),counts=v.get('testFileCounts'),failures=len(v.get('knownFailures',[])))
            # Drain this step before the next, without another wait's attribution.
            for p in r.root.glob('new*.test.mjs'):p.unlink()
            for p in r.root.glob('moved*.test.mjs'):p.unlink()
            r.write(f'lib{i}.mjs',f'export const v={n+1000};')
            r.test(f'x{i}.test.mjs',i,f'reset{n}')
            r.status('--wait=2000',f'x{i}.test.mjs')
            if n%25==24:
                for s in ['a','b']:r.hook(s)
    finally:
        (r.home/'back-release').touch();r.close()

try:
    if os.environ.get('PROBE_PART','none') in ['all','edge']: edge_cases()
    if os.environ.get('PROBE_PART','none') in ['all','random']: random_series()
except Exception as e:
    emit(kind='fatal',mode=MODE,error=str(e),trace=traceback.format_exc())
    sys.exit(1)

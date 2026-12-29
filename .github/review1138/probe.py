import argparse, concurrent.futures, json, os, pathlib, random, shutil, signal, subprocess, tempfile, time, traceback

P = argparse.ArgumentParser()
P.add_argument('--bin', required=True)
P.add_argument('--version', required=True)
P.add_argument('--start', type=int, default=0)
P.add_argument('--count', type=int, default=1)
P.add_argument('--cases', action='store_true')
A = P.parse_args()
CLI = json.loads(A.bin)
NODE = shutil.which('node')

def emit(**v):
    print(json.dumps(dict(version=A.version, **v), sort_keys=True), flush=True)

class Series:
    def __init__(self, seed):
        self.seed = seed
        self.rng = random.Random(seed)
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix='r1138-')).resolve()
        self.roots = [self.tmp / 'repo']
        self.roots[0].mkdir()
        self.env = dict(PATH=os.environ['PATH'], HOME=str(self.tmp), TMPDIR=str(self.tmp), XDG_RUNTIME_DIR=str(self.tmp), GIT_CONFIG_NOSYSTEM='1', GIT_NO_REPLACE_OBJECTS='1')
        self.procs, self.logs = [], []
        self.trace = []
        self.git('init', '-q')
        self.git('branch', '-M', 'ours')
        root = self.roots[0]
        (root/'node_modules').mkdir()
        (root/'.gitignore').write_text('node_modules/\n')
        (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}], 'coverage':{'enabled':False}}))
        (root/'lib.mjs').write_text('export const x = 1; // base\n')
        (root/'a').write_text('base\n')
        (root/'x.test.mjs').write_text("import test from 'node:test';import assert from 'node:assert/strict';import {x} from './lib.mjs';test('x',()=>assert.equal(x,1));\n")
        (root/'y.test.mjs').write_text("import test from 'node:test';test('y',()=>{});\n")
        self.commit('base')
        self.git('checkout', '-qb', 'side')
        (root/'lib.mjs').write_text('export const x = 1; // side\n')
        (root/'a').write_text('side\n')
        self.commit('side')
        self.git('checkout', '-q', 'ours')
        (root/'lib.mjs').write_text('export const x = 1; // ours\n')
        (root/'a').write_text('ours\n')
        self.commit('ours')

    def call(self, cmd, i=0, timeout=30, input=None):
        if cmd[:len(CLI)+2]==CLI+['hook','claude-code']:
            name=cmd[len(CLI)+2]
            if input:
                payload=json.loads(input)
                if name=='post-tool-batch':
                    payload['hook_event_name']='PostToolBatch'
                    payload.setdefault('tool_calls',[dict(tool_name='Read',tool_input={'file_path':str(self.roots[i]/'x.test.mjs')},tool_use_id='read',tool_output='',tool_output_error=False)])
                input=json.dumps(payload)
            if A.version=='stable':
                cmd=[CLI[0],str(pathlib.Path(CLI[-1]).parent.parent/(name+'.mjs'))]+cmd[len(CLI)+3:]
        p = subprocess.run(cmd, cwd=self.roots[i], env=self.env, input=input, text=True, capture_output=True, timeout=timeout)
        return p

    def git(self, *args, i=0, code=0):
        p = self.call(['git','-c','user.name=Review','-c','user.email=review@example.org',*args],i)
        assert p.returncode == code, ('git',args,p.returncode,p.stdout,p.stderr)
        self.trace.append(['git',i,*args])
        return p.stdout.strip()

    def commit(self, msg, i=0):
        self.git('add','.',i=i)
        self.git('commit','-qm',msg,i=i)

    def run(self, *args, i=0, timeout=30):
        p = self.call(CLI+list(args),i,timeout)
        self.trace.append(['cli',i,list(args),p.returncode])
        return p

    def status(self, *args, i=0):
        p = self.run('status','--json',*args,i=i)
        try:
            v = json.loads(p.stdout)
        except Exception:
            raise AssertionError(('status JSON',p.returncode,p.stdout,p.stderr))
        return p,v

    def start(self, i=0):
        log = open(self.tmp / ('daemon-%d.log'%len(self.logs)),'w+')
        self.logs.append(log)
        p = subprocess.Popen(CLI+['daemon',str(self.roots[i])],cwd=self.roots[i], env=self.env,stdout=log,stderr=log,start_new_session=True)
        self.procs.append(p)
        deadline = time.monotonic()+15
        while time.monotonic()<deadline:
            _,v = self.status(i=i)
            if v.get('daemon',{}).get('state')=='alive': return
            time.sleep(.05)
        raise AssertionError(('daemon not alive',v))

    def kill(self):
        for p in self.procs:
            if p.poll() is None:
                os.killpg(p.pid,signal.SIGKILL)
                p.wait()
        self.procs=[]
        self.trace.append(['kill'])

    def hold(self, i=0, count=2):
        deadline=time.monotonic()+7
        while True:
            p,v=self.status(i=i)
            hs=v.get('holds') or []
            if hs and hs[0].get('cause')=='merge' and hs[0].get('pathCount')==count: return v
            if time.monotonic()>deadline: return v
            time.sleep(.12)

    def conflict(self, kind, i=0):
        if kind=='stash':
            self.git('checkout','-q','--detach','side',i=i)
            (self.roots[i]/'lib.mjs').write_text('export const x = 1; // stash\n')
            (self.roots[i]/'a').write_text('stash\n')
            self.git('stash','push','-qm','review',i=i)
            self.git('checkout','-q','--detach','ours',i=i)
            self.git('stash','pop',i=i,code=1)
        else:
            self.git(*({'merge':['merge','side'], 'rebase':['rebase','side'], 'cherry-pick':['cherry-pick','side']}[kind]),i=i,code=1)
        assert self.git('ls-files','-u',i=i), 'no actual conflict'

    def resolve(self, kind, method, i=0, expected=1):
        root=self.roots[i]
        if method=='abort':
            if kind=='stash': self.git('reset','--hard','ours',i=i)
            else: self.git(kind,'--abort',i=i)
            # A changed final value makes an obsolete pass detectable.
            (root/'lib.mjs').write_text('export const x = %d; // after abort %d\n'%(expected,self.seed))
        elif method=='reset':
            self.git('reset','--hard','ours',i=i)
            (root/'lib.mjs').write_text('export const x = %d; // reset %d\n'%(expected,self.seed))
        else:
            (root/'lib.mjs').write_text('export const x = %d; // resolved %d\n'%(expected,self.seed))
            self.git('add','lib.mjs',i=i)
            if method=='rm': self.git('rm','-f','a',i=i)
            else: self.git('add','a',i=i)
            if method=='commit': self.git('commit','-qm','resolve',i=i)
        assert not self.git('ls-files','-u',i=i)

    def settle(self, i=0):
        p,v=self.status('--wait=15000','x.test.mjs','y.test.mjs',i=i)
        plain=self.call([NODE,'--test','x.test.mjs','y.test.mjs'],i)
        selected=v.get('selection') or v.get('wait') or {}
        result=selected.get('result')
        want='pass' if plain.returncode==0 else 'fail'
        good=not v.get('holds') and result==want and p.returncode==(0 if want=='pass' else 1)
        return dict(ok=good,cli_code=p.returncode,plain_code=plain.returncode,want=want,selection=selected,holds=v.get('holds'),counts=v.get('testFileCounts'),revision=v.get('revision'))

    def close(self):
        for i in range(len(self.roots)):
            try: self.run('stop',i=i,timeout=8)
            except Exception: pass
        self.kill()
        for log in self.logs: log.close()
        shutil.rmtree(self.tmp,ignore_errors=True)

def series(seed, forced=None):
    s=None
    row=dict(seed=seed,case=forced or 'random')
    try:
        s=Series(seed)
        rng=s.rng
        n=1+rng.randrange(3) if forced is None else (2 if forced=='sibling' else 1)
        for i in range(1,n):
            root=s.tmp/('wt%d'%i)
            s.git('worktree','add','--detach','-q',str(root),'ours')
            s.roots.append(root)
            (root/'node_modules').mkdir()
        for i in range(n):
            s.start(i)
            p,v=s.status('--wait=15000','x.test.mjs','y.test.mjs',i=i)
            assert p.returncode==0, ('baseline',p.stdout,p.stderr)
        cases=[]
        for i in range(n):
            kind = forced if forced in ['merge','rebase','cherry-pick','stash'] else rng.choice(['merge','rebase','cherry-pick','stash'])
            s.conflict(kind,i)
            held=s.hold(i)
            count=(held.get('holds') or [{}])[0].get('pathCount')
            if forced=='ours':
                s.git('checkout','--ours','lib.mjs','a',i=i)
                still=s.hold(i)
                assert s.git('ls-files','-u',i=i)
            if forced=='lock':
                lock=pathlib.Path(s.git('rev-parse','--git-path','index.lock',i=i))
                if not lock.is_absolute():lock=s.roots[i]/lock
                lock.write_text('left by interrupted git\n')
                s.git('add','a',i=i,code=128)
                time.sleep(1.2)
                lock.unlink()
            # Every series changes an unrelated test while held.
            with (s.roots[i]/'y.test.mjs').open('a') as f:f.write('// changed while held %d\n'%seed)
            # Partial solution and an interval with only one unresolved entry.
            if rng.randrange(2):
                s.git('add','a',i=i)
                partial=s.hold(i,count=1)
            else:partial={}
            timed=None
            if forced in ['wait','run','retry','session','later-session']:
                began=time.monotonic()
                p,w=s.status('--wait=5000','x.test.mjs','y.test.mjs',i=i)
                timed=dict(seconds=time.monotonic()-began,code=p.returncode,wait=w.get('wait'),counts=w.get('testFileCounts'),holds=w.get('holds'))
            commands=[]
            if forced in ['run','retry']:
                p=s.run(forced,'x.test.mjs','--wait=1500',i=i)
                commands.append(dict(command=forced,code=p.returncode,stdout=p.stdout,stderr=p.stderr))
            if forced in ['session','later-session']:
                for session in ['first','first','later','later']:
                    name='session-start' if session=='later' and len(commands)==2 else 'post-tool-batch'
                    if not commands: name='session-start'
                    payload=json.dumps(dict(cwd=str(s.roots[i]),session_id=session,hook_event_name='SessionStart' if name=='session-start' else 'PostToolUse',source='startup',prompt='go'))
                    p=s.call(CLI+['hook','claude-code',name],i,input=payload)
                    commands.append(dict(session=session,name=name,code=p.returncode,stdout=p.stdout,stderr=p.stderr))
            method=forced if forced in ['abort','reset','rm','commit'] else rng.choice(['add','add','abort','reset','rm'])
            if forced in ['offline','restart-held'] or (forced is None and seed%7==0):
                s.kill()
                if forced=='restart-held':
                    for j in range(n):s.start(j)
                    restart=s.hold(i)
                    commands.append(dict(restart_hold=restart.get('holds')))
            expected=rng.choice([1,2])
            s.resolve(kind,method,i,expected)
            cases.append(dict(worktree=i,kind=kind,method=method,hold_count=count,partial_holds=partial.get('holds'),timed=timed,commands=commands))
        if not s.procs:
            for j in range(n): s.start(j)
        ends=[s.settle(i) for i in range(n)]
        row.update(ok=all(e['ok'] for e in ends),worktrees=n,cases=cases,ends=ends)
    except Exception as e:
        row.update(ok=False,error=repr(e),traceback=traceback.format_exc())
    finally:
        if s:
            row['trace']=s.trace
            if not row.get('ok'):
                row['logs']=[]
                for log in s.logs:
                    log.flush()
                    row['logs'].append(pathlib.Path(log.name).read_text()[-16000:])
            s.close()
        emit(**row)
    return row

rows=[]
if A.cases:
    for i,c in enumerate(['merge','rebase','cherry-pick','stash','abort','reset','rm','commit','ours','offline','restart-held','lock','sibling','wait','run','retry','session','later-session']):
        rows.append(series(5000+i,c))
else:
    for seed in range(A.start,A.start+A.count): rows.append(series(seed))
emit(summary=True,total=len(rows),exceptions=sum(not r.get('ok') for r in rows),seeds=[r['seed'] for r in rows if not r.get('ok')])

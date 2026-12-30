#!/usr/bin/env python3
"""Independent 1163 probe. Run only on an Actions runner. Every DB read is a new process."""
import argparse, concurrent.futures, json, os, pathlib, shutil, signal, sqlite3, statistics, subprocess, sys, tempfile, time, traceback
P=pathlib.Path

def read_store(db):
    with sqlite3.connect('file:'+db+'?mode=ro', uri=True, timeout=.2) as c:
        c.row_factory=sqlite3.Row
        queries={
          'counts':"SELECT (SELECT count(*) FROM test_files) tests,(SELECT count(*) FROM test_file_keys) keys,(SELECT count(*) FROM results) results,(SELECT count(*) FROM runs WHERE ended_at IS NOT NULL) publishes",
          'keys':"SELECT k.*,r.outcome,r.revision result_revision,r.recorded_at,c.kind,c.full_name FROM test_file_keys k LEFT JOIN checks c ON c.project=k.project AND c.test_path=k.path LEFT JOIN results r ON r.check_id=c.id AND r.key=k.key ORDER BY k.worktree_id,k.project,k.path,c.kind LIMIT 100",
          'markers':"SELECT * FROM meta WHERE key LIKE 'states-marker.%' OR key LIKE 'refined%'",
          'runs':"SELECT id,worktree_id,revision,test_files,started_at,ended_at,end_state FROM runs ORDER BY started_at DESC LIMIT 10"}
        return {k:[dict(r) for r in c.execute(q)] for k,q in queries.items()}

if len(sys.argv)>1 and sys.argv[1]=='read':
    try: print(json.dumps(read_store(sys.argv[2])))
    except Exception as e: print(json.dumps({'read_error':str(e)}))
    sys.exit()

ap=argparse.ArgumentParser();ap.add_argument('--mode',choices=['answers','races','time']);ap.add_argument('--version',default='head');ap.add_argument('--runner',default='node');ap.add_argument('--head',required=True);ap.add_argument('--base',required=True);ap.add_argument('--stable',required=True);ap.add_argument('--deps',required=True);ap.add_argument('--out',required=True);a=ap.parse_args()
out=P(a.out);out.mkdir(parents=True,exist_ok=True)
log=(out/'raw.jsonl').open('w'); failures=[]
workspace=P(tempfile.mkdtemp(prefix='r-',dir=os.environ['TMPDIR']))

def clean(v):
    if isinstance(v,str): return v.replace(str(workspace),'$FIXTURE').replace(str(P(a.deps).parent),'$CHECKOUT')
    if isinstance(v,list): return [clean(x) for x in v]
    if isinstance(v,dict): return {k:clean(x) for k,x in v.items()}
    return v

def emit(v): log.write(json.dumps(clean(v),sort_keys=True)+'\n');log.flush()
def check(ok,msg,**details):
    if not ok: failures.append(msg);emit({'assertion_failed':msg,**details})
def command(v): return ['node','--disable-warning=ExperimentalWarning',a.stable] if v=='stable' else [getattr(a,v)]
def shell(args,cwd,env,timeout=60): return subprocess.run(args,cwd=cwd,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)

class Relay:
    """Delay a real checkpoint response; never modify a request or result."""
    def __init__(self,f):
        import socket,threading
        self.socket=socket;self.threading=threading;self.f=f
        candidates=list((f.home/'squeal').glob('*.sock'));assert len(candidates)==1,candidates
        self.real=candidates[0];self.runtime=workspace/'relay';self.runtime.mkdir(mode=0o700)
        folder=self.runtime/'squeal';folder.mkdir(mode=0o700);self.path=folder/self.real.name
        self.listener=socket.socket(socket.AF_UNIX);self.listener.bind(str(self.path));self.path.chmod(0o600);self.listener.listen();self.listener.settimeout(.1)
        self.closed=False;self.nth=1;self.count=0;self.threads=[]
        self.thread=threading.Thread(target=self.accept);self.thread.start()
    def arm(self,i):self.nth=i%2+1;self.count=0
    def accept(self):
        while not self.closed:
            try:c,_=self.listener.accept()
            except self.socket.timeout:continue
            t=self.threading.Thread(target=self.forward,args=(c,));self.threads.append(t);t.start()
    def frame(self,s):
        def exact(n):
            b=b''
            while len(b)<n:
                x=s.recv(n-len(b))
                if not x:return None
                b+=x
            return b
        h=exact(4)
        if h is None:return None
        b=exact(int.from_bytes(h,'big'));return h+b if b is not None else None
    def forward(self,c):
        try:
            with c,self.socket.socket(self.socket.AF_UNIX) as up:
                up.connect(str(self.real));c.sendall(self.frame(up));req=self.frame(c)
                if req is None:return
                tag=req[4];up.sendall(req);reply=self.frame(up)
                if reply is None:return
                if tag==4:self.count=0
                if tag==14:self.count+=1
                delay=tag==14 and self.count==self.nth
                got=int(time.time()*1000)
                if delay:time.sleep(.2)
                emit({'type':'relay','version':self.f.v,'tag':tag,'delay':delay,'reply_at':got,'forwarded_at':int(time.time()*1000),'request':req[5:].decode(),'reply':reply[4:].decode()})
                c.sendall(reply)
        except (BrokenPipeError,ConnectionResetError):pass
        except Exception as e:emit({'relay_error':repr(e)})
    def close(self):
        self.closed=True;self.thread.join();self.listener.close()
        for t in self.threads:t.join(timeout=3)

class Fixture:
    def __init__(self,v,runner='node',large=False):
        self.v=v;self.runner=runner;self.home=workspace/(v+'-'+runner);self.home.mkdir();self.root=self.home/'repo';self.root.mkdir();self.env={'PATH':str(self.home/'bin')+':'+os.environ['PATH'],'HOME':str(self.home),'TMPDIR':str(self.home),'XDG_RUNTIME_DIR':str(self.home),'GIT_NO_REPLACE_OBJECTS':'1','SQUEAL_RUNNER_HOST':str(pathlib.Path(a.deps).parent/'plugins/claude-code/dist/cli/squeal.mjs')}
        (self.home/'bin').mkdir();git=self.home/'bin/git';git.write_text('#!/bin/sh\nif [ -f "$0.busy" ] && [ "$(cat "$0.busy")" = "$PPID" ]; then\n : > "$0.held"\n while [ -e "$0.busy" ]; do /bin/sleep 0.02; done\nfi\nexec /usr/bin/git "$@"\n');git.chmod(0o755)
        self.gate=git.with_suffix('.busy');self.held=git.with_suffix('.held')
        self.git('init','-q');self.git('config','user.name','Probe');self.git('config','user.email','probe@example.org')
        self.test='x.test.mjs' if runner=='node' else 'x.test.js';self.imported='lib.mjs';self.deleted='gone.mjs';
        config={'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'},'inputs':{self.test:['data.txt']}}
        if runner=='node': config['nodeTest']=[{'name':'app','include':['**/*.test.mjs']}]
        (self.root/'squeal.config.json').write_text(json.dumps(config))
        if runner=='vitest':
            (self.root/'package.json').write_text('{"type":"module"}')
            (self.root/'vitest.config.js').write_text("export default {test:{include:['**/*.test.js'],maxWorkers:1}};")
            (self.root/'node_modules').symlink_to(a.deps,target_is_directory=True)
        else: (self.root/'node_modules').mkdir()
        (self.root/'lib.mjs').write_text('export const value = 0;')
        (self.root/'gone.mjs').write_text('export const gone = 0;')
        (self.root/'data.txt').write_text('0');(self.root/'unused.md').write_text('uncovered')
        self.body(0)
        if large:
            for i in range(4999):(self.root/f'bulk{i:04}.test.mjs').write_text("import test from 'node:test';test('bulk',()=>{});")
        self.git('add','.');self.git('commit','-qm','fixture')
        self.db=self.root/'.git/squeal/store.sqlite';self.daemons=[];self.relay=None
    def git(self,*args):
        p=shell(['/usr/bin/git',*args],self.root,self.env);assert p.returncode==0,p.stderr;return p.stdout
    def body(self,i,gate=False):
        src="import {value} from './lib.mjs';import {gone} from './gone.mjs';import {readFileSync,existsSync,writeFileSync} from 'node:fs';"
        src+=("import test from 'node:test';" if self.runner=='node' else "import {test} from 'vitest';")
        src+=f"test('publication {i}',async()=>{{"
        if gate: src+=f"writeFileSync({json.dumps(str(self.home/'entered'))},'1');while(!existsSync({json.dumps(str(self.home/'release'))}))await new Promise(r=>setTimeout(r,5));"
        src+=f"if(value+gone+Number(readFileSync('data.txt','utf8'))+{i%2})throw Error('probe failure {i}');}});"
        (self.root/self.test).write_text(src)
    def start(self,root=None):
        f=(self.home/('daemon-'+str(len(self.daemons))+'.log')).open('w');p=subprocess.Popen(command(self.v)+['daemon',str(root or self.root)],cwd=root or self.root,env=self.env,stdout=f,stderr=f);self.daemons.append((p,f));return p
    def status(self,paths,wait=None,text=False,root=None,label=None):
        args=['status']+([] if text else ['--json'])+([] if wait is None else ['--wait',str(wait)])+paths
        env=dict(self.env)
        if wait is None and self.relay:env['XDG_RUNTIME_DIR']=str(self.relay.runtime)
        started=int(time.time()*1000);start=time.monotonic();p=shell(command(self.v)+args,root or self.root,env,timeout=90 if wait else 10);ms=(time.monotonic()-start)*1000
        try: val=json.loads(p.stdout) if not text else None
        except Exception: val=None
        r={'type':'status','version':self.v,'runner':self.runner,'label':label,'paths':paths,'wait':wait,'format':'text' if text else 'json','exit':p.returncode,'startedAt':started,'endedAt':int(time.time()*1000),'ms':ms,'stdout':p.stdout,'stderr':p.stderr,'json':val};emit(r);return r
    def raw(self,label):
        p=shell([sys.executable,__file__,'read',str(self.db)],self.root,self.env,timeout=5);v=json.loads(p.stdout);emit({'type':'rows','label':label,'version':self.v,'rows':v});return v
    def warm(self):
        p=shell(command(self.v)+['warmup'],self.root,self.env,timeout=120);emit({'type':'warmup','version':self.v,'exit':p.returncode,'stdout':p.stdout,'stderr':p.stderr});assert p.returncode==0,p.stdout+p.stderr
        r=self.status([self.test],60000,label='initial');assert r['exit']==0,r
    def hold(self):
        # Foreground PID is the parent of Git in both implementations.
        self.gate.write_text(str(self.daemons[0][0].pid));self.held.unlink(missing_ok=True)
    def release(self): self.gate.unlink(missing_ok=True)
    def stop(self):
        if self.relay:self.relay.close()
        self.release()
        shell(command(self.v)+['stop'],self.root,self.env,timeout=30)
        for p,f in self.daemons:
            if p.poll() is None:
                p.terminate()
                try:p.wait(timeout=20)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            f.close()
        for p in self.home.glob('daemon-*.log'):shutil.copyfile(p,out/(self.v+'-'+self.runner+'-'+p.name))

def answers():
    f=Fixture(a.version);f.start()
    try:
        f.warm();linked=f.home/'linked';f.git('worktree','add','--detach',str(linked),'HEAD');f.start(linked)
        f.status([f.test],60000,root=linked,label='linked-initial')
        f.hold();(f.root/'lib.mjs').write_text('export const value = 1;');(linked/'lib.mjs').write_text('export const value = 1;');(f.root/'data.txt').write_text('1');(f.root/'gone.mjs').unlink();(f.root/'new.mjs').write_text('export const fresh=1;');(f.root/'new.test.mjs').write_text("import test from 'node:test';import {fresh} from './new.mjs';test('new',()=>{if(fresh)throw Error('new failure')});")
        cases=[('imported','lib.mjs',None),('inputs','data.txt',None),('test',f.test,None),('new','new.mjs',None),('uncovered','unused.md',None),('linked','lib.mjs',linked),('deleted','gone.mjs',None)]
        records=[]
        for i in range(32):
            for kind,path,root in cases:
                r=f.status([path],text=i%2==1,root=root,label='held-'+kind);records.append((kind,r));
                if a.version=='head':
                    check(r['exit']!=0,'head held call gave exit 0',record=r)
                    check('No test file' not in r['stdout'] and 'closure holds' not in r['stdout'] if kind!='uncovered' else True,'head called covered path unmatched',record=r)
        check(f.held.exists(),'engine git gate was never entered')
        f.raw('held-final');f.release();quiet={}
        for kind,path,root in cases:
            q=f.status([path],60000,root=root,label='quiet-'+kind);quiet[kind]=q
            if kind=='uncovered' and a.version=='head':check(q['json']['selection']['reason']=='unmatched','uncovered did not settle unmatched',record=q)
            if a.version=='head' and kind not in ['uncovered','deleted']:check(q['json']['selection']['paths'][0]['selects']>0,'covered path has no quiet reader',record=q)
        for kind,r in records:
            if r['exit']==0:check(quiet[kind]['exit']==0,'snapshot pass not confirmed by quiet wait',snapshot=r,quiet=quiet[kind])
        f.raw('quiet-final');emit({'type':'answer-count','calls':len(records),'quiet':len(quiet),'gate_entered':f.held.exists()})
    finally:f.stop()

def races():
    f=Fixture(a.version,a.runner);f.start()
    try:
        f.warm();initial=f.raw('initial');completed=0
        if a.runner=='node' and a.version!='stable':f.relay=Relay(f)
        for i in range(1,61):
            (f.home/'entered').unlink(missing_ok=True);(f.home/'release').unlink(missing_ok=True);f.body(i,True)
            # Start work without serializing the plain queries behind completion.
            with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
                wait=pool.submit(f.status,[f.test],60000,label=f'settle-{i}')
                until=time.monotonic()+30
                while not (f.home/'entered').exists() and time.monotonic()<until:time.sleep(.01)
                assert (f.home/'entered').exists(),'test body never entered'
                before=f.raw(f'before-{i}')
                if f.relay:f.relay.arm(i)
                snap=pool.submit(f.status,[f.test,'lib.mjs'] if i%3==0 else [f.test],None,i%2==0,None,f'race-{i}')
                time.sleep([0,.005,.01,.02,.04][i%5]);(f.home/'release').write_text('go')
                r=snap.result();q=wait.result();after=f.raw(f'after-{i}')
            completed+=1
            check(q['exit']==i%2,'quiet wait wrong publication verdict',iteration=i,record=q)
            if r['exit']==0:check(q['exit']==0,'race pass omitted a failing publication',iteration=i,snapshot=r,quiet=q,before=before,after=after)
            if r['json'] and r['exit']==0:
                sel=r['json']['selection'];check(sel.get('complete') is True and all(x.get('state')=='current' or x.get('validity')=='current' for x in sel.get('testFiles',[])),'pass lacks complete/current files',record=r)
        final=f.raw('final');emit({'type':'publish-count','iterations':completed,'initial':initial['counts'],'final':final['counts']})
    finally:f.stop()

def seed_large(f):
    # Physical listing: 5,000 tests. The baseline is lookup-only, so only x was run.
    f.status([f.test],60000,label='large-listing')
    # Additional historical worktrees make 20,000 retained keys without changing
    # the active inventory. All writes are test data, never product fixtures.
    with sqlite3.connect(f.db,timeout=10) as c:
        n=c.execute('SELECT count(*) FROM test_file_keys').fetchone()[0]
        for i in range(3):c.execute("INSERT INTO test_file_keys SELECT ?,project,path,key,revision,pending FROM test_file_keys WHERE worktree_id=(SELECT worktree_id FROM worktree_environment_hashes LIMIT 1)",(f'history-{i}',))
        counts=c.execute('SELECT (SELECT count(*) FROM test_files),(SELECT count(*) FROM test_file_keys)').fetchone();emit({'type':'scale','test_files':counts[0],'keys':counts[1]});check(counts[0]>=5000 and counts[1]>=20000,'large store below required scale',counts=counts)
        plan=c.execute('EXPLAIN QUERY PLAN SELECT 1 FROM worktree_environment_hashes e CROSS JOIN test_file_keys k USING (worktree_id, project) WHERE e.worktree_id=? AND k.path=? LIMIT 1',('wt',f.test)).fetchall();emit({'type':'sql-plan','plan':plan})

def timing():
    # Both versions are exercised in the same runner, each with its own clone.
    fixtures={v:Fixture(v,large=True) for v in ['head','base']};samples={}
    try:
        for f in fixtures.values():
            f.start();r=f.status([f.test],60000,label='initial-only-test');assert r['exit']==0,r;seed_large(f)
        for mode in ['quiet','busy']:
            for f in fixtures.values():f.raw('before-'+mode)
            if mode=='busy':
                for f in fixtures.values():f.hold();(f.root/'lib.mjs').write_text('export const value = 1;')
            for i in range(30):
                for v in (['head','base'] if i%2==0 else ['base','head']):
                    r=fixtures[v].status([fixtures[v].test],label=f'{mode}-{i}');samples.setdefault((mode,v),[]).append(r['ms'])
                    if v=='head':check(r['ms']<=850,'head plain call exceeded 750ms plus 100ms process allowance',record=r)
            for v,f in fixtures.items():f.raw(mode)
        for (mode,v),xs in samples.items():emit({'type':'timing-summary','mode':mode,'version':v,'n':len(xs),'p50':statistics.median(xs),'p95':sorted(xs)[28],'max':max(xs),'above750':sum(x>750 for x in xs)})
    finally:
        for f in fixtures.values():f.stop()

try:
    {'answers':answers,'races':races,'time':timing}[a.mode]()
except Exception:
    failures.append(traceback.format_exc());emit({'fatal':failures[-1]})
finally:
    emit({'type':'summary','mode':a.mode,'version':a.version,'runner':a.runner,'failures':failures});log.close();shutil.rmtree(workspace)
print(json.dumps({'mode':a.mode,'version':a.version,'runner':a.runner,'failures':failures}));sys.exit(bool(failures))

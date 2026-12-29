"""Independent row 1120 probes. Only isolated CI fixtures, no installed state."""
import concurrent.futures, gzip, hashlib, json, os, pathlib, random, re, shutil, sqlite3, statistics, subprocess, sys, tempfile, time
P = pathlib.Path
BIN = str(P('rust/target/debug/squeal').resolve())
STABLE = [shutil.which('node'), str(P('review-stable/plugins/claude-code/dist/cli/squeal.mjs').resolve())]
OUT = P(os.environ.get('RUNNER_TEMP', '/tmp')) / ('review-1120-' + sys.argv[1])
OUT.mkdir(exist_ok=True)
def row(**kw):
    print(json.dumps(kw, sort_keys=True), flush=True)
def cmd(argv, cwd, env=None, ok=None, timeout=30, **kw):
    p = subprocess.run(list(map(str, argv)), cwd=cwd, env=env, capture_output=True, timeout=timeout, **kw)
    if ok is not None and p.returncode not in ok:
        raise AssertionError((argv, p.returncode, p.stdout.decode(errors='replace')[-2500:], p.stderr.decode(errors='replace')[-2500:]))
    return p
class Repo:
    def __init__(self, path=None, home=None, clone=None, baseline='lookup-only', files=1, names=1):
        self.home = P(home or tempfile.mkdtemp(prefix='r1120-', dir='/tmp'))
        self.root = P(path or self.home/'repo')
        self.env = {'HOME':str(self.home),'PATH':str(self.home/'bin')+':'+os.environ['PATH'],'TMPDIR':str(self.home),'XDG_RUNTIME_DIR':str(self.home), 'GIT_NO_REPLACE_OBJECTS':'1'}
        self.child = None
        if path: return
        if clone:
            cmd(['git','clone','-q',clone,self.root], self.home, self.env, [0])
        else:
            self.root.mkdir()
            self.git('init','-q','-b','main')
            (self.root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}], 'baseline':{'onStart':baseline},'coverage':{'enabled':False},'shared':{'ref':'refs/squeal','lookAgain':{'everySeconds':1,'forSeconds':3}}}))
            (self.root/'.gitignore').write_text('node_modules\n')
            (self.root/'lib.mjs').write_text('export const n=0;\n')
            for f in range(files):
                (self.root/f'x{f}.test.mjs').write_text("import {test} from 'node:test';import {n} from './lib.mjs';\n"+''.join(f"test('t{i}',()=>{{if(n!==0)throw Error('n='+n)}});\n" for i in range(names)))
            self.git('add','.')
            self.git('commit','-qm','fixture')
        (self.root/'node_modules').mkdir(exist_ok=True)
    def git(self,*args): return cmd(['git','-c','user.name=Review','-c','user.email=review@example.org',*args],self.root,self.env,[0]).stdout.decode().strip()
    def cli(self,*args,ok=None,stable=False,timeout=30,input=None): return cmd((STABLE if stable else [BIN])+list(args),self.root,self.env,ok,timeout,input=input)
    def status(self,full=False,stable=False):
        p=self.cli('status','--json',*(['--full'] if full else []),stable=stable)
        return json.loads(p.stdout)
    def start(self,stable=False,trace=False):
        if stable: self.cli('start',stable=True,ok=[0]); return
        argv=[BIN,'daemon','.']
        if trace: argv=['strace','-f','-ttt','-yy','-e','trace=fcntl','-o',str(OUT/'locks.log')]+argv
        self.log=open(self.home/'daemon.log','ab')
        self.child=subprocess.Popen(argv,cwd=self.root,env=self.env,stdout=self.log,stderr=self.log)
        wait(lambda: self.root.joinpath('.git/squeal/store.sqlite').exists(),30)
    def stop(self,stable=False):
        self.cli('stop',stable=stable,timeout=30)
        if self.child:
            self.child.wait(timeout=30)
            self.child=None
    def db(self):
        common=self.git('rev-parse','--git-common-dir')
        return sqlite3.connect(str((self.root/common).resolve()/'squeal/store.sqlite'),timeout=5)
    def scalar(self,sql):
        try:
            with self.db() as db:return db.execute(sql).fetchone()[0]
        except sqlite3.OperationalError:return 0
    def settled(self,files=1):
        def good():
            s=self.status(); c=s.get('testFileCounts',{})
            return s if c.get('current')==files and s.get('revision')==s.get('refinedRevision') else None
        return wait(good,40)
    def peer(self,i):
        root=self.home/f'peer{i}'
        self.git('worktree','add','-q','--detach',str(root))
        (root/'node_modules').mkdir()
        return Repo(path=root,home=self.home)
    def trace(self,mode=''):
        d=self.home/'bin';d.mkdir(exist_ok=True)
        (d/'git').write_text('''#!/bin/sh
case "$1" in
ls-remote|fetch)
 echo "$1" >> "$HOME/calls"
 test "$GIT_TERMINAL_PROMPT" = 0 || exit 55
 case "$GIT_SSH_COMMAND" in *BatchMode=yes*ConnectTimeout=3*) ;; *) exit 56;; esac
 '''+mode+'''
 ;;
esac
exec /usr/bin/git "$@"
''')
        (d/'git').chmod(0o755)
    def calls(self):return (self.home/'calls').read_text() if (self.home/'calls').exists() else ''
def wait(fn,seconds=20):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        result=fn()
        if result:return result
        time.sleep(.04)
    raise AssertionError('condition timed out: '+repr(fn))
def donor(files=1,names=1,baseline='lookup-only'):
    r=Repo(files=files,names=names,baseline=baseline)
    # Export publisher has no remote until after its explicit run.
    r.start(); r.cli('run','--all','--wait',ok=[0],timeout=300); r.stop()
    out=r.home/'export.gz';r.cli('export','--out',out,ok=[0],timeout=60)
    remote=r.home/'remote.git'
    cmd(['git','clone','-q','--bare',r.root,remote],r.home,r.env,[0])
    r.git('remote','add','origin',str(remote));r.git('fetch','-q','origin');r.git('remote','set-head','origin','--auto')
    r.cli('ci','publish',out,ok=[0],timeout=60)
    return r,remote,out
def assert_truth(r,expected,label):
    s=r.status(); c=s.get('testFileCounts',{})
    fail=s.get('knownFailureCounts',{}).get('current',0)
    assert c.get('current',0)==1, (label,'current result hidden',s)
    assert bool(fail)==bool(expected), (label,s,expected)
    return s
def probe_a(shard):
    rng=random.Random(112000+shard)
    for baseline in ['lookup-only','lookup-then-run-missing']:
        d,remote,export=donor(baseline=baseline)
        r=Repo(clone=remote); peers=[r,r.peer(1)]
        # A cold independent clone runs node:test directly; it never consults a Squeal result.
        cold=Repo(clone=remote)
        r.start();peers[1].cli('start',ok=[0]);r.settled();peers[1].settled()
        for i in range(50):
            d.cli('export','--out',export,ok=[0])
            series=[]
            for stage in ['local-change','import','edit']:
                if stage!='import':
                    for peer in peers:
                        n=rng.randrange(3)
                        text=f'export const n={n}; // {shard}:{i}:{stage}\n'
                        (peer.root/'lib.mjs').write_text(text)
                        (cold.root/'lib.mjs').write_text(text)
                        oracle=cmd(['node','--test','x0.test.mjs'],cold.root,cold.env,timeout=10).returncode
                        peer.settled();assert_truth(peer,oracle,stage)
                        series.append({'stage':stage,'worktree':peers.index(peer),'n':n,'oracle':oracle})
                else:
                    before=r.scalar('SELECT count(*) FROM runs')
                    peers[rng.randrange(2)].cli('import',export,ok=[0])
                    time.sleep(.12)
                    after=r.scalar('SELECT count(*) FROM runs')
                    assert after==before,('import queued runs',before,after)
                    for peer in peers:
                        n=int(re.search(r'n=(\d+)',(peer.root/'lib.mjs').read_text())[1])
                        assert_truth(peer,n,'import')
            row(probe='A',shard=shard,baseline=baseline,series=i,trace=series,verdict='pass')
        r.stop()
def lock_max(path):
    held={}; durations=[]
    for line in path.read_text().splitlines():
        m=re.search(r'^(\d+)\s+(\d+\.\d+) fcntl\((\d+).*F_SETLK, \{l_type=(F_WRLCK|F_UNLCK), l_whence=SEEK_SET, l_start=120, l_len=1\}.*= 0',line)
        if not m:continue
        pid,t,fd,kind=m.groups(); key=(pid,fd);t=float(t)
        if kind=='F_WRLCK':held[key]=t
        elif key in held:durations.append(1000*(t-held.pop(key)))
    return max(durations,default=None),len(durations)
def probe_b():
    d,remote,export=donor(files=470,names=99) # 470*(99 tests + file result) = 47000
    bundle=json.loads(gzip.decompress(export.read_bytes()));assert len(bundle['results'])==47000
    r=Repo(clone=remote);r.trace();peers=[r]+[r.peer(i) for i in range(1,10)]
    r.start(trace=True)
    for p in peers[1:]:p.cli('start',ok=[0])
    times=[]
    while r.scalar('SELECT count(*) FROM import_rekeys')<4700:
        t=time.monotonic();r.cli('hook','claude-code','post-tool-use',input=json.dumps({'cwd':str(r.root),'session_id':'review','hook_event_name':'PostToolUse','tool_name':'Read','tool_input':{},'tool_response':{}}).encode())
        times.append(1000*(time.monotonic()-t))
        assert len(times)<2000
        time.sleep(.02)
    for p in peers:p.settled(files=470)
    assert r.scalar('SELECT count(*) FROM runs')==0
    assert r.calls().count('fetch')==1,r.calls()
    r.stop();mx,count=lock_max(OUT/'locks.log')
    row(probe='B',results=47000,worktrees=10,fetches=r.calls().count('fetch'),imports=r.scalar('SELECT count(*) FROM imports'),runs=r.scalar('SELECT count(*) FROM runs'),longest_write_ms=mx,traced_writes=count,hook_p95_ms=sorted(times)[int(.95*(len(times)-1))],samples=len(times))
    # Restart with no remote, proving kept bytes prevent another fetch.
    remote.rename(remote.with_suffix('.offline'))
    before=r.calls();r.start();r.settled(files=470);r.stop();assert r.calls()==before
    # Stable and Rust share exactly this isolated store, sequentially.
    r.start(stable=True);r.settled(files=470);r.stop(stable=True)
    row(probe='B',case='restart-and-stable-same-store',verdict='pass')
    # A slow Git is interrupted by explicit stop without waiting for its timeout.
    d,remote,export=donor();slow=Repo(clone=remote);slow.trace('echo $$ > "$HOME/gitpid"; exec sleep 60')
    slow.start();wait(lambda:(slow.home/'gitpid').exists());t=time.monotonic();slow.stop()
    pid=int((slow.home/'gitpid').read_text())
    try:os.kill(pid,0);alive=True
    except ProcessLookupError:alive=False
    assert not alive
    row(probe='B',case='stop-during-git',stop_ms=1000*(time.monotonic()-t),child_alive=alive)
def install_blob(d,remote,bundle,raw=None):
    commit=d.git('rev-parse','refs/remotes/origin/main')
    (d.root/'squeal-results.json.gz').write_bytes(raw if raw is not None else gzip.compress(json.dumps(bundle).encode()))
    d.git('add','-f','squeal-results.json.gz');d.git('commit','-qm','fault')
    d.git('push','-q','--force','origin',f'HEAD:refs/squeal/{commit}')
def different_environment(d,b,field,value):
    env=b['environments'][0]
    env['descriptor'][field]=value
    env['hash']=hashlib.sha256(json.dumps(env['descriptor'],separators=(',',':')).encode()).hexdigest()
    commit=b['header']['commit']
    blobs={}
    for line in cmd(['git','ls-tree','-r','--full-tree',commit],d.root,d.env,[0]).stdout.decode().splitlines():
        meta,path=line.split('\t');blobs[path]=meta.split()[2]
    for f in b['testFiles']:
        segments=''
        for path in f['closure']['paths']:
            if path=='.git':h=hashlib.sha1(b'.git directory').hexdigest()
            elif path.endswith('/'):
                prefix='' if path=='./' else path
                names=sorted({p[len(prefix):].split('/')[0] for p in blobs if p.startswith(prefix)})
                h=hashlib.sha1('\0'.join(names).encode()).hexdigest() if names else '67c81d0318898a2410949fe89838771236642c28'
            else:h=blobs.get(path)
            if h:segments+=path+'\0'+('names on disk ' if path.endswith('/') else '')+h+'\0'
        parts=f.get('keyParts',{})
        head=['squeal-check-key/2',env['hash'],f['project'],f['path'],parts.get('dependencies','')]
        if parts.get('runtime'):head.append(parts['runtime'])
        old=f['key'];f['key']=hashlib.sha256((json.dumps(head,separators=(',',':'))+'\0'+segments).encode()).hexdigest()
        for result in b['results']:
            if result['key']==old:result['key']=f['key']
def probe_c():
    import copy
    d,remote,export=donor();original=json.loads(gzip.decompress(export.read_bytes()))
    faults={
      'key-format':lambda b:b['header'].__setitem__('keyFormat',20),
      'commit':lambda b:b['header'].__setitem__('commit','0'*40),
      'carry':lambda b:b['header'].__setitem__('carry',True),
      'key-proof':lambda b:b['testFiles'][0].__setitem__('key','unproven'),
      'node':lambda b:different_environment(d,b,'nodeVersion','v1.0.0'),
      'platform':lambda b:different_environment(d,b,'platform','other'),
      'lockfile':lambda b:different_environment(d,b,'installedDependencies','other'),
      'result-fail':lambda b:b['results'][0].__setitem__('outcome','fail'),
      'damaged-gzip':lambda b:None,
      'missing-list':lambda b:b['testFiles'][0]['closure']['paths'].append('missing.mjs'),
    }
    for name,change in faults.items():
        b=copy.deepcopy(original);change(b)
        install_blob(d,remote,b,b'bad gzip' if name=='damaged-gzip' else None)
        r=Repo(clone=remote);r.trace();r.start();wait(lambda:'fetch' in r.calls());time.sleep(.7)
        s=r.status();assert s.get('testFileCounts',{}).get('current',0)==0,(name,s)
        assert r.scalar('SELECT count(*) FROM runs')==0
        r.stop();row(probe='C',fault=name,verdict='refused',runs=0)
    # Offline/ref vanished must leave a live responsive daemon and zero fabricated result.
    r=Repo(clone=remote);r.trace('if test "$1" = fetch; then exit 1; fi');r.start();wait(lambda:'fetch' in r.calls());time.sleep(.2)
    assert r.status().get('testFileCounts',{}).get('current',0)==0;r.stop()
    row(probe='C',fault='ref-vanished-at-fetch',verdict='refused')
    install_blob(d,remote,original)
    r=Repo(clone=remote);r.trace('echo fake-credential-sentinel >&2');r.start();r.settled();r.stop()
    assert 'fake-credential-sentinel' not in (r.home/'daemon.log').read_text()
    assert r.scalar("SELECT count(*) FROM meta WHERE value LIKE '%fake-credential-sentinel%'")==0
    row(probe='C',fault='credential-stderr-and-noninteractive',verdict='contained')
    # Source guards and the staged protection image are tested in the Rust integration probe.
if __name__=='__main__':
    kind=sys.argv[1]
    try:
        if kind.startswith('A'):probe_a(int(kind[1:]))
        elif kind=='B':probe_b()
        elif kind=='C':probe_c()
    except Exception as e:
        row(probe=kind,error=repr(e));raise

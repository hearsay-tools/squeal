"""Independent row 1120 probes. Only isolated CI fixtures, no installed state."""
import concurrent.futures, gzip, hashlib, json, os, pathlib, random, re, shutil, sqlite3, statistics, subprocess, sys, tempfile, time
P = pathlib.Path
BIN = os.environ.get('SQUEAL_BIN') or str(P('rust/target/debug/squeal').resolve())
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
        if trace: argv=['strace','-f','--seccomp-bpf','-ttt','-yy','-e','trace=fcntl','-o',str(OUT/'locks.log')]+argv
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
    return publish_from(Repo(files=files,names=names,baseline=baseline),[0])
def publish_from(r,ok=(0,1)):
    # Export publisher has no remote until after its explicit run.
    r.start(); r.cli('run','--all','--wait',ok=ok,timeout=300); r.stop()
    out=r.home/'export.gz';r.cli('export','--out',out,ok=[0],timeout=60)
    remote=r.home/'remote.git'
    cmd(['git','clone','-q','--bare',r.root,remote],r.home,r.env,[0])
    r.git('remote','add','origin',str(remote));r.git('fetch','-q','origin');r.git('remote','set-head','origin','--auto')
    r.cli('ci','publish',out,ok=[0],timeout=60)
    return r,remote,out
FILES5=['x0','x1','x2','x3','x4']
def write5(root,n,d,flag):
    (root/'lib.mjs').write_text(f'export const n={n};\n')
    (root/'data.mjs').write_text(f'export default {d};\n')
    (root/'flag.mjs').write_text(f'export default {json.dumps(flag)};\n')
def tests5(root):
    head="import {test} from 'node:test';import {readFileSync,existsSync} from 'node:fs';import {n} from './lib.mjs';\n"
    body={
     'x0':"test('lib',()=>{if(n>1)throw Error('n='+n)});",
     # Only inputs that Squeal observes for node:test: a computed dynamic import. A plain
     # readFileSync is not observed for local runs either, so it says nothing about the import.
     'x1':"test('data',async()=>{if(n===3)throw Error('early');const d=(await import(['.','data.mjs'].join('/'))).default;if(d>1)throw Error('d='+d)});",
     'x2':"test('node',()=>{if(+process.versions.node.split('.')[0]<26)throw Error('old node')});",
     'x3':"test('flag',async()=>{if((await import(['.','flag.mjs'].join('/'))).default)throw Error('flag')});",
     'x4':"test('both',async()=>{const d=(await import(['.','data.mjs'].join('/'))).default;if(n===d)throw Error('same')});"}
    for k,v in body.items():(root/f'{k}.test.mjs').write_text(head+v+'\n')
def oracle(repo,stem):
    return cmd(['node','--test',f'{stem}.test.mjs'],repo.root,repo.env,timeout=30).returncode==0
def file_states(repo):
    wid=repo.status()['worktreeId']
    with repo.db() as db:
        q="""SELECT c.test_path,s.outcome,s.validity,(SELECT r.run_id FROM results r JOIN test_file_keys k ON k.key=r.key
             WHERE r.check_id=c.id AND k.worktree_id=s.worktree_id LIMIT 1)
             FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.kind='test'"""
        return {t.split('.')[0]:(o,v,r) for t,o,v,r in db.execute(q,(wid,))}
def compare(repo,label,tally,trace):
    states=file_states(repo); rows={}
    for stem in FILES5:
        truth=oracle(repo,stem); st=states.get(stem)
        tally['oracle_fail' if not truth else 'oracle_pass']+=1
        current=st is not None and st[1]=='current'
        imported=current and str(st[2]).startswith('import:')
        if current:tally['current']+=1
        else:tally['not_current']+=1
        if imported:tally['imported_current']+=1
        rows[stem]=[truth,list(st) if st else None]
        if current and (st[0]=='pass')!=truth:
            row(probe='A',case='WRONG',label=label,file=stem,trace=trace,rows=rows)
            raise AssertionError(('wrong state',label,stem,rows,trace))
    return rows
def probe_a(shard):
    import collections
    rng=random.Random(112000+shard);tally=collections.Counter()
    old=os.environ['NODE22']
    for i in range(int(os.environ.get('SERIES','50'))):
        baseline=['lookup-only','lookup-then-run-missing'][i%2]
        d=Repo(baseline=baseline,files=0);tests5(d.root)
        n,v,fl=rng.choice([0,0,1,2,3]),rng.choice([0,1,1,2]),rng.random()<.2
        write5(d.root,n,v,fl);d.git('add','.');d.git('commit','-qm','five')
        remote=publish_from(d)[1]
        r=Repo(clone=remote);r.trace();ownnode=rng.random()>=.25
        if not ownnode:
            b=r.home/'bin'/'node';b.symlink_to(old)
        peers=[r,r.peer(1)];trace={'ci':[n,v,fl],'node26':ownnode,'baseline':baseline,'steps':[]}
        def edit(p,label):
            k=rng.random()
            c=(n,v,fl) if k<.35 else (rng.randrange(4),rng.randrange(3),rng.random()<.25)
            write5(p.root,*c);trace['steps'].append([label,peers.index(p),*c])
        config=ownnode and rng.random()<.2;trace['other_config']=config
        for p in peers:
            if config:
                c=json.loads((p.root/'squeal.config.json').read_text());c['nodeTest'][0]['argv']=['--no-warnings'];(p.root/'squeal.config.json').write_text(json.dumps(c))
            if rng.random()<.5:edit(p,'before')
        r.start();peers[1].cli('start',ok=[0])
        if rng.random()<.4:edit(rng.choice(peers),'during')
        wait(lambda:r.scalar('SELECT count(DISTINCT worktree_id) FROM import_rekeys')==2 or 'observations changed' in refusals(r)[0],30)
        if r.scalar('SELECT count(*) FROM import_rekeys')==0:tally['import_lost']+=1
        def sync(p):p.cli('status','--wait','60000','lib.mjs','data.mjs','flag.mjs',timeout=70)
        for p in peers:sync(p);trace['imported'+str(peers.index(p))]=compare(p,'after-import',tally,trace['steps'])
        if not ownnode or config:
            assert not any(str(x[1][2]).startswith('import:') for p in [0,1] for x in trace['imported'+str(p)].values() if x[1]),('other Node or configuration served',trace)
            tally['other_config_series' if config else 'other_node_series']+=1
        for step in range(2):
            for p in peers:edit(p,'after');sync(p);compare(p,'after-edit',tally,trace['steps'])
        peers[1].cli('stop');r.stop();shutil.rmtree(r.home,ignore_errors=True);shutil.rmtree(d.home,ignore_errors=True)
        row(probe='A',shard=shard,series=i,trace=trace,verdict='no-wrong-state')
    assert 'SERIES' in os.environ or (tally['imported_current']>50 and tally['oracle_fail']>50 and tally['other_node_series']>2 and tally['other_config_series']>1),tally
    row(probe='A',shard=shard,summary=dict(tally))
def lock_max(path):
    held={}; durations=[]
    for line in path.read_text().splitlines():
        m=re.search(r'^(\d+)\s+(\d+\.\d+) fcntl\((\d+).*F_SETLK, \{l_type=(F_WRLCK|F_UNLCK), l_whence=SEEK_SET, l_start=120, l_len=1\}.*= 0',line)
        if not m:continue
        pid,t,fd,kind=m.groups(); key=(pid,fd);t=float(t)
        if kind=='F_WRLCK':held[key]=t
        elif key in held:durations.append(1000*(t-held.pop(key)))
    row(probe='locks',top_ms=[round(x) for x in sorted(durations)[-8:]])
    return max(durations,default=None),len(durations)
def probe_b():
    d,remote,export=donor(files=int(os.environ.get("NF","470")),names=int(os.environ.get("NN","99"))) # 470*(99 tests + file result) = 47000
    bundle=json.loads(gzip.decompress(export.read_bytes()));assert len(bundle['results'])==47000
    r=Repo(clone=remote);r.trace();peers=[r]+[r.peer(i) for i in range(1,10)]
    r.start(trace=True)
    for p in peers[1:]:p.cli('start',ok=[0])
    times=[];began=time.monotonic();said=0
    while r.scalar('SELECT count(*) FROM import_rekeys')<4700:
        t=time.monotonic();r.cli('hook','claude-code','post-tool-use',input=json.dumps({'cwd':str(r.root),'session_id':'review','hook_event_name':'PostToolUse','tool_name':'Read','tool_input':{},'tool_response':{}}).encode())
        times.append(1000*(time.monotonic()-t))
        if time.monotonic()-began>said:
            said+=10;row(probe='B',case='progress',s=round(time.monotonic()-began),rekeys=r.scalar('SELECT count(*) FROM import_rekeys'),imports=r.scalar('SELECT count(*) FROM imports'),notes=refusals(r)[0][-300:])
        assert said<900,'import did not reach all ten worktrees in 15 minutes'
        time.sleep(.02)
    row(probe='B',case='all-placed',s=round(time.monotonic()-began,1))
    for p in peers:p.settled(files=470)
    assert r.scalar('SELECT count(*) FROM runs')==0
    assert r.calls().count('fetch')==1,r.calls()
    quiet=[]
    for _ in range(max(100,len(times))):
        t=time.monotonic();r.cli('hook','claude-code','post-tool-use',input=json.dumps({'cwd':str(r.root),'session_id':'review','hook_event_name':'PostToolUse','tool_name':'Read','tool_input':{},'tool_response':{}}).encode())
        quiet.append(1000*(time.monotonic()-t));time.sleep(.02)
    row(probe='B',case='hook-after-import',p95_ms=sorted(quiet)[int(.95*(len(quiet)-1))],max_ms=max(quiet),max_beside_import_ms=max(times))
    for p in peers[1:]:p.cli('stop')
    r.stop();mx,count=lock_max(OUT/'locks.log')
    assert count>50,('lock trace empty',count)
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
def refusals(r):
    with r.db() as db:
        notes=[str(x[0]) for x in db.execute("SELECT value FROM meta WHERE key LIKE 'notes.%' OR key LIKE 'shared-refused:%'")]
        try:why=[x[0] for x in db.execute('SELECT refused FROM import_rekeys')]
        except sqlite3.OperationalError:why=[]
    return ' '.join(n for n in notes if 'refused' in n or 'observations changed' in n or 'could not' in n or 'keyFormat' in n)[-900:],why
def hwm(r):
    try:return int(re.search(r'VmHWM:\s+(\d+)',P(f'/proc/{r.child.pid}/status').read_text())[1])//1024
    except Exception:return None
def probe_c(part=None):
    import copy
    d,remote,export=donor();original=json.loads(gzip.decompress(export.read_bytes()));good=export.read_bytes()
    deep=gzip.compress(b'['*3000000)
    bomb=gzip.compress(b' '*(3<<30),1)
    def hostile(b):
        b['testFiles'][0]['observed']={'observed':['/dev/zero','../../../../etc/passwd','a\0b','x'*200000,'./','']}
        b['testFiles'][0]['closure']['paths']+=['../../etc/passwd']
    # name: (bundle change, raw bytes, does it have to be served?, expected evidence)
    faults={
      'control-unchanged':(None,None,True,None),
      'key-format':(lambda b:b['header'].__setitem__('keyFormat',20),None,False,'keyFormat'),
      'commit':(lambda b:b['header'].__setitem__('commit','0'*40),None,False,'differs'),
      'carry':(lambda b:b['header'].__setitem__('carry',True),None,False,'carry'),
      'key-proof':(lambda b:b['testFiles'][0].__setitem__('key','unproven'),None,False,'unproven'),
      'result-fail':(lambda b:b['results'][0].__setitem__('outcome','fail'),None,False,'refused'),
      'not-gzip':(None,b'bad gzip',False,'refused'),
      'half':(None,good[:len(good)//2],False,'refused'),
      'last-byte-lost':(None,good[:-1],False,'refused'),
      'bit-flip':(None,good[:len(good)//2]+bytes([good[len(good)//2]^1])+good[len(good)//2+1:],False,'refused'),
      'empty':(None,b'',False,'refused'),
      'hostile-paths':(hostile,None,None,None),
      'deep-json':(None,deep,False,'refused'),
      'bomb-3GiB':(None,bomb,False,'refused'),
    }
    failed=[]
    chosen=[(k,v) for i,(k,v) in enumerate(faults.items()) if part is None or i%2==part or k=='control-unchanged']
    for name,(change,raw,serve,why) in (chosen if part!=2 else []):
        b=copy.deepcopy(original);key=b['testFiles'][0]['key']
        if change:change(b)
        install_blob(d,remote,b,raw)
        r=Repo(clone=remote);r.trace();r.start();out={}
        try:
            def seen():
                notes,rek=refusals(r);out.update(notes=notes,rekeys=rek)
                return r.status().get('testFileCounts',{}).get('current',0)==1 if serve else bool(notes or rek)
            wait(seen,60);time.sleep(.5);s=r.status();cur=s.get('testFileCounts',{}).get('current',0)
            assert s['daemon']['state']=='alive' and r.child.poll() is None,'daemon died'
            if serve is not None:assert cur==(1 if serve else 0),('current',cur)
            if why:assert why in out['notes'] or why in out['rekeys'],('refused for another reason',out)
            assert r.scalar('SELECT count(*) FROM runs')==0
            # The daemon must still validate an edit.
            (r.root/'lib.mjs').write_text('export const n=1;\n');r.cli('status','--wait','30000','lib.mjs',timeout=40)
            assert r.status()['knownFailureCounts']['current']>=1,'an edit is no longer checked'
            row(probe='C',fault=name,verdict='ok',hwm_mb=hwm(r),**out)
        except Exception as e:
            failed.append(name);row(probe='C',fault=name,verdict='FAULT',error=repr(e)[:900],alive=r.child.poll(),hwm_mb=hwm(r),log=(r.home/'daemon.log').read_text(errors='replace')[-600:],**out)
        try:r.stop()
        except Exception as e:
            failed.append(name+'-stop');row(probe='C',fault=name,case='stop',error=repr(e)[:300]);r.child.kill();r.child.wait()
        shutil.rmtree(r.home,ignore_errors=True)
    if part in (0,1):
        assert not failed,failed
        return
    install_blob(d,remote,original)
    def case(name,fn):
        try:row(probe='C',fault=name,verdict='ok',**(fn() or {}))
        except Exception as e:failed.append(name);row(probe='C',fault=name,verdict='FAULT',error=repr(e)[:900])
    def vanished():
        r=Repo(clone=remote);r.trace('if test "$1" = fetch; then exit 1; fi');r.start();wait(lambda:'could not fetch' in refusals(r)[0])
        assert r.status().get('testFileCounts',{}).get('current',0)==0;r.stop()
    def hang():
        r=Repo(clone=remote);r.trace('if test "$1" = fetch; then exec sleep 300; fi');r.start();wait(lambda:'fetch' in r.calls());t0=time.monotonic()
        (r.root/'lib.mjs').write_text('export const n=1;\n');r.cli('status','--wait','30000','lib.mjs',timeout=40);edit=time.monotonic()-t0
        assert r.status()['knownFailureCounts']['current']>=1 and edit<8,edit
        assert 'could not fetch' not in refusals(r)[0],'not beside the hang'
        wait(lambda:'could not fetch' in refusals(r)[0],20);total=time.monotonic()-t0;r.stop();return dict(edit_s=edit,given_up_s=total)
    def credential():
        r=Repo(clone=remote);r.trace('echo fake-credential-sentinel >&2');r.start();wait(lambda:r.status()['testFileCounts']['current']==1);r.stop()
        assert r.calls() and 'fake-credential-sentinel' not in (r.home/'daemon.log').read_text(errors='replace')
        assert r.scalar("SELECT count(*) FROM meta WHERE value LIKE '%fake-credential-sentinel%'")==0
    def configured(shared,expect):
        def run():
            r=Repo(clone=remote);r.trace();c=json.loads((r.root/'squeal.config.json').read_text())
            if shared is None:del c['shared']
            else:c['shared']=shared
            (r.root/'squeal.config.json').write_text(json.dumps(c));r.start();time.sleep(6)
            r.git('commit','--allow-empty','-qm','move');time.sleep(3);r.stop();calls=r.calls().split()
            assert calls==expect,calls
            return dict(calls=calls)
        return run
    def removed():
        r=Repo(clone=remote);r.trace('if test "$1" = ls-remote; then exit 1; fi');r.start();wait(lambda:r.calls().count('ls-remote')>=2)
        c=json.loads((r.root/'squeal.config.json').read_text());del c['shared'];(r.root/'squeal.config.json').write_text(json.dumps(c))
        r.cli('status','--wait','20000','squeal.config.json',timeout=30);time.sleep(1);n=len(r.calls().split());time.sleep(4);m=len(r.calls().split());r.stop()
        assert n==m,(n,m);return dict(calls=n)
    case('ref-vanished-at-fetch',vanished);case('fetch-hangs',hang);case('credential-stderr',credential)
    case('no-shared-ref-no-network',configured(None,[]));case('shared-ref-control',configured({'ref':'refs/squeal'},['ls-remote','fetch']))
    case('shared-ref-removed-while-looking',removed)
    assert not failed,failed
def probe_d(shard):
    """A local run that ends while the import is being placed. The CI pass read data.json; the local run fails before it does."""
    rng=random.Random(900+shard);d=Repo(files=0);tests5(d.root);write5(d.root,0,1,False)
    for i in range(400):(d.root/f'y{i}.test.mjs').write_text("import {test} from 'node:test';"+'\n'+''.join(f"test('t{j}',()=>import(['.','data.mjs'].join('/')));\n" for j in range(20)))
    d.git('add','.');d.git('commit','-qm','many');remote=publish_from(d)[1]
    hidden=lost=overlap=0
    for i in range(30):
        r=Repo(clone=remote);r.trace('if test "$1" = fetch; then while test ! -e "$HOME/gate"; do sleep .01; done; fi');r.start();wait(lambda:'fetch' in r.calls())
        (r.root/'lib.mjs').write_text('export const n=3;\n');t0=time.monotonic();delay=rng.random()*.6;time.sleep(delay);(r.home/'gate').touch()
        r.cli('status','--wait','30000','lib.mjs',timeout=40);ran=time.monotonic()-t0
        end=time.monotonic()+25;note=''
        while time.monotonic()<end:
            note=refusals(r)[0]
            if r.scalar('SELECT count(*) FROM imports')==1 or 'observations changed' in note:break
            time.sleep(.05)
        done=time.monotonic()-t0
        for _ in range(3):r.cli('status','--wait','20000','lib.mjs',timeout=30);time.sleep(.3)
        st=file_states(r);imports=r.scalar('SELECT count(*) FROM imports')
        h=st.get('x1',(None,)*3)[:2]!=('fail','current');l=imports==0
        if l:time.sleep(5);l=r.scalar('SELECT count(*) FROM imports')==0
        hidden+=h;lost+=l;overlap+=done>ran
        row(probe='D',shard=shard,trial=i,gate_s=round(delay,3),run_done_s=round(ran,3),import_done_s=round(done,3),x1=st.get('x1'),imports=imports,hidden=h,import_lost=l,note=note[-200:])
        r.stop();shutil.rmtree(r.home,ignore_errors=True)
    row(probe='D',shard=shard,summary=dict(trials=30,hidden=hidden,import_lost=lost,import_ended_after_run=overlap))
def probe_e(kind):
    """E<cand|base>-<trace|hook>: ten worktrees, 47,000 results, release build. The base has no reader: it imports by CLI."""
    who,how=kind[1:].split('-');d,remote,export=donor(files=int(os.environ.get("NF","470")),names=int(os.environ.get("NN","99")))
    r=Repo(clone=remote);r.trace();peers=[r]+[r.peer(i) for i in range(1,10)]
    payload=json.dumps({'cwd':str(r.root),'session_id':'review','hook_event_name':'PostToolUse','tool_name':'Read','tool_input':{},'tool_response':{}}).encode()
    def hook(into):
        t=time.monotonic();r.cli('hook','claude-code','post-tool-use',input=payload);into.append(1000*(time.monotonic()-t));time.sleep(.02)
    def q(v,x):return round(sorted(v)[int(x*(len(v)-1))],1)
    def current():
        try:
            with r.db() as db:return db.execute("SELECT count(*) FROM known_states WHERE validity='current'").fetchone()[0]
        except sqlite3.OperationalError:return 0
    r.start(trace=how=='trace')
    for p in peers[1:]:p.cli('start',ok=[0])
    began=time.monotonic();child=None
    if who=='base':child=subprocess.Popen(['strace','-f','--seccomp-bpf','-ttt','-yy','-e','trace=fcntl','-o',str(OUT/'cli-locks.log'),BIN,'import',str(export)],cwd=r.root,env=r.env)
    during=[];need=10*int(os.environ.get("NF","470"))*(1+int(os.environ.get("NN","99")))
    while current()<need:
        if how=='hook':hook(during)
        else:time.sleep(.25)
        assert time.monotonic()-began<600,('not adopted',current())
    took=time.monotonic()-began
    if child:assert child.wait(60)==0
    quiet=[]
    if how=='hook':
        time.sleep(3)
        for _ in range(200):hook(quiet)
    runs=r.scalar('SELECT count(*) FROM runs')
    for p in peers[1:]:p.cli('stop')
    r.stop();mx=n=None;top=None
    if how=='trace':
        mx,n=lock_max(OUT/'locks.log');assert n>50
        if who=='base': row(probe='cli-lock',mx=lock_max(OUT/'cli-locks.log'))
        trace=r.home/'slices.log'; dst=P(os.environ['RUNNER_TEMP'])/'results'/(os.environ['ORDER']+'-sql.log'); shutil.copyfile(trace,dst)
        for path in OUT.glob('*locks.log'):shutil.copyfile(path,dst.with_name(os.environ['ORDER']+'-'+path.name))
        summary=sorted(trace.read_text().splitlines(),key=lambda x:int(x.split()[0]),reverse=True)
        for owner in ('all','shared' if who=='cand' else 'cli'):
            entries=[s for s in summary if owner=='all' or owner==s.split()[2]]
            row(probe='sql',owner=owner,count=len(entries),top=entries[:3])
    row(probe='E',who=who,how=how,current=need,took_s=round(took,1),runs=runs,fetches=r.calls().count('fetch'),longest_write_ms=mx,writes=n,**(dict(during_p50=q(during,.5),during_p95=q(during,.95),during_max=q(during,1),samples=len(during),quiet_p95=q(quiet,.95),quiet_max=q(quiet,1)) if quiet else {}))
if __name__=='__main__':
    kind=sys.argv[1]
    try:
        if kind.startswith('A'):probe_a(int(kind[1:]))
        elif kind.startswith('E'):probe_e(kind)
        elif kind=='B':probe_b()
        elif kind.startswith('C'):probe_c(int(kind[1:]))
        elif kind.startswith('D'):probe_d(int(kind[1:]))
        else:raise AssertionError('unknown probe '+kind)
    except Exception as e:
        row(probe=kind,error=repr(e));raise

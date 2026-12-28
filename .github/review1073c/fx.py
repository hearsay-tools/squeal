"""Row 032-1073, third review: the fixture. One Fx = one repository of user `host`, one real sshd login `guest`.
Nothing here states a result: every figure is read back from the witness file, the store, git or a plain run."""
import collections,json,os,pathlib,re,shutil,sqlite3,subprocess,time,uuid
NODE='/usr/local/bin/node'
ART=pathlib.Path('/art')
GATES=pathlib.Path('/gates')
KEY='/home/host/.ssh/id'
SSH=['-p','22','-i',KEY,'-o','IdentitiesOnly=yes','-o','StrictHostKeyChecking=no','-o','UserKnownHostsFile=/dev/null','-o','LogLevel=ERROR','-o','BatchMode=yes']

def sh(argv,cwd=None,env=None,timeout=90):
    t=time.monotonic()
    try:
        p=subprocess.run([str(a) for a in argv],cwd=cwd,env=env,capture_output=True,text=True,timeout=timeout)
        return dict(argv=[str(a) for a in argv][-6:],code=p.returncode,out=p.stdout,err=p.stderr,s=round(time.monotonic()-t,2))
    except subprocess.TimeoutExpired as e:
        return dict(argv=[str(a) for a in argv][-6:],code='timeout',out=str(e.stdout or ''),err=str(e.stderr or ''),s=round(time.monotonic()-t,2))

def guest(script,timeout=20):
    """Runs a script as the second user, over the same real ssh that Squeal uses."""
    r=sh(['ssh',*SSH,'guest@127.0.0.1',script],timeout=timeout)
    if r['code']!=0: raise RuntimeError(r)
    return r['out']

LOADER="import {pathToFileURL} from 'node:url';\nexport const load=p=>import(pathToFileURL(p).href);\nexport const answer=()=>1;\n"

class Fx:
    def __init__(s,side,modules,name,config=None,runners='all',pool=True):
        s.side=side;s.id=f'{name}-{side}-{uuid.uuid4().hex[:6]}'
        s.base=pathlib.Path('/home/host')/s.id;s.home=s.base/'home';s.root=s.base/'repo'
        s.gate=GATES/s.id;s.cache=f'/home/guest/{s.id}'
        s.home.mkdir(parents=True);s.gate.mkdir();s.gate.chmod(0o777)
        s.witness=s.gate/'witness.jsonl';s.witness.write_text('');s.witness.chmod(0o666)
        s.modules=modules
        shutil.copytree(modules,s.root,symlinks=True)
        s.env={'PATH':'/usr/local/bin:/usr/bin:/bin','HOME':str(s.home),'USER':'host','LANG':'C.UTF-8','XDG_CONFIG_HOME':str(s.home/'.config'),
               'XDG_STATE_HOME':str(s.home/'.state'),'XDG_CACHE_HOME':str(s.home/'.cache'),'XDG_RUNTIME_DIR':str(s.home/'run'),'GIT_NO_REPLACE_OBJECTS':'1',
               'npm_config_cache':'/home/host/.npm'}
        (s.home/'run').mkdir(mode=0o700)
        if side=='stable': s.cmd=[NODE,'/opt/stable/host/cli/squeal.mjs']
        else:
            s.cmd=[str(ART/side/'squeal')];s.env['SQUEAL_RUNNER_HOST']=str(ART/side/'host/cli/squeal.mjs')
        s.sha=(ART/side/'source-sha.txt').read_text().strip()
        cfg=s.home/'.config/squeal';cfg.mkdir(parents=True)
        entry=dict(provider='ssh',providerConfig=dict(target='guest@127.0.0.1',args=SSH,node=NODE,cache=s.cache),runners=runners,lanes='all',
                   planning='remote',whenLost='not-run',environmentMode='remote-key',start='on-demand',diskCheck=dict(enabled=False))
        if pool:(cfg/'pools.json').write_text(json.dumps(dict(repositories={str(s.root):entry})))
        s.write('squeal.config.json',json.dumps(dict(dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),
            lint=dict(enabled=False),complexity=dict(enabled=False),interrupt=dict(onRegression=False)),**(config or {}))))
        s.write('.gitignore','node_modules\n')
        s.write('lib/load.mjs',LOADER)
        s.calls=[];s.raw=False
    def write(s,rel,text):
        p=s.root/rel;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
    def git(s,*a):
        r=sh(['git','-c','user.name=probe','-c','user.email=probe@example.test',*a],s.root,s.env)
        if r['code']!=0: raise RuntimeError(r)
        return r['out']
    def commit(s):
        s.git('init','-q','-b','main');s.git('add','-A');s.git('commit','-qm','fixture')
    def sq(s,*a,timeout=90):
        r=sh([*s.cmd,*a],s.root,s.env,timeout);s.calls.append(r);return r
    def db(s,sql,args=()):
        f=s.root/'.git/squeal/store.sqlite'
        if not f.exists(): return []
        for _ in range(50):
            try:
                c=sqlite3.connect(f'file:{f}?mode=ro',uri=True,timeout=1)
                try:
                    c.row_factory=sqlite3.Row;return [dict(r) for r in c.execute(sql,args)]
                finally: c.close()
            except sqlite3.OperationalError as e:
                if 'locked' not in str(e) and 'busy' not in str(e): raise
                time.sleep(.05)
        raise RuntimeError('store stays locked')
    def ran(s):
        """What the tests themselves wrote: one row for each execution."""
        return [json.loads(l) for l in s.witness.read_text().splitlines()]
    def stop(s): return sh([*s.cmd,'stop'],s.root,s.env,30)
    def clean(s):
        """Only this row's own folders, each with a unique name made above."""
        assert s.id and s.base.name==s.id
        shutil.rmtree(s.base,ignore_errors=True);shutil.rmtree(s.gate,ignore_errors=True)
        try: guest(f'rm -rf -- "/home/guest/{s.id}"')
        except Exception: pass

def say(fx,file,extra=''):
    """Test-side: appends who ran it, where, and what it saw."""
    return (f"const say=(phase,more={{}})=>appendFileSync({json.dumps(str(fx.witness))},JSON.stringify({{file:{json.dumps(file)},phase,user:process.env.PROBE_PLAIN?'plain':userInfo().username,"
            f"cwd:process.cwd(),at:Date.now(),...more}})+'\\n');\n")

def verdicts(fx,files,wait=40000):
    """Squeal's own answer for the files once it settles: state, verdict and the reason if there is none."""
    r=fx.sq('status','--wait',str(wait),'--json',*files,timeout=wait/1000+30)
    try: p=json.loads(r['out'])
    except ValueError: raise RuntimeError(dict(status=r))
    why={u['testFile']['path']:u.get('reason') for u in (p.get('unknownTestFiles') or {}).get('files',[])}
    rows={t['path']:dict(state=t['state'],verdict=t.get('verdict'),reason=why.get(t['path'])) for t in p.get('wait',{}).get('testFiles',[])}
    return rows,p

def quiet(fx,files,wait=40000):
    """The answer that stands: twice the same, 0.8 s apart, with no run open and no new execution between."""
    by=time.monotonic()+90
    rows,p=verdicts(fx,files,wait)
    while time.monotonic()<by:
        n=len(fx.ran());time.sleep(.8)
        again,p=verdicts(fx,files,wait)
        if again==rows and p.get('runsOpen')==0 and len(fx.ran())==n and all(v['state']!='pending' for v in again.values()): return rows,p
        rows=again
    raise RuntimeError(dict(neverQuiet=rows,tail=fx.calls[-1]))

def plain(fx,files,bin='vitest',root=None):
    """The judge: the project's own runner, as `host`, on the files that stand in the worktree now."""
    root=root or fx.root;out=fx.gate/f'plain-{uuid.uuid4().hex[:6]}.json'
    env=dict(fx.env,PROBE_PLAIN='1')
    r=sh([root/f'node_modules/.bin/{bin}','run','--reporter=json',f'--outputFile={out}',*files],root,env,90)
    d=json.loads(out.read_text());out.unlink()
    got={os.path.relpath(t['name'],root):('pass' if t['status']=='passed' else 'fail') for t in d['testResults']}
    if set(got)!=set(files): raise RuntimeError(dict(plain=r,got=got))
    return got

def stored(fx):
    """What the store has under the key that is current now, for each check."""
    return fx.db("select c.test_path path,c.full_name name,r.outcome,r.run_id from test_file_keys k join checks c on c.test_path=k.path and c.project=k.project join results r on r.check_id=c.id and r.key=k.key")

def out(name,rows):
    p=pathlib.Path('/evidence')/f'{name}.jsonl'
    with p.open('a') as f:
        for r in rows: f.write(json.dumps(r)+'\n')

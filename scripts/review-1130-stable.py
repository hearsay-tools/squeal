"""Actual stable and native daemons on private GitHub-runner fixtures."""
import hashlib,json,os,pathlib,sqlite3,subprocess,tempfile,time
native=os.environ['SQUEAL_BIN'];node=os.environ['SQUEAL_NODE']
stable=[node,'/tmp/review-stable/plugins/claude-code/dist/cli/squeal.mjs']

def command(args,cwd,env,timeout=30):
    return subprocess.run(args,cwd=cwd,env=env,capture_output=True,text=True,timeout=timeout)

for order in ['native-first','stable-first']:
    with tempfile.TemporaryDirectory(prefix='review-mixed-') as tmp:
        home=pathlib.Path(tmp);repo=home/'repo';repo.mkdir()
        env=dict(os.environ,HOME=tmp,XDG_CONFIG_HOME=str(home/'config'),XDG_RUNTIME_DIR=str(home/'runtime'),XDG_CACHE_HOME=str(home/'cache'))
        (home/'runtime').mkdir(mode=0o700)
        def git(*args):
            p=command(['git','-c','user.name=probe','-c','user.email=probe@example.invalid',*args],repo,env)
            assert p.returncode==0,p.stderr
        git('init','-q')
        (repo/'.gitignore').write_text('node_modules/\n')
        config={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'nodeTest':[{'name':'app','node':os.environ['SQUEAL_PEER_NODE'],'include':['*.test.mjs']}]}
        (repo/'squeal.config.json').write_text(json.dumps(config))
        for i in range(12):
            (repo/f'{i}.test.mjs').write_text("import test from 'node:test';import {appendFileSync} from 'node:fs';test('works',async()=>{appendFileSync('../starts',import.meta.dirname+'\\n');await new Promise(r=>setTimeout(r,300));});")
        git('add','.');git('commit','-qm','files');git('worktree','add','-q','--detach','../peer')
        peer=home/'peer'
        for p in [repo,peer]:(p/'node_modules').mkdir()
        items=[([native],repo),(stable,peer)]
        if order=='stable-first':items.reverse()
        began=time.monotonic()
        try:
            for cli,root in items:
                out=command([*cli,'start'],root,env)
                print(f'RAW_MIXED_START order={order} native={cli==[native]} exit={out.returncode} stdout={out.stdout.strip()!r} stderr={out.stderr.strip()!r}',flush=True)
                assert out.returncode==0
                deadline=time.monotonic()+15
                while not (home/'starts').exists() and time.monotonic()<deadline:time.sleep(.02)
            ids=[hashlib.sha256(str(p.resolve()).encode()).hexdigest()[:16] for p in [repo,peer]]
            counts=[]
            deadline=time.monotonic()+90
            while time.monotonic()<deadline:
                try:
                    with sqlite3.connect(f'file:{repo}/.git/squeal/store.sqlite?mode=ro',uri=True) as db:
                        counts=[db.execute("SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.kind='file' AND s.validity='current' AND s.outcome='pass'",[i]).fetchone()[0] for i in ids]
                except sqlite3.Error:counts=[]
                if counts==[12,12]:break
                time.sleep(.1)
            starts=(home/'starts').read_text().splitlines() if (home/'starts').exists() else []
            print(f'RAW_MIXED order={order} current={counts} expected=[12,12] starts={len(starts)} lower_bound=12 elapsed_ms={int((time.monotonic()-began)*1000)}',flush=True)
            assert counts==[12,12]
        finally:
            for cli,root in reversed(items):
                try:command([*cli,'stop'],root,env)
                except subprocess.TimeoutExpired:pass

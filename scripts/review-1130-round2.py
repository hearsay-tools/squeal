"""Shipping native daemon, private disposable clone, explicit SIGKILL and restart."""
import hashlib,json,os,pathlib,random,signal,sqlite3,subprocess,tempfile,time,traceback
binary=os.environ['SQUEAL_BIN'];node=os.environ['SQUEAL_PEER_NODE']
shard=int(os.environ.get('REVIEW_SHARD','0'));count=int(os.environ.get('REVIEW_COUNT','50'))
rng=random.Random(0x113002+shard)
totals=dict(series=0,files=0,never_run=0,unsettled=0,false_pass=0,orphan_claim=0,harness=0,starts=0,kills=0,stops=0,restarts=0,edits=0)
def live(pid):
    try:return pathlib.Path(f'/proc/{pid}/stat').read_text().rsplit(')',1)[1].split()[0] not in ['Z','X']
    except (OSError,IndexError):return False

def daemons(common):
    found=[]
    for p in pathlib.Path('/proc').iterdir():
        if not p.name.isdigit():continue
        try:a=p.joinpath('cmdline').read_bytes().split(b'\0')
        except OSError:continue
        if str(common).encode() in a and any(x.startswith(b'--serve-live') for x in a):found.append(int(p.name))
    return found

for serial in range(shard*count,(shard+1)*count):
    with tempfile.TemporaryDirectory(prefix='review-1130-r2-') as tmp:
        home=pathlib.Path(tmp);repo=home/'repo';repo.mkdir();n=rng.randint(2,4);files=2
        env=dict(os.environ,HOME=tmp,XDG_CONFIG_HOME=str(home/'config'),XDG_RUNTIME_DIR=str(home/'runtime'),XDG_CACHE_HOME=str(home/'cache'))
        (home/'runtime').mkdir(mode=0o700)
        roots=[repo]+[home/f'peer-{i}' for i in range(1,n)]
        ids=[hashlib.sha256(str(p.resolve()).encode()).hexdigest()[:16] for p in roots]
        dbpath=repo/'.git/squeal/store.sqlite';versions=[[0]*files for _ in roots]
        def cli(root,*args):
            p=subprocess.run([binary,*args],cwd=root,env=env,capture_output=True,text=True,timeout=30)
            if p.returncode!=0:raise RuntimeError(('cli',args,p.returncode,p.stdout[-1000:],p.stderr[-1000:]))
            return p
        def git(*args):
            p=subprocess.run(['git','-c','user.name=probe','-c','user.email=probe@example.invalid',*args],cwd=repo,env=env,capture_output=True,text=True)
            assert p.returncode==0,p.stderr
        def body(file,version):
            return f"""import test from 'node:test';import {{appendFileSync,existsSync,readFileSync}} from 'node:fs';import {{createHash}} from 'node:crypto';
import {{setTimeout}} from 'node:timers/promises';
test('works',async()=>{{const row={{root:import.meta.dirname.split('/').pop(),file:{file},version:{version},pid:process.pid,digest:createHash('sha256').update(readFileSync(new URL(import.meta.url))).digest('hex')}};
appendFileSync('../starts',JSON.stringify(row)+'\\n');
while(!existsSync('../release'))await setTimeout(10);
await setTimeout({rng.randint(5,70)});
appendFileSync('../ends',JSON.stringify(row)+'\\n');}});
"""
        # Same bytes in every worktree initially; each edit's bytes stay local.
        bodies=[body(f,0) for f in range(files)]
        def rows(path):
            try:return [json.loads(s) for s in path.read_text().splitlines()]
            except FileNotFoundError:return []
        def query(sql,args=()):
            try:
                with sqlite3.connect(f'file:{dbpath}?mode=ro',uri=True,timeout=1) as db:return db.execute(sql,args).fetchall()
            except sqlite3.Error:return []
        def pending():return query("SELECT worktree_id,path,key FROM test_file_keys WHERE pending='running'")
        def wait(predicate,seconds=15):
            deadline=time.monotonic()+seconds
            while time.monotonic()<deadline:
                if predicate():return True
                time.sleep(.02)
            return False
        began=time.monotonic();killed_rows=0;never=unsettled=false=orphan=0;fault=None
        try:
            git('init','-q')
            (repo/'.gitignore').write_text('node_modules/\n')
            config={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'runner':{'timeoutMs':60000},'nodeTest':[{'name':'app','node':node,'include':['*.test.mjs']}]}
            (repo/'squeal.config.json').write_text(json.dumps(config))
            for f in range(files):(repo/f'{f}.test.mjs').write_text(bodies[f])
            git('add','.');git('commit','-qm','files')
            for root in roots[1:]:git('worktree','add','-q','--detach',str(root))
            for root in roots:(root/'node_modules').mkdir()
            order=list(range(n));rng.shuffle(order)
            for i in order:cli(roots[i],'start')
            assert wait(lambda:bool(rows(home/'starts')) and bool(pending())), 'no initial claim'
            time.sleep(rng.uniform(0,.15))
            # Keep one observed claimant alive while deliberately stopping a sibling.
            owner=pending()[0][0];stop=rng.choice([i for i in range(n) if ids[i]!=owner])
            edit=rng.randrange(n);file=rng.randrange(files)
            (roots[edit]/f'{file}.test.mjs').write_text(body(file,1));versions[edit][file]=1;totals['edits']+=1
            cli(roots[stop],'stop','--until-start');totals['stops']+=1
            assert wait(lambda:bool(pending())), 'no claim remains at kill'
            owners=daemons(repo/'.git');assert len(owners)==1,owners
            oldpid=owners[0]
            # The edit can cancel a tier during the /proc scan. Observe its replacement
            # after that scan, and signal immediately after the positive SQL snapshot.
            claim_deadline=time.monotonic()+15
            killed_rows=len(pending())
            while not killed_rows and time.monotonic()<claim_deadline:
                time.sleep(.02);killed_rows=len(pending())
            assert killed_rows>0, 'no claim after edit cancellation settled'
            os.kill(oldpid,signal.SIGKILL);assert wait(lambda:not live(oldpid)), 'daemon survived SIGKILL';totals['kills']+=1
            # Stop the fixture's now-orphaned test children; never signal an unrecorded pid.
            for row in rows(home/'starts'):
                if live(row['pid']):
                    try:os.kill(row['pid'],signal.SIGKILL)
                    except ProcessLookupError:pass
            time.sleep(rng.uniform(0,.1))
            if rng.randrange(2):
                edit=rng.randrange(n);file=rng.randrange(files)
                (roots[edit]/f'{file}.test.mjs').write_text(body(file,2));versions[edit][file]=2;totals['edits']+=1
            (home/'release').write_text('')
            rng.shuffle(order)
            for i in order:cli(roots[i],'start');totals['restarts']+=1
            # A ready file needs current state, no debt, and a passing result at its actual key.
            sql="""SELECT k.worktree_id,k.path,k.key,k.pending,s.outcome,s.validity,r.worktree_id,r.run_id
            FROM test_file_keys k JOIN checks c ON c.project=k.project AND c.test_path=k.path AND c.kind='file'
            LEFT JOIN known_states s ON s.worktree_id=k.worktree_id AND s.check_id=c.id
            LEFT JOIN results r ON r.check_id=c.id AND r.key=k.key"""
            def settled():
                data=query(sql)
                return len(data)==n*files and all(pending is None and outcome=='pass' and validity=='current' and producer and run for _,_,_,pending,outcome,validity,producer,run in data)
            complete=wait(settled,30)
            data=query(sql);ends=rows(home/'ends');starts=rows(home/'starts')
            trusted={(e['file'],e['version'],e['digest'],ids[[p.name for p in roots].index(e['root'])]) for e in ends}
            for i in range(n):
                for f in range(files):
                    item=next((x for x in data if x[0]==ids[i] and x[1]==f'{f}.test.mjs'),None)
                    digest=hashlib.sha256((roots[i]/f'{f}.test.mjs').read_bytes()).hexdigest()
                    if not any(t[:3]==(f,versions[i][f],digest) for t in trusted):never+=1
                    if item is None or item[3] is not None or item[5]!='current':unsettled+=1;continue
                    if item[4]=='pass' and (not item[6] or (f,versions[i][f],digest,item[6]) not in trusted):false+=1
                snapshot=json.loads(cli(roots[i],'status','--json').stdout)
                header=snapshot.get('header',snapshot)
                if header.get('testFileCounts',{}).get('current')!=files:
                    print('RAW_R2_STATUS '+json.dumps(dict(series=serial,root=i,snapshot=snapshot),sort_keys=True),flush=True)
            orphan=len(pending())
            if not complete or never or unsettled or false or orphan:
                print('RAW_R2_DETAIL '+json.dumps(dict(series=serial,versions=versions,rows=data,starts=starts,ends=ends,waits=query("SELECT key,value FROM meta WHERE key LIKE 'claim-wait:%'"),runs=query("SELECT id,worktree_id,ended_at,end_state FROM runs"))),flush=True)
            totals['files']+=n*files;totals['never_run']+=never;totals['unsettled']+=unsettled;totals['false_pass']+=false;totals['orphan_claim']+=orphan;totals['starts']+=len(starts);totals['series']+=1
            print(f'RAW_R2 series={serial} roots={n} files={files} complete={complete} killed_claims={killed_rows} never_run={never} unsettled={unsettled} false_pass={false} orphan_claim={orphan} starts={len(starts)} ends={len(ends)} elapsed_ms={int((time.monotonic()-began)*1000)}',flush=True)
        except Exception as e:
            totals['harness']+=1;fault=repr(e);print(traceback.format_exc(),flush=True)
            print(f'RAW_R2_ERROR series={serial} error={fault}',flush=True)
        finally:
            for root in roots:
                if root.exists():
                    try:cli(root,'stop','--until-start')
                    except Exception:pass
            for pid in daemons(repo/'.git'):
                try:os.kill(pid,signal.SIGKILL)
                except ProcessLookupError:pass
        if fault:break
print('RAW_R2_TOTAL '+json.dumps(totals,sort_keys=True),flush=True)
assert totals['harness']==0 and totals['series']==count and totals['never_run']==0 and totals['unsettled']==0 and totals['false_pass']==0 and totals['orphan_claim']==0,totals

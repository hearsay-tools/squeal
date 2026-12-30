"""Independent row 1165 shipping watcher/selection/performance probe.
No store connection survives a sample: --read runs in a separate process.
"""
import concurrent.futures as cf
import hashlib, json, os, random, shutil, sqlite3, subprocess as sp, sys, tempfile, time, uuid
from pathlib import Path

if sys.argv[1] == '--read':
    p=Path(sys.argv[2]); wt=sys.argv[3]
    try:
        with sqlite3.connect(f'file:{p}?mode=ro', uri=True, timeout=.5) as d:
            rows=d.execute('select project,path,key,pending from test_file_keys where worktree_id=? order by project,path',(wt,)).fetchall()
            ref=d.execute("select value from meta where key=?",('refined.'+wt,)).fetchone()
        print(json.dumps({'rows':rows,'refined':ref}))
    except sqlite3.Error as e: print(json.dumps({'error':str(e)}))
    sys.exit()

version,topology,mode=sys.argv[1:4]; topology=int(topology)
base=Path(os.environ['TMPDIR']).resolve(); output=Path(os.environ['PROBE_OUTPUT']).resolve(); output.mkdir(parents=True,exist_ok=True)
source=Path(os.environ['PROBE_SOURCE']).resolve(); script=Path(__file__).resolve()
cli=json.loads(os.environ['PROBE_CLI']); stable=version=='stable'
log=(output/'commands.jsonl').open('a'); answers=(output/'answers.jsonl').open('a')
now=time.monotonic
workspace=Path(tempfile.mkdtemp(prefix='row1165-',dir=base))
env=os.environ.copy(); env['GIT_NO_REPLACE_OBJECTS']='1'; env['SQUEAL_NO_UPDATE']='1'
for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_CACHE_HOME','XDG_STATE_HOME','XDG_RUNTIME_DIR','TMPDIR']:
    p=workspace/key.lower(); p.mkdir(); env[key]=str(p)
env['SQUEAL_RUNNER_HOST']=str(source/'plugins/claude-code/dist/cli/runner-host.mjs' if version in ('beta254','candidate') else source/'plugins/claude-code/dist/cli/squeal.mjs')
# Avoid inherited project routing; retain only our isolated paths and runtime.
for key in list(env):
    if key.startswith(('HSQ_','CEZ_')): env.pop(key)
def clean(value): return str(value).replace(str(workspace),'<scratch>').replace(str(base),'<temporary>').replace(str(source),'<candidate>')
def emit(v):
    text=clean(json.dumps(v)); print(text,flush=True); answers.write(text+'\n'); answers.flush()
def call(root,args,timeout=45,body=None,record=True):
    start=now()
    try:
        p=sp.run([str(x) for x in args],cwd=root,env=env,input=body,text=True,capture_output=True,timeout=timeout)
        v={'rc':p.returncode,'out':p.stdout,'err':p.stderr,'ms':round((now()-start)*1000,2)}
    except sp.TimeoutExpired as e:
        v={'rc':124,'out':str(e.stdout or ''),'err':str(e.stderr or ''),'ms':round((now()-start)*1000,2)}
    if record:
        log.write(clean(json.dumps({'argv':list(map(str,args)),**v}))+'\n'); log.flush()
    return v

def git(root,*args):
    p=call(root,['git',*args]); assert p['rc']==0,p; return p['out'].strip()
def status(root,*args):
    p=call(root,[*cli,'status',*args,'--json'],timeout=38)
    try: p['json']=json.loads(p['out'])
    except ValueError: p['json']={}
    return p

def read(root):
    wt=hashlib.sha256(str(root.resolve()).encode()).hexdigest()[:16]
    gd=Path(git(root,'rev-parse','--git-common-dir')); gd=gd if gd.is_absolute() else root/gd
    p=call(root,[sys.executable,str(script),'--read',str(gd/'squeal/store.sqlite'),wt],record=False)
    try: return json.loads(p['out'])
    except ValueError: return {'error':'reader did not return JSON'}

def membership(root): return [(r[0],r[1]) for r in read(root).get('rows',[])]
def hook(root,event,session,paths=()):
    if event=='session-start': kind='SessionStart'
    elif event=='user-prompt-submit': kind='UserPromptSubmit'
    else: kind='PostToolBatch'
    body=dict(session_id=session,transcript_path='/dev/null',cwd=str(root),hook_event_name=kind,source='startup')
    if paths: body['tool_calls']=[dict(tool_name='Edit',tool_input=dict(file_path=str(root/p)),tool_response=dict(success=True)) for p in paths]
    if stable: args=['node',str(source/'plugins/claude-code/dist'/f'{event}.mjs')]
    else: args=[*cli,'hook','claude-code',event]
    return call(root,args,body=json.dumps(body))

def test_text(i,n=0):
    return f"import {{test,expect}} from 'vitest'; import {{value}} from './s{i}.js'; test('works',()=>expect(value).toBe(1));\n// save {n}\n"
def setup():
    root=workspace/'repo'; root.mkdir(); git(root,'init','-q')
    git(root,'config','user.name','Probe'); git(root,'config','user.email','probe@example.invalid')
    (root/'node_modules').symlink_to(source/'node_modules',target_is_directory=True)
    (root/'.gitignore').write_text('node_modules\n')
    (root/'package.json').write_text('{"name":"inventory-probe","type":"module","private":true}')
    (root/'squeal.config.json').write_text(json.dumps({'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'},'runner':{'tierSize':4}}))
    (root/'vitest.config.js').write_text("export default {test:{include:['*.test.js'],maxWorkers:2,isolate:false}};\n")
    for i in range(2622):
        (root/f's{i}.js').write_text('export const value = 1;\n'); (root/f't{i}.test.js').write_text(test_text(i))
    git(root,'add','.'); git(root,'commit','-qm','seed'); git(root,'branch','normal')
    git(root,'switch','-qc','other')
    git(root,'mv','t2600.test.js','moved2600.test.js'); git(root,'commit','-qam','alternate listing')
    git(root,'switch','-q','normal')
    roots=[root]
    for i in range(1,topology):
        p=workspace/f'wt{i}'; git(root,'worktree','add','-q','--detach',str(p),'normal'); (p/'node_modules').symlink_to(source/'node_modules',target_is_directory=True); roots.append(p)
    return roots

def fresh(root,n):
    # Fresh store's real runner listing, same working files. Baseline policy
    # only suppresses execution; it does not change runner include/exclude.
    oracle=workspace/f'oracle{n}'; shutil.copytree(root,oracle,ignore=shutil.ignore_patterns('.git','node_modules'))
    (oracle/'node_modules').symlink_to(source/'node_modules',target_is_directory=True)
    policy=json.loads((oracle/'squeal.config.json').read_text()); policy['baseline']={'onStart':'lookup-only'}; (oracle/'squeal.config.json').write_text(json.dumps(policy))
    git(oracle,'init','-q'); git(oracle,'add','.'); git(oracle,'-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','oracle')
    p=call(oracle,[*cli,'start'],timeout=80); emit({'oracleStart':n,'rc':p['rc']})
    deadline=now()+30; rows=[]; state={}
    while now()<deadline:
        state=status(oracle)['json']; rows=membership(oracle)
        if state.get('testFilesListed',True) and not state.get('runnerPartPending',False) and rows: break
        time.sleep(.15)
    call(oracle,[*cli,'stop'],timeout=50)
    digest=hashlib.sha256(json.dumps(rows).encode()).hexdigest()
    shutil.rmtree(oracle)
    return rows,digest,state

def complete(v): return 'revision' in v and v.get('testFilesListed',True) and not v.get('runnerPartPending',False)

def observe(root,expected,deadline):
    samples=[]; settled=False
    while now()<deadline:
        v=status(root); db=read(root); rows=[(r[0],r[1]) for r in db.get('rows',[])]; s=v['json']
        sample=dict(ms=round(now()*1000),rows=len(rows),keyed=sum(r[2] is not None for r in db.get('rows',[])),refined=db.get('refined'),revision=s.get('revision'),listed=s.get('testFilesListed'),pending=s.get('runnerPartPending'),counts=s.get('testFileCounts'),complete=complete(s),same=rows==expected)
        if not samples or {k:x for k,x in sample.items() if k!='ms'}!={k:x for k,x in samples[-1].items() if k!='ms'}: samples.append(sample)
        if rows==expected and complete(s): settled=True; break
        time.sleep(.15)
    return settled,samples

roots=[]; sessions={}; failures=0
try:
    emit({'version':version,'topology':topology,'mode':mode,'binary':call(workspace,[*cli,'--version'])})
    roots=setup()
    pool=cf.ThreadPoolExecutor(12)
    import threading
    sampling=threading.Event(); observations=[]
    def monitor(root):
        while not sampling.is_set():
            snap=status(root); db=read(root); rows=db.get('rows',[]); expected=len(list(root.glob('*.test.js')))
            row=dict(monitor=True,at=now(),membershipDigest=hashlib.sha256(json.dumps([(r[0],r[1]) for r in rows]).encode()).hexdigest(),refined=db.get('refined'),root=root.name,rows=len(rows),disk=expected,listed=complete(snap['json']),revision=snap['json'].get('revision'),pending=snap['json'].get('runnerPartPending'),counts=snap['json'].get('testFileCounts'))
            observations.append(row)
            emit(row)
            time.sleep(.2)
    monitors=[]
    for root in roots:
        started=call(root,[*cli,'start'],timeout=90)
        emit({'start':root.name,**started})
        assert started['rc']==0, 'probe setup: daemon did not start'
        sessions[root]=str(uuid.uuid4()); emit({'register':root.name,**hook(root,'session-start',sessions[root])})
    for root in roots:
        thread=threading.Thread(target=monitor,args=(root,),daemon=True); thread.start(); monitors.append(thread)
    rng=random.Random(1165)
    if mode=='watch':
        # Exactly 100 bursts per topology/version. The first is immediate;
        # every tenth burst repeats the five-save 500ms control pattern.
        offset=int(os.environ.get('PROBE_OFFSET','0'))
        for n in range(offset,offset+int(os.environ.get('PROBE_BURSTS','100'))):
            root=roots[n%len(roots)]; count=5 if n%10==0 else 2+n%11
            gaps=[500 if n%10==0 else rng.randint(50,800) for _ in range(count-1)]
            jobs=[]; edits=[]; start=now()
            for k in range(count):
                if k: time.sleep(gaps[k-1]/1000)
                i=(n*13+k)%200; path=f't{i}.test.js'; kind='test'
                # Preserve all five-save controls as plain test saves.
                if n%10 and k==0:
                    variant=n%7
                    if variant==0:
                        path=f's{i}.js'; kind='source'; (root/path).write_text(f'export const value = 1;\n// {n}\n')
                    elif variant==1:
                        path=f'new{n}.test.js'; kind='new'; (root/path).write_text(test_text(i,n))
                    elif variant==2:
                        path=f't{2100+n}.test.js'; kind='delete'; (root/path).unlink(missing_ok=True)
                    elif variant==3:
                        old=root/f't{2300+n}.test.js'; path=f'renamed{n}.test.js'; kind='rename'; old.rename(root/path)
                    elif variant==4:
                        path='vitest.config.js'; kind='config'; (root/path).write_text(f"export default {{test:{{include:['*.test.js'],maxWorkers:2,isolate:false}}}};\n// {n}\n")
                    elif variant==5:
                        # HEAD changes during the burst without discarding dirt.
                        branch=git(root,'branch','--show-current'); target='other' if branch!='other' else 'normal'; git(root,'switch','-q','--ignore-other-worktrees',target); kind='branch'; path='t2600.test.js'
                    else: (root/path).write_text(test_text(i,n+1))
                else: (root/path).write_text(test_text(i,n+1))
                edits.append({'kind':kind,'path':path}); jobs.append(pool.submit(hook,root,'post-tool-batch',sessions[root],[path]))
            saved=now(); expected,digest,oracle=fresh(root,n)
            okay,samples=observe(root,expected,saved+30)
            history=[x for x in observations if x['root']==root.name and saved<=x['at']<=saved+30]
            okay=okay or any(x['listed'] and x['membershipDigest']==digest for x in history)
            samples.extend([dict(monitorSample=True,**x) for x in history if x['listed'] and x['membershipDigest']==digest][:1])
            hooks=[j.result()['rc'] for j in jobs]
            result=dict(burst=n,root=root.name,size=count,gaps=gaps,edits=edits,oracleRows=len(expected),oracleDigest=digest,oracleListed=complete(oracle),elapsedMs=round((now()-saved)*1000),same=okay,samples=samples,hooks=hooks)
            emit(result)
            if not okay or any(s.get('complete') and not s.get('same') for s in samples): failures+=1
            # No retries after failed evidence; the next planned burst is kept.
    elif mode=='honesty':
        root=roots[0]
        # Query during ongoing first-part scans; retain every complete response.
        for n in range(int(os.environ.get('PROBE_HONESTY_BURSTS','20'))):
            jobs=[]
            for i in range(1,7):
                (root/f't{i}.test.js').write_text(test_text(i,n+1)); jobs.append(pool.submit(hook,root,'post-tool-batch',sessions[root],[f't{i}.test.js']))
                time.sleep(.05 if n%2 else .5)
                db=read(root); rows=db.get('rows',[]); snapshot=status(root,'s2000.js'); wait=status(root,'--wait','1','s2000.js')
                prompt=hook(root,'user-prompt-submit',sessions[root]); run=call(root,[*cli,'run','tests','t2000.test.js','--wait','1'],timeout=20)
                emit({'honesty':n,'save':i,'rows':len(rows),'refined':db.get('refined'),'status':snapshot,'wait':wait,'prompt':prompt,'run':run})
            for job in jobs: job.result()
    elif mode=='timing':
        root=roots[0]; emit({'baseline':status(root,'--wait','120000','.')})
        for n in range(int(os.environ.get('PROBE_TIMING_EDITS','30'))):
            i=n%10; start=now(); (root/f't{i}.test.js').write_text(test_text(i,n+1)); h=hook(root,'post-tool-batch',sessions[root],[f't{i}.test.js']); result=status(root,'--wait','30000',f't{i}.test.js')
            emit({'edit':n,'elapsedMs':round((now()-start)*1000,2),'hookMs':h['ms'],'status':result})
    sampling.set()
    for thread in monitors: thread.join(timeout=45)
    emit({'monitorMismatches':[x for x in observations if x['listed'] and x['rows']!=x['disk']]})
    emit({'summary':True,'version':version,'topology':topology,'failures':failures})
finally:
    if 'sampling' in globals(): sampling.set()
    if 'monitors' in globals():
        for thread in monitors: thread.join(timeout=45)
    for root in roots: emit({'stop':root.name,**call(root,[*cli,'stop'],timeout=60)})
    log.close(); answers.close(); shutil.rmtree(workspace)

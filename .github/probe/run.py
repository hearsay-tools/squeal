import sys,os,time,pathlib,subprocess as sp,sqlite3,json,tempfile,shutil,re,collections
P=pathlib.Path
top=P(os.environ['TMPDIR']); label,mode,seconds=sys.argv[1:]; seconds=int(seconds)
base=P(tempfile.mkdtemp(prefix=label+'-',dir=top))
roots=[base/x for x in ('producer','idle','edit')]; root=roots[0]
home=base/'home'; home.mkdir(); tmp=base/'tmp'; tmp.mkdir()
trace=top/'probe.log'; trace.write_text(''); bundle=P.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'
sq=top/('stable/plugins/claude-code/bin/squeal' if label=='stable' else label)
env=dict(HOME=str(home),PATH=os.environ['PATH'],TMPDIR=str(tmp),GIT_NO_REPLACE_OBJECTS='1',PROBE=str(trace),SQUEAL_RUNNER_HOST=str(bundle),RAYON_NUM_THREADS='2',TOKIO_WORKER_THREADS='2')
if label=='stable':env.update(NODE_OPTIONS='--require='+str(top/'hook.cjs'))

def run(r,*args,ok=True,input=None):
    c=sp.run(args,cwd=r,env=env,input=input,capture_output=True,text=True,timeout=100)
    if c.returncode and ok: raise Exception((args[1],c.returncode,c.stderr[:280]))
    return (c.stdout+c.stderr).strip()
def git(r,*args):return run(r,'git','-c','user.name=probe','-c','user.email=test@example.com',*args)

root.mkdir(); git(root,'init','-q')
if mode=='fixture':
    (root/'.gitignore').write_text('node_modules/\n.tmp/\n')
    (root/'package.json').write_text('{"type":"module"}')
    (root/'vitest.config.mjs').write_text('export default {test:{include:["*.test.mjs"],maxWorkers:1}}')
    (root/'squeal.config.json').write_text('{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}')
    light='import {it} from "vitest"; it("ok",()=>{});\n'
    for i in range(220): (root/f'f{i}.test.mjs').write_text(light)
    test='f1.test.mjs'
    (root/test).write_text(light+'''import fs from 'node:fs';it('read',()=>{fs.readFileSync('real');let dir='.tmp/bare-'+Math.random(); fs.existsSync('.tmp/link/'+dir);fs.readFileSync('.tmp/item');fs.existsSync(dir);fs.existsSync(dir+'/vitest.config.mjs');try{fs.readdirSync(dir+'/app/')}catch{}});''')
    (root/'real').write_text('one')
else:
    run(root,'cp','-a',str(top/'source')+'/.','.')
    if mode=='slim':
        for folder in ['docs','bench','rust']:
            shutil.rmtree(root/folder)
        config=root/'squeal.config.json'
        cfg=json.loads(config.read_text());cfg['complexity']['enabled']=False;config.write_text(json.dumps(cfg))
    test='test/runners/vitest/filters-from.test.ts'
git(root,'add','-f','.'); git(root,'commit','-qm','first')
for r in roots[1:]:git(root,'worktree','add','--detach',str(r))
for r in roots:
    if mode=='fixture':
        (r/'node_modules').mkdir(); (r/'node_modules/vitest').symlink_to((P.cwd()/'node_modules/vitest').resolve())
        (r/'.tmp').mkdir(); (r/'.tmp/link').symlink_to(home); (r/'.tmp/item').write_text('input')
    else:
        sp.run(['pnpm','install','--frozen-lockfile','--offline','--ignore-scripts'],cwd=r,check=True,stdout=sp.DEVNULL,timeout=60)
store=root/'.git/squeal/store.sqlite'

def stat(p):
    st=(p/'stat').read_text().rsplit(') ',1)[1].split()
    io=dict(x.split(': ') for x in (p/'io').read_text().splitlines())
    return [int(st[11])+int(st[12]),int(st[13])+int(st[14]),int(io['rchar']),int(io['wchar'])]
def show():return q('select substr(worktree_id,1,6),count(*),sum(key is null) from test_file_keys group by 1')
latest={}
def hints():
    out={}
    for p in pids:
        try: dlist=list((p/'task').iterdir())
        except (FileNotFoundError,ProcessLookupError):continue
        for d in dlist:
            try:
                name=(d/'comm').read_text().strip()
                if name.startswith('engine-'):name=trees.get(name[7:13],name)
                out[d.name]=(name,stat(d))
            except (FileNotFoundError, ProcessLookupError):pass
    return out

def profile():
    after=hints(); grouped=collections.defaultdict(lambda:[0,0,0,0]); counters=collections.Counter(); spends=collections.Counter(); per=collections.defaultdict(collections.Counter); rows=collections.Counter(); tables=collections.Counter()
    for tid,(name,ticks) in after.items():
        if tid not in threads:continue
        grouped[name]=[a+b-c for a,b,c in zip(grouped[name],ticks,threads[tid][1])]
    print('thread delta', sorted(grouped.items(),key=lambda x:-x[1][0])[:16]); print('roots delta',[b-a for a,b in zip(initial_roots,roots_only)])
    for line in trace.read_text().splitlines():
        if line.startswith('tables '):tables.update(json.loads(line[7:]))
        if line.startswith('sql '):
            job,n=line[4:].rsplit(' ',1); rows[job]+=int(n)
        if not line.startswith('cpu '):continue
        _,name,part,ns=line.split(); name=trees.get(name[7:13],name) if name.startswith('engine-') else name
        counters[part]+=1; spends[part]+=int(ns); per[name][part]+=int(ns)
    print("passes",collections.Counter((trees.get(line.split()[1][:6]),line.split()[2]) for line in trace.read_text().splitlines() if line.startswith("observe ")).most_common(24))
    print("diagnostic",collections.Counter(line for line in trace.read_text().splitlines() if line.startswith(("diag ", "FULL "))).most_common(22))
    print('table changes',tables.most_common(24)); print('row jobs',rows.most_common(18))
    print('phase ms',round(sum(spends.values())/1e6),[(p,round(v/1e6),counters[p]) for p,v in spends.most_common(32)])
    for k,v in sorted(per.items()):
        if sum(v.values())>1e8:print('unit ms',k,round(sum(v.values())/1e6),[(p,round(ns/1e6)) for p,ns in v.most_common(12)])

def totals():
    global pids,roots_only
    lines=sp.check_output(['ps','-eo','pid,ppid,args'],text=True).splitlines()[1:]
    proc={int(k):(int(pp),cmd) for l in lines for k,pp,cmd in [l.split(None,2)]}
    daemons={k for k,(pp,cmd) in proc.items() if str(base) in cmd and (' daemon ' in cmd or ' store ' in cmd or '--serve-live' in cmd)}
    alive=daemons.copy()
    while True:
        children={k for k,(pp,cmd) in proc.items() if pp in alive and k not in alive}
        if not children:break
        alive.update(children)
    pids=[]; sub=[0]*4
    for k in sorted(alive):
        p=P('/proc')/str(k)
        try:m=stat(p)
        except (FileNotFoundError,ProcessLookupError,PermissionError):continue
        if k in daemons and proc[k][0] not in alive:
            latest[k]=m; pids.append(p)
        else:
            sub[1]+=m[0]+m[1]; sub[2]+=m[2]; sub[3]+=m[3]
    print('daemons',sorted(daemons),'roots',sorted(latest),'live children',len(alive-daemons),'ticks/s',os.sysconf('SC_CLK_TCK'))
    roots_only=list(map(sum,zip(*latest.values())))
    return list(map(sum,zip(sub,*latest.values())))
def engines():
    out={}
    for p in pids:
        if label=='stable':
            args=(p/'cmdline').read_bytes().decode().replace('\0',' ')
            if ' daemon ' in args:
                for r in roots:
                    if str(r) in args:out[r.name]=stat(p)
        else:
            for d in (p/'task').iterdir():
                try:
                    name=(d/'comm').read_text().strip()
                    if name.startswith('engine-'):out[trees[name[7:13]]]=stat(d)
                except (KeyError,FileNotFoundError,ProcessLookupError):pass
    return out

def report():
    stop=totals(); units=engines(); lines=trace.read_text().splitlines()
    runs=[(trees[w],end,n) for w,end,n in q('select substr(worktree_id,1,6),end_state,count(*) from runs group by 1,2')]
    rows=sum(int(l[5:]) for l in lines if l.startswith('rows ') and l[5:].isdigit())
    diff=lambda a,b:[y-x for x,y in zip(a,b)]
    print('sample',mode,label,round(time.monotonic()-t,1),'runs',runs,'rows',rows,'daemonTicks/childTicks/r/w',diff(start,stop),'peak',peak,'units',{k:diff(v,units[k]) for k,v in first.items() if k in units})
    obs={}; counts=collections.Counter()
    for l in lines:
        k=l.split()
        if len(k)<2:continue
        if k[0]=='observe':obs[k[1]]=k[2:]
        if k[0]=='FULL':counts[(trees.get(k[2][:6]),k[1],*obs.get(k[2],[]))]+=1
        if k[0]=='refused_absent':counts[('absent',*k[2:])]+=1
    print('full',counts.most_common(9))

def hook(name,event):
    payload=json.dumps(dict(cwd=str(root),session_id='probe',hook_event_name=event,source='startup',edited=True))
    start=time.monotonic()
    if label=='stable':run(root,'node','--disable-warning=ExperimentalWarning',top/'stable/plugins/claude-code/dist'/(name+'.mjs'),input=payload)
    else:run(root,sq,'hook','claude-code',name,input=payload)
    return round(1000*(time.monotonic()-start))
try:
    minimum=2400
    for number,r in enumerate(roots,1):
        when=time.monotonic()
        run(r,sq,'start')
        if number==1:
            c=sqlite3.connect('file:'+str(store)+'?mode=ro',uri=True); q=lambda sql:c.execute(sql).fetchall()
        end=time.monotonic()+145
        while time.monotonic()<end:
            now=show()
            if len(now)==number and all(n>=minimum and not k for _,n,k in now):break
            time.sleep(.5)
        trees={w:P(path).name for w,path in q('select substr(id,1,6),root from worktrees')}
        print('initial',round(time.monotonic()-when,1),[(trees[w],n,k) for w,n,k in show()])
        if not (len(now)==number and all(n>=minimum and not k for _,n,k in now)):
            print('not ready',run(r,sq,'status','--full',ok=False)[:1700])
            for log in (store.parent/'logs').glob('daemon*.log'):
                print('log-tail',log.read_text(errors='replace')[-1800:])
            print('observations',collections.Counter(l.split()[0] for l in trace.read_text().splitlines() if l))
            sys.exit(1)
    # Ignore only heartbeat/metadata writes during the pre-window. Include them in all measured totals.
    trace.write_text(''); since=begin=time.monotonic(); last=None; offset=0; observed=collections.Counter(); resets=0
    while True:
        current=q('select * from test_file_keys order by worktree_id,project,path'),q('select count(*) from runs'),q('select max(updated_at) from test_files'),q('select count(*) from revisions')
        lines=trace.read_text().splitlines(); new=lines[offset:]; offset=len(lines)
        tables=collections.Counter(); rows=0
        for l in new:
            if l.startswith('tables '):tables.update(json.loads(l[7:]))
            if l.startswith('rows '):rows+=int(l[5:])
        admin=tables['worktrees']+tables['meta']
        if current!=last or any(k for w,n,k in show()) or rows>admin or any(l.startswith(('FULL ','merge ','wake ')) for l in new):
            since=time.monotonic(); observed.clear(); resets+=1
        else:
            observed.update(tables); observed['total_rows']+=rows
        last=current
        if time.monotonic()-since>=60:break
        if time.monotonic()-begin>190:
            print('not settled',resets,collections.Counter(l for l in lines if l.startswith('tables ')).most_common(10));sys.exit(1)
        time.sleep(.5)
    print('settled',round(time.monotonic()-begin,2),'resets',resets,'admin',dict(observed),'runs',current[1], 'sleep',sum(l.startswith('sleep ') for l in lines))
    assert current[1]==[(0,)]
    start=totals(); initial_roots=roots_only; threads=hints(); first=engines(); trace.write_text(''); t=time.monotonic(); peak={}; edit=False
    with (root/test).open('a') as f:f.write('\n//edit\n')
    samples=[x for x in [6,40] if x<seconds]
    while time.monotonic()-t<seconds:
        if mode=='fixture' and not edit and time.monotonic()-t>.44:
            (roots[2]/'f2.test.mjs').write_text(light+'//edit'); edit=True
        for w,n,k in show():peak[trees[w]]=max(k,peak.get(trees[w],0))
        if samples and time.monotonic()-t>=samples[0]:samples.pop(0);report()
        time.sleep(.02 if mode=='fixture' else .2)
    report(); profile()
    print('wakes', [trees[l[5:11]] for l in trace.read_text().splitlines() if l.startswith('wake ')])
    print('observations', q("select length(value) from meta where key='observed.isolated'"))
    print('final' ,[(trees[w],n,k) for w,n,k in show()])
    if label in ('after','before','stable'):
        env.update(CLAUDE_CODE_SESSION_ATTENDED='1',SQUEAL_WAITER_TIMEOUT_MS='50',SQUEAL_HOOK_DEBUG='1')
        hook('session-start','SessionStart')
        print('COMMIT',label)
        start=totals(); initial_roots=roots_only; threads=hints(); first=engines(); trace.write_text(''); t=time.monotonic(); peak={}
        git(root,'commit','-qm','head','--allow-empty')
        print('post-hook-wall-ms',[hook('post-tool-batch','PostToolBatch') for _ in range(8)])
        print('moved-head-ms',[l for l in trace.read_text().splitlines() if l.startswith('hook ')])
        report(); profile()
        while time.monotonic()-t<25:
            for w,n,k in show():peak[trees[w]]=max(k,peak.get(trees[w],0))
            time.sleep(.2)
        report(); profile()
finally:
    for r in roots:run(r,sq,'stop',ok=False)
    if base.parent==top:shutil.rmtree(base)

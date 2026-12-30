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
    test='test/runners/vitest/filters-from.test.ts'
config=root/'squeal.config.json'
policy=json.loads(config.read_text()); policy.setdefault('runner',{})['hostIdleMinutes']=1; config.write_text(json.dumps(policy))
git(root,'add','-f','.'); git(root,'commit','-qm','first')
for r in roots[1:]:git(root,'worktree','add','--detach',str(r))
for r in roots:
    if mode=='fixture':
        (r/'node_modules').mkdir(); (r/'node_modules/vitest').symlink_to((P.cwd()/'node_modules/vitest').resolve())
        (r/'.tmp').mkdir(); (r/'.tmp/link').symlink_to(home); (r/'.tmp/item').write_text('input')
    else:
        run(r,'cp','-a',str(P.cwd()/'node_modules'),'.')
store=root/'.git/squeal/store.sqlite'

def stat(p):
    st=(p/'stat').read_text().split(') ')[1].split()
    io=dict(x.split(': ') for x in (p/'io').read_text().splitlines())
    return [int(st[11])+int(st[12]),int(io['rchar']),int(io['wchar'])]
def show():return q('select substr(worktree_id,1,6),count(*),sum(key is null) from test_file_keys group by 1')
pids=[]
latest={}
def totals():
    global pids
    pids=[P('/proc')/l.split()[0] for l in sp.check_output(['ps','-eo','pid,args'],text=True).splitlines() if str(base) in l and (' daemon ' in l or ' store ' in l or '--serve-live' in l)]
    for p in pids:
        try:latest[p]=stat(p)
        except (FileNotFoundError, ProcessLookupError):pass
    print('daemons',len(pids),'ticks per second',os.sysconf('SC_CLK_TCK'))
    return list(map(sum,zip(*latest.values())))
def engines():
    out={}
    for p in pids:
        if not p.exists():continue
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
    print('sample',mode,label,round(time.monotonic()-t,1),'runs',runs,'rows',rows,'ticks/r/w',diff(start,stop),'peak',peak,'units',{k:diff(v,units[k]) for k,v in first.items() if k in units})
    obs={}; counts=collections.Counter()
    for l in lines:
        k=l.split()
        if len(k)<2:continue
        if k[0]=='observe':obs[k[1]]=k[2:]
        if k[0]=='FULL':counts[(trees.get(k[2][:6]),k[1],*obs.get(k[2],[]))]+=1
        if k[0]=='refused_absent':counts[('absent',*k[2:])]+=1
    print('full',counts.most_common(9))

def hook(name,event,tree=root):
    payload=json.dumps(dict(cwd=str(tree),session_id='probe',hook_event_name=event,source='startup',edited=True))
    start=time.monotonic(); run(tree,'node','--disable-warning=ExperimentalWarning',top/'stable/plugins/claude-code/dist'/(name+'.mjs'),input=payload)
    return round(1000*(time.monotonic()-start))
try:
    for r in roots:run(r,sq,'start')
    c=sqlite3.connect('file:'+str(store)+'?mode=ro',uri=True); q=lambda sql:c.execute(sql).fetchall()
    end=time.monotonic()+80; minimum=220 if mode=='fixture' else 2400
    while time.monotonic()<end:
        now=show()
        if len(now)==3 and all(n>=minimum and not k for _,n,k in now):break
        time.sleep(.2)
    trees={w:P(r).name for w,r in q('select substr(id,1,6),root from worktrees')}
    print('initial',[(trees[w],n,k) for w,n,k in show()])
    if not (len(now)==3 and all(n>=minimum and not k for _,n,k in now)):
        print(run(root,sq,'status','--full',ok=False)[:500]);sys.exit(1)
    env.update(CLAUDE_CODE_SESSION_ATTENDED='1',SQUEAL_WAITER_TIMEOUT_MS='50',SQUEAL_HOOK_DEBUG='1')
    hook('session-start','SessionStart',roots[1]); time.sleep(66)
    print('after rest process count', sum(1 for l in sp.check_output(['ps','-eo','pid,args'],text=True).splitlines() if str(base) in l))
    start=totals(); first=engines(); trace.write_text(''); t=time.monotonic(); peak={}; edit=False
    with (root/test).open('a') as f:f.write('\n//edit\n')
    woke=False
    samples=[x for x in [6,40] if x<seconds]
    while time.monotonic()-t<seconds:
        if mode=='fixture' and not edit and time.monotonic()-t>.44:
            (roots[2]/'f2.test.mjs').write_text(light+'//edit'); edit=True
        if not woke and time.monotonic()-t>3:
            print('passive-use-ms',hook('post-tool-batch','PostToolBatch',roots[1])); woke=True
        for w,n,k in show():peak[trees[w]]=max(k,peak.get(trees[w],0))
        if samples and time.monotonic()-t>=samples[0]:samples.pop(0);report()
        time.sleep(.02 if mode=='fixture' else .2)
    report()
    print('wakes', [trees[l[5:11]] for l in trace.read_text().splitlines() if l.startswith('wake ')])
    print('final',[(trees[w],n,k) for w,n,k in show()])
    if label.startswith('after'):
        env.update(CLAUDE_CODE_SESSION_ATTENDED='1',SQUEAL_WAITER_TIMEOUT_MS='50',SQUEAL_HOOK_DEBUG='1')
        hook('session-start','SessionStart')
        git(root,'commit','-qm','head','--allow-empty')
        trace.write_text('')
        print('post-hook-wall-ms',[hook('post-tool-batch','PostToolBatch') for _ in range(8)])
        print('moved-head-ms',[l for l in trace.read_text().splitlines() if l.startswith('hook ')])
finally:
    for r in roots:run(r,sq,'stop',ok=False)

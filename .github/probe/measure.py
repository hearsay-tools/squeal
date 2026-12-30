"""One edit at a time in three routed worktrees. argv: label binary order"""
import sys,os,time,pathlib,subprocess as sp,sqlite3,json,tempfile,shutil,collections,statistics
P=pathlib.Path; label,sq=sys.argv[1:3]; N,C=map(int,sys.argv[3:5]); WINDOW,EDITS=12,12
base=P(tempfile.mkdtemp(prefix=label+'-',dir=os.environ['TMPDIR'])).resolve(); home=base/'home'; there=home/'there'
trace=P(os.environ['PROBE']); trace.write_text(''); vit=(P.cwd()/'node_modules/vitest').resolve()
for d in ('.config/squeal','tmp','there/node_modules'): (home/d).mkdir(parents=True)
(there/'node_modules/vitest').symlink_to(vit)
(home/'ssh').write_text('''#!/bin/sh
set -eu
HOME="${0%/*}/there"; export HOME; cd "$HOME"
for cmd; do :; done
exec sh -c "$cmd"
'''); (home/'ssh').chmod(0o755)
env=dict(HOME=str(home),PATH=f"{home}:{os.environ['PATH']}",TMPDIR=str(home/'tmp'),GIT_NO_REPLACE_OBJECTS='1',PROBE=str(trace))
if label=='stable': env['NODE_OPTIONS']='--require='+str(P(os.environ['TMPDIR'])/'hook.cjs')
else: env['SQUEAL_RUNNER_HOST']=str(P.cwd()/'plugins/claude-code/dist/cli/squeal.mjs')
def run(r,*a,ok=True):
    c=sp.run([str(x) for x in a],cwd=r,env=env,capture_output=True,text=True,timeout=120,stdin=sp.DEVNULL)
    if ok and c.returncode: raise Exception((a,c.returncode,c.stdout[-300:],c.stderr[-300:]))
    return (c.stdout+c.stderr).strip()
def git(r,*a): return run(r,'git','-c','user.name=T','-c','user.email=t@example.org',*a)
root=base/'one'; root.mkdir(); git(root,'init','-q')
W=lambda n,t:(root/n).write_text(t)
W('.gitignore','node_modules/\n'); W('package.json','{"type":"module"}'); W('vitest.config.mjs','export default {test:{include:["*.test.mjs"],cache:false,maxWorkers:3}};\n')
W('squeal.config.json','{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"lint":{"enabled":false}}')
for i in range(N):
    if i%3==0: W(f'm{i//3}.mjs','export default 1;\n')
    W(f'f{i}.test.mjs',f'import {{it}} from "vitest";import m from "./m{i//3}.mjs";for(let i=0;i<{C};i++)it(`read ${{i}}`,()=>{{if(!m)throw 1}});\n')
git(root,'add','.'); git(root,'commit','-qm','one'); roots=[root]
for n in ('two','three'): git(root,'worktree','add','-q','-b',n,base/n); roots.append(base/n)
for r in roots: (r/'node_modules').mkdir(); (r/'node_modules/vitest').symlink_to(vit)
(home/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(r):dict(target='fake',runners=['vitest'],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False)) for r in roots})))
TICK=os.sysconf('SC_CLK_TCK')
def usage():
    """CPU seconds and bytes: the daemon (its own binary, or by HOME for stable), all below it, and the machine."""
    ps={}
    for p in P('/proc').glob('[0-9]*'):
        try:
            st=(p/'stat').read_text().rsplit(') ',1)[1].split(); io=dict(x.split(': ') for x in (p/'io').read_text().splitlines())
            ps[int(p.name)]=dict(up=int(st[1]),own=(int(st[11])+int(st[12]))/TICK,dead=(int(st[13])+int(st[14]))/TICK,w=int(io['wchar']),d=int(io['write_bytes']),exe=os.readlink(p/'exe'),cwd=os.readlink(p/'cwd'),cmd=(p/'cmdline').read_bytes().replace(b'\0',b' ').decode(errors='replace'),home=f'HOME={home}'.encode() in (p/'environ').read_bytes())
        except (OSError,IndexError,KeyError): continue
    far=lambda x:x['cwd'].startswith(str(there)) or 'runner-host' in x['cmd']
    if label=='stable': tops={i for i,x in ps.items() if x['home'] and ' daemon' in x['cmd'] and not far(x)}
    else: tops={i for i,x in ps.items() if (x['exe']==os.path.realpath(sq) or x['exe'].startswith(str(home))) and ' hook ' not in x['cmd'] and not far(x)}
    tops={i for i in tops if ps[i]['up'] not in tops}
    o=collections.Counter(daemons=len(tops)); seen=set(); below={}
    for i,x in ps.items(): below.setdefault(x['up'],[]).append(i)
    for i in tops: x=ps[i]; o['daemon']+=x['own']; o['children']+=x['dead']; o['bytes']+=x['w']; o['disk']+=x['d']; seen.add(i)
    todo=[k for i in tops for k in below.get(i,[])]
    while todo:
        i=todo.pop()
        if i in seen: continue
        seen.add(i); x=ps[i]; o['machine' if far(x) else 'children']+=x['own']+x['dead']; todo+=below.get(i,[])
    for i,x in ps.items():
        if i not in seen and far(x): o['machine']+=x['own']+x['dead']
    return o
LOCK="""import sqlite3,sys,time
c=sqlite3.connect(sys.argv[1],timeout=0,isolation_level=None); end=time.monotonic()+float(sys.argv[2]); since=None; out=[]
while time.monotonic()<end:
    try:
        c.execute('BEGIN IMMEDIATE'); c.execute('ROLLBACK')
        if since is not None: out.append(round((time.monotonic()-since)*1000,1)); since=None
    except sqlite3.OperationalError:
        if since is None: since=time.monotonic()
    time.sleep(.001)
print(max(out,default=0),round(sum(out),1),len(out))"""
PLUGIN=P(os.environ['TMPDIR'])/'stable/plugins/claude-code' if label=='stable' else P.cwd()/'plugins/claude-code'
henv={**env,'CLAUDE_CODE_SESSION_ATTENDED':'1','CLAUDE_PLUGIN_ROOT':str(PLUGIN)}; henv.pop('NODE_OPTIONS',None)
def hook(r,name,event,**more):
    cmd=['node','--disable-warning=ExperimentalWarning',str(PLUGIN/f'dist/{name}.mjs')] if label=='stable' else [sq,'hook','claude-code',name]
    t=time.monotonic(); c=sp.run(cmd,cwd=r,env=henv,input=json.dumps(dict(session_id='s-'+r.name,cwd=str(r),hook_event_name=event,transcript_path='',**more)),capture_output=True,text=True,timeout=60)
    return round((time.monotonic()-t)*1000),c
def beside(r,path,edit):
    """Hooks one after the other and the write lock, with or without an edit."""
    lock=sp.Popen([sys.executable,'-c',LOCK,str(root/'.git/squeal/store.sqlite'),'8'],stdout=sp.PIPE,text=True); time.sleep(.3)
    if edit: edit()
    t=time.monotonic(); took=[]; said=0
    while time.monotonic()-t<6:
        ms,c=hook(r,'post-tool-batch','PostToolBatch',tool_calls=[dict(tool_name='Edit',tool_input=dict(file_path=str(r/path)),tool_response={})]); took.append(ms); said+=bool(c.stdout.strip()); time.sleep(.03)
    a,b,n=lock.communicate()[0].split()
    return dict(lock_longest=float(a),lock_total=float(b),locks=int(n),hooks=len(took),hook_first=took[0],hook_median=statistics.median(took),hook_longest=max(took),spoke=said)
def rows(): return sum(int(l.split()[1]) for l in trace.read_text().splitlines() if l.startswith('rows '))
try:
    for r in roots: run(r,sq,'start')
    db=sqlite3.connect(f'file:{root}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=20,isolation_level=None); q=lambda s,*a:db.execute(s,a).fetchall()
    ids=[q('select id from worktrees where root=?',str(r))[0][0] for r in roots]
    began=time.monotonic(); want=N*(C+1)
    time.sleep(2); u=usage(); print('SEEN',label,dict(u))
    if u['daemons']!=(3 if label=='stable' else 1) or not u['daemon'] or not u['bytes']: sys.exit('the daemon is not measured '+str([(x.name,(x/'cmdline').read_bytes()[:120]) for x in P('/proc').glob('[0-9]*') if b'squeal' in (x/'cmdline').read_bytes() or b'daemon' in (x/'cmdline').read_bytes()]))
    while True:
        n=[q("select count(*) from known_states where worktree_id=? and validity='current'",i)[0][0] for i in ids]
        if n==[want]*3: break
        if time.monotonic()-began>900: raise Exception(('not current',n,[run(r,sq,'status',ok=False)[-400:] for r in roots]))
        time.sleep(.5)
    print(label,'checks current',n,'after',round(time.monotonic()-began,1),flush=True); time.sleep(15)
    a=usage(); ra=rows(); time.sleep(WINDOW); b=usage(); print('IDLE',label,dict(rows=rows()-ra,**{k:round(b[k]-a[k],2) for k in ('daemon','children','machine')}),flush=True)
    for r in roots: ms,c=hook(r,'session-start','SessionStart',source='startup'); print('session',ms,c.returncode,(c.stdout+c.stderr)[:120])
    for r in roots: hook(r,'post-tool-batch','PostToolBatch',tool_calls=[])
    print('QUIET',label,json.dumps(beside(roots[0],'m0.mjs',None)),flush=True); time.sleep(5)
    out=[]
    for n in range(EDITS):
        t=n%3; r=roots[t]; m=10+n; readers=[f'f{3*m+j}.test.mjs' for j in range(3)]
        marks=','.join('?'*3); old=dict(q(f'select path,key from test_file_keys where worktree_id=? and path in ({marks})',ids[t],*readers))
        a=usage(); ra=rows(); lost=0; done=None; t0=time.monotonic(); (r/f'm{m}.mjs').write_text(f'export default {n+2};\n')
        while time.monotonic()-t0<WINDOW:
            if done is None:
                now=dict(q(f'select path,key from test_file_keys where worktree_id=? and path in ({marks})',ids[t],*readers))
                cur=q(f"select count(*) from known_states s join checks c on c.id=s.check_id where s.worktree_id=? and s.validity='current' and c.test_path in ({marks})",ids[t],*readers)[0][0]
                lost=max(lost,q('select count(*) from test_file_keys where worktree_id=? and key is null',ids[t])[0][0])
                if cur==3*(C+1) and all(now[f] and now[f]!=old[f] for f in readers): done=time.monotonic()-t0
                time.sleep(.004)
            else: time.sleep(.1)
        b=usage(); x=dict(n=n,rows=rows()-ra,bytes=b['bytes']-a['bytes'],disk=b['disk']-a['disk'],**{k:round(b[k]-a[k],2) for k in ('daemon','children','machine')},seconds=done and round(done,2),nokey=lost)
        print('EDIT',label,json.dumps(x),flush=True); out.append(x)
    both=[]
    for n in range(6):
        t=n%3; r=roots[t]; x=beside(r,f'm{30+n}.mjs',lambda:(r/f'm{30+n}.mjs').write_text(f'export default {n+20};\n')); both.append(x); print('BESIDE',label,json.dumps(x),flush=True); time.sleep(6)
    print('MEDIAN-BESIDE',label,json.dumps({k:statistics.median([x[k] for x in both]) for k in both[0]}))
    rest=out[3:]
    print('MEDIAN',label,json.dumps({k:statistics.median([x[k] if x[k] is not None else 99 for x in rest]) for k in rest[0] if k!='n'}))
    final=[q("select count(*) from known_states where worktree_id=? and validity='current'",i)[0][0] for i in ids]; print('FINAL',label,final)
finally:
    for r in roots: run(r,sq,'stop',ok=False)
    trace.write_text(''); sp.run(['pkill','-9','-f',str(base)]); shutil.rmtree(base,ignore_errors=True)

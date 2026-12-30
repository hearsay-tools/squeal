"""One edit at a time in three routed worktrees. argv: label binary order"""
import sys,os,time,pathlib,subprocess as sp,sqlite3,json,tempfile,shutil,collections,statistics
P=pathlib.Path; label,sq=sys.argv[1:3]; N,C,WINDOW,EDITS=263,18,12,12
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
    o=collections.Counter()
    for p in P('/proc').glob('[0-9]*'):
        try:
            e=(p/'environ').read_bytes()
            if f'HOME={home}'.encode() not in e: continue
            cmd=(p/'cmdline').read_bytes().replace(b'\0',b' ').decode(errors='replace'); cwd=os.readlink(p/'cwd'); st=(p/'stat').read_text().rsplit(') ',1)[1].split(); io=dict(x.split(': ') for x in (p/'io').read_text().splitlines())
        except (OSError,IndexError): continue
        own=(int(st[11])+int(st[12]))/TICK; dead=(int(st[13])+int(st[14]))/TICK
        if cwd.startswith(str(there)) or 'runner-host' in cmd: o['machine']+=own+dead
        elif ' daemon' in cmd or ' store ' in cmd: o['daemon']+=own; o['children']+=dead; o['bytes']+=int(io['wchar']); o['disk']+=int(io['write_bytes'])
        else: o['children']+=own+dead
    return o
def rows(): return sum(int(l.split()[1]) for l in trace.read_text().splitlines() if l.startswith('rows '))
try:
    for r in roots: run(r,sq,'start')
    db=sqlite3.connect(f'file:{root}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=20,isolation_level=None); q=lambda s,*a:db.execute(s,a).fetchall()
    ids=[q('select id from worktrees where root=?',str(r))[0][0] for r in roots]
    began=time.monotonic(); want=N*(C+1)
    while True:
        n=[q("select count(*) from known_states where worktree_id=? and validity='current'",i)[0][0] for i in ids]
        if n==[want]*3: break
        if time.monotonic()-began>420: raise Exception(('not current',n,[run(r,sq,'status',ok=False)[-400:] for r in roots]))
        time.sleep(.5)
    print(label,'checks current',n,'after',round(time.monotonic()-began,1),flush=True); time.sleep(15)
    a=usage(); ra=rows(); time.sleep(WINDOW); b=usage(); print('IDLE',label,dict(rows=rows()-ra,**{k:round(b[k]-a[k],2) for k in ('daemon','children','machine')}),flush=True)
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
    rest=out[3:]
    print('MEDIAN',label,json.dumps({k:statistics.median([x[k] if x[k] is not None else 99 for x in rest]) for k in rest[0] if k!='n'}))
    final=[q("select count(*) from known_states where worktree_id=? and validity='current'",i)[0][0] for i in ids]; print('FINAL',label,final)
finally:
    for r in roots: run(r,sq,'stop',ok=False)
    sp.run(['pkill','-9','-f',str(base)]); shutil.rmtree(base,ignore_errors=True)

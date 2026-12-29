import os,subprocess as sp,sys,collections as C,time,json,sqlite3,tempfile,concurrent.futures as cf
from pathlib import Path
origin=Path.cwd()
trees='abcdefghij'[:int(sys.argv[1])]
def cpu():
    ticks=list(map(int,Path('/proc/stat').read_text().splitlines()[0].split()[1:]))
    return sum(ticks[i] for i in [0,1,2,5,6])/os.sysconf('SC_CLK_TCK')
def measure(kind):
    p=Path(tempfile.mkdtemp(prefix=kind+'-')); print(kind,p, flush=True)
    exe=['node','--disable-warning=ExperimentalWarning',str(origin/'stable/plugins/claude-code/dist/cli/squeal.mjs')] if kind=='ts' else [str(origin/'rust/target/release/squeal')]
    for sub in ['home','tmp','run','a']: (p/sub).mkdir(mode=0o700)
    env=dict(PATH=os.environ['PATH'],HOME=str(p/'home'),XDG_RUNTIME_DIR=str(p/'run'),TMPDIR=str(p/'tmp'),USER='user',LANG='C.UTF-8')
    def run(tree,args,must=True):
        proc=sp.run(['timeout','-k1','15',*args],cwd=p/tree,env=env,capture_output=True,text=True,timeout=18)
        if proc.returncode!=0: print('error',tree,args,proc.returncode,proc.stdout[:450],proc.stderr[:450],flush=True)
        if must: proc.check_returncode()
        return proc.stdout
    def git(*args):return run('a',['git',*args])
    print(run('a',[*exe,'--version']).strip())
    git('init','-q'); a=p/'a'; (a/'squeal.config.json').write_text('{"nodeTest":[{"name":"unit","include":["*.test.js"]}],"baseline":{"onStart":"lookup-then-run-missing"}}\n'); (a/'dep.js').write_text('module.exports = 0;\n')
    for i in range(60):
        (a/f'{i:02}.test.js').write_text('''const phase=require('./dep.js'); const fs=require('node:fs'); const path=require('node:path');
require('node:test')('ok',async()=>{
const append=event=>fs.appendFileSync('''+json.dumps(str(p/'times'))+''',[Date.now(),phase,path.basename(__dirname),path.basename(__filename),event].join(' ')+'\\n');
append('begin');await new Promise(r=>setTimeout(r,500));append('end');});\n''')
    git('add','.');git('-c','user.name=x','-c','user.email=x@example.org','commit','-qm','shared');
    for t in trees[1:]:git('worktree','add','--detach','-q','../'+t,'HEAD')
    def status(t):
        s=json.loads(run(t,[*exe,'status','--json']));return (s.get('revision'),s.get('testFileCounts',{}).get('current'),len(s.get('knownFailures',[])),s.get('inheritedFileLevelCount'),s.get('testFilesByPhase'))
    with cf.ThreadPoolExecutor(len(trees)) as pool:
      def all3(fun):return list(pool.map(fun,trees))
      try:
       for phase in ([0,1] if len(trees)==3 and round==0 else [0]):
        startcpu=cpu()
        start=time.time_ns()//1000000
        if phase==0: all3(lambda t:run(t,[*exe,'start']))
        else: all3(lambda t:(p/t/'dep.js').write_text('module.exports = 1;\n'))
        print('launched',phase,time.time_ns()//1000000-start,flush=True)
        deadline=time.monotonic()+240; last=0
        while time.monotonic()<deadline:
            states=all3(status)
            if any(row[2] for row in states): print(run("a",[*exe,"status"])[:1400]); raise ValueError(states)
            if all(rev is not None and rev>=phase and n==60 and fails==0 and not any(counts.get(c) for c in ('running','queued')) for rev,n,fails,_,counts in states):break
            if time.monotonic()>last+10: print('waiting',states,flush=True);last=time.monotonic()
            time.sleep(.65)
        cpus=cpu()-startcpu; wall=time.time_ns()//1000000-start; time.sleep(.85)
        print('settled',phase,wall,states,flush=True)
        times=sorted([row.split() for row in (p/'times').read_text().splitlines() if row.split()[1]==str(phase)])
        hist=C.Counter(); tree=C.Counter(); active=C.defaultdict(set);overlap=set(); again=set()
        for ms,ph,t,f,event in times:
            if event=='begin':
                if active[f]-{t}:overlap.add(f)
                if hist[f] and not active[f]:again.add(f)
                active[f].add(t);hist[f]+=1;tree[t]+=1
            else:active[f].discard(t)
        print(kind,phase,'starts',sum(hist.values()),'unique',len(hist),'hist',dict(C.Counter(hist.values())),'trees',dict(tree),'overlap',len(overlap),'nonoverlap',len(again),'first/last ms',int(times[0][0])-start,int(times[-1][0])-start,'active',sum(map(len,active.values())),flush=True)
        print('summary',round,len(trees),kind,phase,'wall ms',wall,'cpu s',format(cpus,'.2f'),'starts',sum(hist.values()),'unique',len(hist),flush=True)
        print('per file',','.join(str(hist[f'{i:02}.test.js']) for i in range(60)),flush=True)
        try:
            db=sqlite3.connect('file:'+str(a/'.git/squeal/store.sqlite')+'?mode=ro',uri=True); print('keys',db.execute('select count(*), count(distinct key), count(distinct worktree_id) from test_file_keys').fetchall(),flush=True)
            if kind=='rs' and phase==0 and sum(hist.values())>60:
                repeats={name for name, count in hist.items() if count>1}
                print('repeats',[(int(ms)-start,tree,f,what) for ms,_,tree,f,what in times if f in repeats]);
                for root,begin,end,reason,files in db.execute('select w.root,r.started_at,r.ended_at,r.end_state,r.test_files from runs r join worktrees w on w.id=r.worktree_id order by r.started_at'):
                    if any(f in files for f in repeats):print('reran',root,begin-start,end-start if end else None,reason,files)
            print('by state',db.execute('select end_state,count(*) from runs group by end_state').fetchall())
            print('trace', (p/'tmp'/'probe.log').read_text() if (p/'tmp'/'probe.log').exists() else 'none')
            db.close()
        except Exception as e:print(e)
        if phase==0:print('daemon fields',run('a',[*exe,'ps','--repo','--json'])[:360])
        assert len(hist)==60 and not any(active.values()) and all(n==60 and not fails for _,n,fails,*_ in states)
      finally:
        for t in trees: run(t,[*exe,'stop'],False)
for round in range(3):
    for kind in ['rs']: measure(kind)

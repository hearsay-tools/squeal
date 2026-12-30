"""Synthetic node:test clone, Linux release builds. Never use an existing checkout."""
import collections, hashlib, json, os, pathlib, sqlite3, subprocess, sys, tempfile, time
P = pathlib.Path
clock = time.monotonic
base = P(os.environ['TMPDIR']).resolve()
label, trial = sys.argv[1:]
sq = base / 'bin' / label
host = P.cwd() / 'plugins/claude-code/dist/cli/squeal.mjs'
N, K, T = 500, 300, 17
hz = os.sysconf('SC_CLK_TCK')

def find_daemon(root):
    for path in P('/proc').glob('[0-9]*/cmdline'):
        try: args = path.read_bytes().split(b'\0')
        except OSError: continue
        if b'--serve-live-inherited' in args and os.fsencode(root / '.git') in args:
            return path.parent
    raise Exception('no owner')

def io(path):
    data = dict(line.split(': ') for line in (path/'io').read_text().splitlines())
    return int(data['wchar']),int(data['rchar'])

def sample(pid, tids):
    # stat CPU of the daemon alone; tree CPU adds waited and surviving children.
    # /proc/PID/io includes reaped descendants. Also sum live descendants at boundaries.
    out = collections.Counter()
    def add(proc):
        st = (proc/'stat').read_text().rsplit(') ',1)[1].split()
        if proc == pid: out['daemon_ms'] = sum(map(int, st[11:13]))*1000/hz
        out['tree_ms'] += sum(map(int, st[11:15]))*1000/hz
        out['tree_wchar'] += io(proc)[0]
        for task in (proc/'task').iterdir():
            try: kids = (task/'children').read_text().split()
            except OSError: continue
            for child in kids:
                try: add(P('/proc')/child)
                except (ProcessLookupError,FileNotFoundError): pass
    add(pid)
    for name,task in tids.items():
        out[name+'_ms'] = int((task/'schedstat').read_text().split()[0])/1e6
        out[name+'_wchar'],out[name+'_rchar'] = io(task)
    stat = list(map(int,P('/proc/stat').read_text().splitlines()[0].split()[1:9]))
    out['steal'] = stat[7]; out['ticks'] = sum(stat)
    return out

def until(fn, timeout=100):
    end = clock()+timeout
    while True:
        if fn(): return
        if clock() >= end: raise Exception('unsettled: '+fn.__name__)
        time.sleep(.10)

def run(tmp):
    roots = [tmp/n for n in ('root','second','third')]
    r = roots[0]; r.mkdir(); home=tmp/'home'; home.mkdir(); scratch=tmp/'tmp'; scratch.mkdir()
    env = dict(PATH=os.environ['PATH'], HOME=str(home), TMPDIR=str(scratch), GIT_NO_REPLACE_OBJECTS='1',
               GIT_CONFIG_NOSYSTEM='1', SQUEAL_RUNNER_HOST=str(host), CLAUDE_CODE_SESSION_ATTENDED='1')
    def command(*args, cwd=r, input=None):
        ans = subprocess.run(args,cwd=cwd,env=env,input=input,capture_output=True,text=True,timeout=195)
        if ans.returncode: raise Exception((args[1:], ans.returncode,ans.stderr[:500],ans.stdout[:700]))
        return ans.stdout
    def git(*args): return command('git','-c','user.name=probe','-c','user.email=probe@example.org',*args)
    def hook(entry,event,**kwargs):
        args=dict(session_id='speed',cwd=str(r),hook_event_name=event,permission_mode='default',**kwargs)
        return command(sq,'hook','claude-code',entry,input=json.dumps(args))
    def start(kind):
        text=hook('session-start','SessionStart',source=kind)
        assert 'registered' in text and 'FAIL' not in text, text[:400]
    tool=dict(tool_name='Read',tool_input=dict(file_path=str(r/'src/leaf0.js')),tool_use_id='t')
    def post(): return hook('post-tool-batch','PostToolBatch',tool_calls=[tool])
    def read():
        pre=hook('pre-tool-use','PreToolUse',**tool)
        msg=post()
        assert not pre and not msg, (pre[:400],msg[:400])
    git('init','-q')
    (r/'package.json').write_text('{"type":"module","name":"sample","private":true}')
    config = dict(nodeTest=[dict(name='app',include=['test/**/*.test.js'])],baseline=dict(onStart='lookup-only'),
                  observe=dict(runtimeInputs=False),complexity=dict(enabled=True,include=['src/**/*.js']),coverage=dict(enabled=False))
    (r/'squeal.config.json').write_text(json.dumps(config))
    (r/'.gitignore').write_text('node_modules/\n')
    (r/'src').mkdir(); (r/'test').mkdir()
    for i in range(N):
        (r/f'src/leaf{i}.js').write_text(f'export function leaf() {{return {i}}}\n')
        (r/f'src/library{i}.js').write_text(''.join(f'export function f{j}(x){{return x+{j+i}}}\n' for j in range(K)))
        (r/f'test/t{i}.test.js').write_text("import test from 'node:test';\nimport assert from 'node:assert/strict';\n"+
            f"import {{leaf}} from '../src/leaf{i}.js';\n"+''.join(f"test('item {j}',()=>assert.equal(leaf(),{i}));\n" for j in range(T)))
    git('add','.'); git('commit','-qm','initial')
    for sibling in roots[1:]: git('worktree','add','--detach',str(sibling))
    store = r/'.git/squeal'
    try:
        warm=clock()
        command(sq,'start'); print('warm',label,trial,command(sq,'run','--all','--wait','160000')[:180])
        for sibling in roots[1:]: command(sq,'start',cwd=sibling)
        def db(name): return sqlite3.connect(f'file:{store}/{name}.sqlite?mode=ro',uri=True,isolation_level=None)
        main=db('store'); code=db('code')
        def q(sql,*args,conn=main): return conn.execute(sql,args).fetchall()
        def inventory(): return q('select worktree_id,count(*),sum(key is null or pending is not null),min(revision),max(revision) from test_file_keys group by 1')
        def ready():
            inv=inventory()
            counts=q('select worktree_id,count(*) from files group by 1',conn=code)
            return len(inv)==3 and all(n==N and not pending for _,n,pending,_,_ in inv) and len(counts)==3 and all(n==N*2 for _,n in counts)
        until(ready)
        wt=q('select id from worktrees where root=?',str(r))[0][0]
        counts=q('select outcome,count(*) from states where worktree_id=? group by 1',wt,conn=code)
        assert counts==[('pass',N*(K+1))],counts
        pid=find_daemon(r); tasks={(t/'comm').read_text().strip():t for t in (pid/'task').iterdir() if (t/'comm').exists()}
        tids={k:tasks[v[:15]] for k,v in [('writer','writer-store.sqlite'),('code','code.sqlite-'+wt)]}
        print('settling',label,trial,round(clock()-warm,2),counts,inventory(),pid.name, list(tasks)[:25])
        def states():
            return q('select c.kind,s.validity,s.outcome,count(*) from known_states s join checks c on s.check_id=c.id where s.worktree_id=? group by 1,2,3',wt)
        observed=states()
        print('observed',observed)
        assert ('test','current','pass',N*T) in observed and all(a=='current' and b=='pass' for _,a,b,n in observed),observed
        def idle():
            a = sample(pid,tids)
            before=inventory(),q('select count(*) from runs'),[io(t) for t in tids.values()]
            time.sleep(1.2)
            b = sample(pid,tids)
            if b['tree_wchar'] - a['tree_wchar'] > 500000 or b['tree_ms'] - a['tree_ms'] > 150:
                print('still active cpuMs,stealTicks,wchar',b['tree_ms']-a['tree_ms'],b['steal']-a['steal'],b['tree_wchar']-a['tree_wchar'])
                return False
            return before==(inventory(),q('select count(*) from runs'),[io(t) for t in tids.values()]) and not q('select 1 from runs where ended_at is null')
        until(idle)
        start('startup'); read(); until(idle)
        def phase(name,num,action,tail=.5):
            before=sample(pid,tids); began=clock(); witness=action(); ms=1000*(clock()-began)
            time.sleep(tail)
            end=sample(pid,tids); delta={k:round(end[k]-v,3) for k,v in before.items()}
            delta['steal_pct']=round(delta['steal']*100/delta['ticks'],4)
            print('ROW',json.dumps(dict(label=label,trial=int(trial),phase=name,i=num,wall_ms=round(ms,3),evidence=witness,**delta)))
        phase('settled',0,lambda:time.sleep(1),0)
        for i in range(6): phase('read',i,read)
        for i in range(9):
            file=f'src/leaf{i}.js'; path=r/file
            text=f'export function leaf() {{return {i}+0}}\n'
            blob=hashlib.sha1(f'blob {len(text)}\0{text}'.encode()).hexdigest()
            def edit():
                path.write_text(text)
                data=json.loads(command(sq,'status','--wait','30000',file,'--json'))
                assert data['selection']['result']=='pass',str(data['selection'])[:500]
                return data.get('status',data)['revision']
            phase('edit' if i else 'first',i,edit)
            proof=q('select revision,blob from files where worktree_id=? and path=?',wt,file,conn=code)
            assert proof==[(i+1,blob)], (proof,i,blob)
            assert q('select count(*) from test_file_keys where worktree_id=? and key is not null and pending is null and revision=?',wt,i+1)==[(N,)], inventory()
            assert states()==observed,states()
        def commit():
            git('commit','-qam','ordinary edits')
            return post()[:120]
        phase('commit',0,commit,1)
        until(idle)
        phase('resume',0,lambda:start('resume'))
        message=post(); assert not message, message[:400]
        until(idle)
        print('FINAL',label,trial,inventory(),q('select outcome,count(*) from states where worktree_id=? group by 1',wt,conn=code),q('select end_state,count(*) from runs group by 1'))
        main.close(); code.close()
    except Exception:
        if 'main' in locals(): print('inventory',inventory(),q('select end_state,count(*) from runs group by 1'))
        for log in store.glob('logs/daemon*.log'): print('log-tail',log.read_text(errors='replace')[-600:])
        raise
    finally:
        for cwd in reversed(roots):
            ans = subprocess.run([sq,'stop'],cwd=cwd,env=env,capture_output=True,timeout=35)
            if ans.returncode: print('stop',ans.returncode,ans.stderr[:120])

with tempfile.TemporaryDirectory(dir=base,prefix='speed-') as name: run(P(name))

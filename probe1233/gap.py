"""gap.py <work> <scenario> <mode> <label=package>...: x did NOT wait at the last lists, then it comes to wait, then its result arrives."""
import contextlib, json, os, shutil, signal, sqlite3, subprocess as sp, sys, time
from pathlib import Path
top, name, mode = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3]; ends = {}
class World:
    def __init__(s, label, pkg):
        s.pkg, s.base, s.label = Path(pkg).resolve(), top/label, label; b = s.base; b.mkdir(parents=True)
        for d in ('home','tmp'): (b/d).mkdir()
        (b/'run').mkdir(mode=0o700); s.T = time.monotonic()
        s.env = dict(HOME=str(b/'home'), PATH=f'{os.path.dirname(shutil.which("node"))}:/usr/bin:/bin', TMPDIR=str(b/'tmp'), XDG_RUNTIME_DIR=str(b/'run'), LANG='C.UTF-8', GIT_CONFIG_NOSYSTEM='1',
          **{f'GIT_{a}_{c}': 'load@example.org' for a in ('AUTHOR','COMMITTER') for c in ('NAME','EMAIL')})
        s.one, s.two = b/'w1', b/'w2'; o = s.one; o.mkdir()
        (o/'squeal.config.json').write_text(json.dumps(dict(baseline=dict(onStart=mode), nodeTest=[dict(name='app', include=['*.test.mjs'])], coverage=dict(enabled=False), lint=dict(enabled=False))))
        (o/'package.json').write_text('{"type":"module"}'); (o/'.gitignore').write_text('node_modules/\n'); (o/'dep.mjs').write_text('export const dep = 1;\n'); (o/'src.mjs').write_text('export const y = 1;\n')
        (o/'x.test.mjs').write_text("""import test from 'node:test';
import {appendFileSync,existsSync} from 'node:fs';
import {setTimeout} from 'node:timers/promises';
import {dep} from './dep.mjs';
test('x works',async()=>{ appendFileSync('../starts',import.meta.dirname.split('/').pop()+' dep '+dep+' pid '+process.pid+'\\n');
 while (!existsSync('../go')) await setTimeout(50); if (existsSync('../bad')) throw new Error('bad'); });
""")
        for n in ('y','z0','z1'): (o/f'{n}.test.mjs').write_text("import test from 'node:test';\n" + ("import {y} from './src.mjs';\n" if n == 'y' else '') + f"test('{n} works',()=>{{}});\n")
        for a in (['init','-q','-b','main'],['add','.'],['commit','-qm','first'],['worktree','add','-q','-b','two',str(s.two)]): s.sh(o,'git',*a)
        for t in (s.one,s.two): (t/'node_modules').mkdir()
        time.sleep(2.3); s.go(True)
        for t in (s.one,s.two): s.sq(t,'start')
        s.sq(o,'run','--all','--wait','60000'); s.until('x known in both', lambda: s.x(s.one)[2:]==('current','pass')); s.sq(s.two,'run','--all','--wait','60000'); time.sleep(3)
        s.saves(s.two,3); s.saves(s.one,2); s.rows('x idle; its row is older than the lists')
        s.go(False)
    def sh(s, cwd, *a, wait=90):
        try: p = sp.run([str(x) for x in a], cwd=cwd, env=s.env, capture_output=True, text=True, timeout=wait)
        except sp.TimeoutExpired: return 'cut',''
        return p.returncode, (p.stdout+p.stderr).strip()
    def sq(s, t, *a, **k): return s.sh(t, s.pkg/'bin/squeal', *a, **k)
    def bg(s, t, *a): return sp.Popen([str(s.pkg/'bin/squeal'),*a], cwd=t, env=s.env, stdout=sp.DEVNULL, stderr=sp.DEVNULL)
    def go(s, on): (s.base/'go').write_text('') if on else (s.base/'go').unlink(missing_ok=True)
    def sql(s, q, *a):
        for _ in range(40):
            try:
                with contextlib.closing(sqlite3.connect(f'file:{s.one}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=5)) as db: return db.execute(q,a).fetchall()
            except sqlite3.OperationalError: time.sleep(.1)
        return []
    def x(s, t):
        r = s.sql("""select k.pending,k.key is not null,(select s.validity from known_states s join checks c on c.id=s.check_id where s.worktree_id=w.id and c.test_path=k.path and c.kind='test'),
          (select s.outcome from known_states s join checks c on c.id=s.check_id where s.worktree_id=w.id and c.test_path=k.path and c.kind='test') from test_file_keys k join worktrees w on w.id=k.worktree_id where w.root=? and k.path='x.test.mjs'""",str(t))
        return r[0] if r else (None,0,None,None)
    def rows(s, what):
        for r in s.sql("""select substr(w.root,-2),(select value from meta where key='dev.ledger.'||w.id||'.listed'),group_concat(substr(k.path,1,2)||':'||coalesce(substr(k.key,1,5),'nokey')||':r'||k.revision||coalesce(':'||k.pending,''),'  ')
          from worktrees w join test_file_keys k on k.worktree_id=w.id group by 1"""): print(f'  {s.label:7} {time.monotonic()-s.T:6.1f} {what} | {r[0]} listed {r[1]} | {r[2]}', flush=True)
    def until(s, what, f, sec=25):
        end = time.monotonic()+sec
        while time.monotonic()<end:
            if f(): return True
            time.sleep(.1)
        print(f'  {s.label} TIMEOUT {what}'); s.rows('timeout'); return False
    def starts(s): return (s.base/'starts').read_text().splitlines()
    def runs(s, tree, dep): return any(x.startswith(f'{tree} dep {dep} ') for x in s.starts()[s.mark:])
    mark = 0
    def saves(s, t, n):
        for i in range(n): (t/'src.mjs').write_text((t/'src.mjs').read_text()+f'// {i}\n'); time.sleep(1.6)
    def dep(s, t, v): (t/'dep.mjs').write_text(f'export const dep = {v};\n')
    def daemon(s):
        for p in Path('/proc').iterdir():
            with contextlib.suppress(OSError):
                if p.name.isdigit() and os.readlink(p/'exe').startswith(str(s.pkg)) and str(s.base) in (p/'environ').read_bytes().decode(errors='replace'): yield int(p.name)
def late(w):
    """w1 runs x at a new key. w2 meets that key at a start, so x is background work there: it waits for w1."""
    one = w.one; w.sq(w.two,'stop'); w.dep(one,2); w.sh(one,'git','commit','-qam','second'); w.until('x runs in w1', lambda: w.runs('w1',2)); time.sleep(1)
    two = w.two = w.base/'w3'; w.sh(one,'git','worktree','add','-q','-b','three',two); (two/'node_modules').mkdir(); time.sleep(2.5); w.sq(two,'start'); time.sleep(5); w.rows('the new worktree met the key')
    w.saves(two,3); time.sleep(1); w.rows('x does not wait in the store; three lists later')
    def again(): w.sq(two,'stop'); w.rows('stopped: x comes to wait'); w.sq(two,'start')
    k = name[5:]
    if k == 'restart': again(); time.sleep(4)
    elif k == 'restart-at-once': again()
    elif k == 'twice': again(); time.sleep(3); w.saves(two,2); w.rows('saves'); again(); time.sleep(3)
    elif k == 'while-stopped': w.sq(two,'stop'); w.go(True); time.sleep(5); w.rows('the result came while w2 was stopped'); w.sq(two,'start')
    elif k == 'edit-stopped': w.sq(two,'stop'); w.saves(two,1); w.rows('stopped, saved'); w.sq(two,'start'); time.sleep(4)
    elif k == 'kill':
        [os.kill(p, signal.SIGKILL) for p in list(w.daemon())]; time.sleep(1); w.rows('daemons killed'); w.sq(two,'start'); time.sleep(4); w.rows('only w2 started')
    elif k == 'no-restart': pass
    elif k == 'wait': again(); time.sleep(3); w.waiter = w.bg(two,'status','--wait','60000','x.test.mjs'); time.sleep(2)
    elif k == 'peer-withdrawn': again(); time.sleep(3); w.dep(one,3); time.sleep(3)
    elif k == 'peer-stopped': again(); time.sleep(3); w.sq(one,'stop'); time.sleep(3)
    elif k == 'peer-runner-killed': again(); time.sleep(3); os.kill(int([s for s in w.starts() if s.startswith('w1 dep 2')][-1].split()[-1]), signal.SIGKILL); time.sleep(4)
    elif k == 'retry': again(); time.sleep(3); print(w.label, w.sq(two,'retry','x.test.mjs')[1][:200]); time.sleep(2)
    elif k == 'there-and-back': again(); time.sleep(3); w.dep(two,3); time.sleep(2); w.dep(two,2); time.sleep(3)
    elif k == 'run': again(); time.sleep(3); w.bg(two,'run','x.test.mjs','--wait','60000'); time.sleep(3)
    w.rows('just before the result')
def scenario(w):
    one, two = w.one, w.two; w.mark = len(w.starts())
    if name == 'retry': p = w.bg(two,'retry','x.test.mjs'); w.until('x runs', lambda: w.runs('w2',1), 12); w.saves(two,2); w.rows('retry runs, saves')
    elif name == 'retry-restart': p = w.bg(two,'retry','x.test.mjs'); w.until('x runs', lambda: w.runs('w2',1), 12); w.sq(two,'stop'); w.rows('stopped'); w.sq(two,'start'); time.sleep(3); w.saves(two,2); w.rows('restarted, saves')
    elif name == 'edit': w.dep(two,2); w.until('x runs', lambda: w.runs('w2',2)); w.saves(two,2); w.rows('x runs, saves')
    elif name == 'edit-back': w.dep(two,2); w.until('x runs', lambda: w.runs('w2',2)); w.dep(two,1); time.sleep(2); w.saves(two,1); w.rows('withdrawn, content back')
    elif name == 'edit-restart': w.dep(two,2); w.until('x runs', lambda: w.runs('w2',2)); w.sq(two,'stop'); w.rows('stopped'); w.sq(two,'start'); time.sleep(3); w.rows('started'); w.saves(two,2); w.rows('saves')
    elif name in ('peer','peer-restart','peer-late','peer-kill'):
        w.dep(one,2); w.until('x runs in w1', lambda: w.runs('w1',2)); w.saves(one,1)
        if name == 'peer-late': w.saves(two,2)
        w.dep(two,2); time.sleep(3); w.rows('both want x')
        if name == 'peer-kill':
            for p in list(w.daemon()): os.kill(p, signal.SIGKILL)
            time.sleep(1); w.rows('daemon killed'); w.sq(one,'start'); w.sq(two,'start'); time.sleep(4)
        if name == 'peer-restart':
            for i in range(2): w.sq(two,'stop'); w.sq(two,'start'); time.sleep(3)
        w.rows('before saves'); w.saves(two,3); w.rows('after saves')
    elif name == 'kill-runner':
        w.dep(two,2); w.until('x runs', lambda: w.runs('w2',2)); os.kill(int(w.starts()[-1].split()[-1]), signal.SIGKILL); time.sleep(3); w.rows('runner killed'); w.saves(two,2); w.rows('saves')
    elif name == 'kill-daemon':
        w.dep(two,2); w.until('x runs', lambda: w.runs('w2',2)); [os.kill(p, signal.SIGKILL) for p in list(w.daemon())]; time.sleep(1); w.rows('killed'); w.sq(two,'start'); w.sq(one,'start'); time.sleep(4); w.rows('started'); w.saves(two,2); w.rows('saves')
    elif name == 'fail-retry':
        w.dep(two,2); w.until('x runs', lambda: w.runs('w2',2)); (w.base/'bad').write_text(''); w.go(True); w.until('x fails', lambda: w.x(two)[3]=='fail'); (w.base/'bad').unlink(); time.sleep(3); w.go(False); w.saves(two,3); w.rows('x failed, saves'); w.mark=len(w.starts()); w.bg(two,'retry','x.test.mjs'); w.until('x runs again', lambda: w.runs('w2',2), 12); w.saves(two,1); w.rows('retry runs')
    elif name.startswith('late-'): late(w); two = w.two
    elif name == 'switch-branch':
        w.dep(two,2); w.sh(two,'git','commit','-qam','two'); w.until('x runs', lambda: w.runs('w2',2)); w.sh(two,'git','checkout','-q','--detach','main'); time.sleep(2); w.saves(two,1); w.sh(two,'git','checkout','-q','two','-f'); time.sleep(2); w.saves(two,1); w.rows('branch there and back')
    w.go(True); done = w.until('nothing waits', lambda: w.x(two)[0] is None and w.x(one)[0] is None and w.x(two)[2]=='current', 30); time.sleep(1.5); w.rows('result here')
    e = [done, w.x(one), w.x(two)]
    for a in (['--wait','20000'],['--wait','20000','x.test.mjs']):
        t = time.monotonic(); rc, out = w.sq(two,'status',*a); q = time.monotonic()-t; e.append((rc, q > 10)); print(f'  {w.label} status {" ".join(a)} exit {rc} {q:.1f} s | {out.splitlines()[0][:110] if out else ""}')
    left = w.sql('select path,pending from test_file_keys where pending is not null'); e.append(left)
    for t in (one,two): w.sq(t,'stop')
    ends[w.label] = e; print('END', name, mode, w.label, e, flush=True)
import threading
ts = [threading.Thread(target=lambda l=l, p=p: scenario(World(l,p))) for l,p in (a.split('=') for a in sys.argv[4:])]
[t.start() for t in ts]; [t.join() for t in ts]
print('SUM', name, mode, 'SAME' if len(ends)==len(ts) and len({repr(v) for v in ends.values()})==1 else 'DIFFERENT', ends)

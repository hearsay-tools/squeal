"""lock.py <work> <seed> <label=package> <label=package>: the same steps in two worlds, all rows compared after each save."""
import sys, json, os, random, time, contextlib, sqlite3, shutil, subprocess as sp, uuid
from pathlib import Path
top, seed = Path(sys.argv[1]).resolve(), int(sys.argv[2]); rng = random.Random(seed); N, M = 14, 6
mode = 'lookup-only' if seed % 4 == 0 else 'lookup-then-run-missing'
class World:
    def __init__(s, label, pkg):
        s.label, s.pkg = label, Path(pkg).resolve(); b = s.base = top/label; b.mkdir(parents=True); (b/'home').mkdir(); (b/'tmp').mkdir(); (b/'run').mkdir(mode=0o700); s.names = {}
        s.env = dict(HOME=str(b/'home'), PATH=f'{os.path.dirname(shutil.which("node"))}:/usr/bin:/bin', TMPDIR=str(b/'tmp'), XDG_RUNTIME_DIR=str(b/'run'), LANG='C.UTF-8', GIT_CONFIG_NOSYSTEM='1',
          **{f'GIT_{x}_{y}': 'load@example.org' for x in ('AUTHOR','COMMITTER') for y in ('NAME','EMAIL')})
        s.t = [b/'w1', b/'w2']; o = s.t[0]; (o/'src').mkdir(parents=True)
        (o/'squeal.config.json').write_text(json.dumps(dict(baseline=dict(onStart=mode), nodeTest=[dict(name='app', include=['t*.test.mjs'])], coverage=dict(enabled=False), lint=dict(enabled=False))))
        (o/'package.json').write_text('{"type":"module"}'); (o/'.gitignore').write_text('node_modules/\n')
        for m in range(M): (o/f'src/m{m}.mjs').write_text('export const ok = true;\n')
        for n in range(N): (o/f't{n:02}.test.mjs').write_text(test(n))
        for a in (['init','-q','-b','main'],['add','.'],['commit','-qm','first'],['worktree','add','-q','-b','w2',str(s.t[1])]): s.sh(0,'git',*a)
        for t in s.t: (t/'node_modules').mkdir()
        time.sleep(2.3); (b/'go').write_text('')
        for i in (0,1): s.sq(i,'start'); s.sq(i,'run','--all','--wait','60000')
    def sh(s, i, *a):
        try: p = sp.run([str(x) for x in a], cwd=s.t[i], env=s.env, capture_output=True, text=True, timeout=90); return p.returncode, (p.stdout+p.stderr).strip()
        except sp.TimeoutExpired: return 'cut', ''
    def sq(s, i, *a): return s.sh(i, s.pkg/'bin/squeal', *a)
    def sql(s, q):
        for _ in range(60):
            try:
                with contextlib.closing(sqlite3.connect(f'file:{s.t[0]}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=5)) as db: db.execute('begin'); return [db.execute(x).fetchall() for x in q]
            except sqlite3.OperationalError: time.sleep(.1)
        raise SystemExit('store')
    def view(s):
        rows, states, meta = s.sql(["select substr(w.root,-2),k.path,k.key,k.revision,k.pending,(select coalesce(max(number),0) from revisions r where r.worktree_id=w.id),(select cast(value as integer) from meta where key='dev.ledger.'||w.id||'.listed') from test_file_keys k join worktrees w on w.id=k.worktree_id order by 1,2",
          "select substr(w.root,-2),c.test_path,c.kind,s.validity,s.outcome,s.pending_phase from known_states s join checks c on c.id=s.check_id join worktrees w on w.id=s.worktree_id where c.kind in ('file','test') order by 1,2,3", "select 1"])
        out, raw = [], []
        for t,p,k,r,q,last,listed in rows:
            if k: k = s.names.setdefault(p,{}).setdefault(k, len(s.names[p]))
            eff = r if listed is None or listed > (last or 0) else max(r, listed)
            out.append((t,p,k,q,(last or 0)-eff)); raw.append((t,p,k,r,q,last,listed))
        return out, states, raw
    def calm(s, sec):
        """The same view twice, nothing waits or lags (unless it stays so until the end of the time)."""
        end, before = time.monotonic()+sec, None
        while time.monotonic() < end:
            v = s.view()
            if v == before and all(x[3] is None and x[4] == 0 and x[2] is not None for x in v[0]): return v
            before = v; time.sleep(.5)
        return s.view()
def test(n, note=''):
    return ("import test from 'node:test';\nimport assert from 'node:assert';\nimport {existsSync} from 'node:fs';\nimport {setTimeout} from 'node:timers/promises';\n"
      f"import {{ok}} from './src/m{n%M}.mjs';\ntest('t{n:02} works', async () => {{ while (!existsSync('../go')) await setTimeout(50); assert.ok(ok); }});\n{note}")
worlds = [World(*a.split('=')) for a in sys.argv[3:]]; found = []; held = 0
def both(f): return [f(w) for w in worlds]
def compare(what, sec=30):
    v = both(lambda w: w.calm(sec)); n = 0
    for name, a, b in (('ROW',v[0][0],v[1][0]),('STATE',v[0][1],v[1][1])):
        d = sorted(set(map(repr,a)) ^ set(map(repr,b))); n += len(d)
        if d: found.append(f'{what} {name}'); print('DIFF', what, name, len(d), *[f'\n     {"only "+worlds[0].label if x in set(map(repr,a)) else "only "+worlds[1].label} {x}' for x in d[:12]], flush=True)
    r = v[1][2]; print(f'{what}: {len(v[0][0])} rows, {len(v[0][1])} states, {n} differ; {worlds[1].label}: {sum(x[3] < x[5] for x in r)} rows of an older revision, {worlds[0].label}: {sum(x[3] < x[5] for x in v[0][2])}', flush=True)
print('SEED', seed, mode, both(lambda w: w.sq(0,'--version')[1])); compare('setup')
val = {(i,m): True for i in (0,1) for m in range(M)}
for step in range(16):
    i, m, n = rng.randrange(2), rng.randrange(M), rng.randrange(N); op = 'share' if step in (3,8,13) else rng.choice(['break','note','note','test','delete','restart','retry','queue','commit'])
    ok = rng.random() < .6; what = f'step {step} {op} w{i+1} m{m} t{n:02}'
    put = lambda j, k, good, note: [ (w.t[j]/f'src/m{k}.mjs').write_text(f'export const ok = {str(good).lower()};\n// {note}\n') for w in worlds]
    if op == 'break': val[i,m] = ok; put(i,m,ok,step)
    elif op == 'note': put(i,m,val[i,m],step)
    elif op == 'test': both(lambda w: (w.t[i]/f't{n:02}.test.mjs').write_text(test(n,f'// {step}\n')))
    elif op == 'delete': both(lambda w: (w.t[i]/f't{n:02}.test.mjs').unlink(missing_ok=True))
    elif op == 'restart': both(lambda w: (w.sq(i,'stop'), w.sq(i,'start')))
    elif op == 'retry': both(lambda w: w.sq(i,'retry',f't{n:02}.test.mjs'))
    elif op == 'commit': both(lambda w: (w.sh(i,'git','add','-A'), w.sh(i,'git','commit','-q','--allow-empty','-m',str(step))))
    elif op == 'queue':  # the work waits over two saves and a restart
        both(lambda w: (w.base/'go').unlink()); put(i,m,val[i,m],f'q{step}'); time.sleep(2); put(i,(m+1)%M,val[i,(m+1)%M],f'q{step}'); time.sleep(2)
        both(lambda w: (w.sq(i,'stop'), w.sq(i,'start'))); time.sleep(3); put(i,(m+2)%M,val[i,(m+2)%M],f'q{step}'); time.sleep(3); both(lambda w: (w.base/'go').write_text(''))
    elif op == 'share':  # both trees want the same key, one runs it, the other restarts and saves something else
        both(lambda w: (w.base/'go').unlink()); val[0,m] = val[1,m] = ok
        put(0,m,ok,f's{step}'); time.sleep(3); both(lambda w: w.sq(1,'stop')); put(1,m,ok,f's{step}'); both(lambda w: w.sq(1,'start')); time.sleep(4)
        both(lambda w: (w.sq(1,'stop'), w.sq(1,'start'))); time.sleep(4); both(lambda w: (w.t[1]/f'README{step}.mjs').write_text('export const a = 1;\n')); put(1,(m+1)%M,val[1,(m+1)%M],f's{step}'); time.sleep(4)
        w = worlds[1]; q = [x for x in w.view()[2] if x[4]]; held += len(q); print('   waiting at', w.label, [(x[0],x[1][:3],x[3],x[4],x[5]) for x in q]); both(lambda w: (w.base/'go').write_text(''))
    if op != 'retry': compare(what, 20)
    a = both(lambda w: w.sq(i,'status','--wait','30000')[0])
    if a[0] != a[1]: print('EXIT', what, a); found.append(f'{what} exit {a}')
    if step % 5 == 4: compare(f'{what} after status --wait', 12)
both(lambda w: [w.sq(i,'run','--all','--wait','60000') for i in (0,1)]); compare('end')
both(lambda w: [w.sq(i,'stop') for i in (0,1)])
print('SUM lock', seed, [w.label for w in worlds], 'DIFFERENT' if found else 'SAME', 'rows held in the queue at a share', held, found, flush=True)

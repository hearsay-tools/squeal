"""repeat.py <n>: work-waiters n times; the state of the daemon when it is red."""
import sys, glob, sqlite3, probe; from probe import *; import routes
def store(w):
    for f in sorted(glob.glob(w.p + '/.git/squeal/*.sqlite')):
        try:
            db = sqlite3.connect(f'file:{f}?mode=ro', uri=True); db.text_factory = lambda b: b.decode(errors='replace')
            for (t,) in db.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall():
                rows = db.execute(f'SELECT * FROM "{t}" LIMIT 60').fetchall(); print('TABLE', f.rsplit('/', 1)[1], t, len(rows))
                for r in rows: print('   ', repr(r)[:900])
        except Exception as e: print('DUMP', f, repr(e))
def dump(w):
    store(w)
    for f in glob.glob(w.p + '/.git/squeal/logs/*'): say('LOG', f, '\n' + open(f, errors='replace').read()[-6000:])
    show = lambda: sp.run(['ps', '-axww', '-o', 'pid=,ppid=,stat=,etime=,time=,wchan:24=,command='], capture_output=True, text=True).stdout
    say('PS\n' + '\n'.join(r[:400] for r in show().splitlines() if w.dir in r or 'runner-host' in r))
    for args in (['status', '--full'], ['status', '--wait', '60000'], ['status', '--wait', '20000', '--json']): say(args, w.squeal(*args, show=False).stdout[-5000:])
    say('PS\n' + '\n'.join(r[:400] for r in show().splitlines() if w.dir in r or 'runner-host' in r))
    w.put('a.mjs', 'export const a = 3;\n'); time.sleep(5); say('after one more edit', w.squeal('status', '--wait', '20000', show=False).stdout[-3000:])
    for t in (w.p, w.dir + '/b'): say('TREE', t, sp.run(['git', 'status', '--porcelain=v2', '--branch', '--ignored', '-uall'], cwd=t, capture_output=True, text=True).stdout)
    say('RESTART', w.squeal('stop', show=False).stdout[-500:], w.squeal('start', show=False).stdout[-1500:]); w.put('a.mjs', 'export const a = 4;\n'); say('after the restart', w.squeal('status', '--wait', '20000', show=False).stdout[-3000:])
    for f in glob.glob(w.p + '/.git/squeal/logs/daemon*'): say('LOG', f, '\n' + open(f, errors='replace').read()[-3000:])
close = World.close
def closing(w):
    global first
    if FAILS: dump(w)
    elif first: first = False; print('A GREEN ROUND'); store(w)
    close(w)
World.close = closing; first = True; red = 0; n = int(sys.argv[1])
for i in range(n):
    FAILS.clear(); print(f'::group::{i}', flush=True)
    try: routes.work(True)
    except BaseException as e: FAILS.append(f'CRASHED {e!r}')
    print('::endgroup::', flush=True); print('ROUND', i, 'RED ' + '; '.join(FAILS) if FAILS else 'green', flush=True); red += bool(FAILS)
print(f'RED {red} of {n}'); sys.exit(bool(red))

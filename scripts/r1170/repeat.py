"""repeat.py <n>: work-waiters n times; the state of the daemon when it is red."""
import sys, glob, probe; from probe import *; import routes
def dump(w):
    for f in glob.glob(w.p + '/.git/squeal/logs/*'): say('LOG', f, '\n' + open(f, errors='replace').read()[-6000:])
    show = lambda: sp.run(['ps', '-axww', '-o', 'pid=,ppid=,stat=,etime=,time=,wchan:24=,command='], capture_output=True, text=True).stdout
    say('PS\n' + '\n'.join(r[:400] for r in show().splitlines() if w.dir in r or 'runner-host' in r))
    for args in (['status', '--full'], ['status', '--wait', '60000'], ['status', '--wait', '20000', '--json']): say(args, w.squeal(*args, show=False).stdout[-5000:])
    say('PS\n' + '\n'.join(r[:400] for r in show().splitlines() if w.dir in r or 'runner-host' in r))
    w.put('a.mjs', 'export const a = 3;\n'); time.sleep(5); say('after one more edit', w.squeal('status', '--wait', '20000', show=False).stdout[-3000:])
close = World.close
def closing(w):
    if FAILS: dump(w)
    close(w)
World.close = closing; red = 0; n = int(sys.argv[1])
for i in range(n):
    FAILS.clear(); print(f'::group::{i}', flush=True)
    try: routes.work(True)
    except BaseException as e: FAILS.append(f'CRASHED {e!r}')
    print('::endgroup::', flush=True); print('ROUND', i, 'RED ' + '; '.join(FAILS) if FAILS else 'green', flush=True); red += bool(FAILS)
print(f'RED {red} of {n}'); sys.exit(bool(red))

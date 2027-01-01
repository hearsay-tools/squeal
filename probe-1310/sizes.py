"""sizes.py <stable|base|head> <peers> <tries>: MODE=sizes. Edits a source that 1, 4 or 200 tests import, one after the
other, in a worktree beside busy ones or alone. When has every one of them a result? From the store's runs."""
import os, sys, json, sqlite3, time, subprocess as sp
from pathlib import Path as P
who = sys.argv[1]; os.environ['BETA'] = os.environ.get('BIN_' + who.upper(), ''); sys.argv[1] = 'stable' if who == 'stable' else 'beta'
code = open(P(__file__).parent / 'far.py').read(); exec(code[:code.index('bedding = clone()')])
LIMIT = float(os.environ.get('LIMIT', 45))
def runs(r, at, since):
    k = sqlite3.connect(f"file:{r}/.git/squeal/store.sqlite?mode=ro", uri=True, timeout=5); w = k.execute('select id from worktrees where root=?', [str(at)]).fetchone()
    return [(a / 1000 - since, (b or 0) / 1000 - since, end, [f['path'] for f in json.loads(files)]) for a, b, end, files in k.execute('select started_at,ended_at,end_state,test_files from runs where worktree_id=? and started_at>? order by started_at', [*w, since * 1000])]
def one(s, r, n, value):
    f = s.at / ('src/x.mjs' if n == 1 else f'src/x{n}.mjs'); want = {'t/x.test.mjs'} if n == 1 else {f't/of{n}-{i}.test.mjs' for i in range(n)}
    t = time.time(); f.write_text(f'export const v={value};export const x=1;\n'); s.tool(f); got = []
    while time.time() - t < LIMIT:
        time.sleep(.25 if n < 200 else 1); got = [x for x in runs(r, s.at, t) if x[2] == 'completed']
        if want <= {p for x in got for p in x[3]}: break
    done = {p for x in got for p in x[3]} & want; mine = [x for x in runs(r, s.at, t) if want & set(x[3])]
    return dict(files=n, all=round(max(x[1] for x in got if want & set(x[3])), 2) if done == want else None, done=len(done), first=round(min(x[1] for x in got if want & set(x[3])), 2) if done else None, start=round(mine[0][0], 2) if mine else None, runs=len(mine), widest=max((len(x[3]) for x in mine), default=0))
h, r, env, all_ = clone(); table = []
try:
    for n in range(tries):
        for s in all_[1:]: f = s.at / 'src/slow.mjs'; f.write_text(f'export const nap={NAP + n};\n'); s.tool(f)
        s = add(h, r, env, f'new{n}'); s.start(); time.sleep(4 if peers else 2)
        for size in map(int, os.environ.get('SIZES', '1,4,200').split(',')):
            c0 = stat(); got = one(s, r, size, n + 1); c1 = stat(); got['cpu'] = round(c1[0] - c0[0], 1); table.append(got); print('SIZE', who, 'peers', peers, json.dumps(got), 'load', open('/proc/loadavg').read().split()[0], [counts(p.cli('status')[1]) for p in all_[1:3]], flush=True); time.sleep(.5)
        s.cli('stop')
finally:
    for s in all_: s.cli('stop')
    time.sleep(1); shutil.rmtree(h, ignore_errors=True)

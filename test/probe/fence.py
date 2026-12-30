"""PROBE ONLY (032-1227): when a wait answers in a new worktree beside one with results, and once all its lists are read.
fence.py <base package> <head package> <project> <scenario>"""
import json, os, re, statistics, subprocess as sp, sys, time
from pathlib import Path
pk = dict(base=Path(sys.argv[1]).resolve(), head=Path(sys.argv[2]).resolve()); one = Path(sys.argv[3]).resolve(); kind = sys.argv[4]
B = Path(os.environ['RUNNER_TEMP']) / 'fw'; H = B / 'home'
for d in (H / '.config/squeal', B / 'tmp', B / 'run'): d.mkdir(parents=True)
(B / 'run').chmod(0o700); real = os.path.expanduser('~')
env = dict(HOME=str(H), PATH=os.environ['PATH'], TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8', COREPACK_HOME=real + '/.cache/node/corepack', npm_config_store_dir=os.environ['STORE'],
           GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
def run(cwd, *a, wait=400):
    p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait); return p.returncode, (p.stdout + p.stderr).strip()
def say(**k): print('FENCE', json.dumps(dict(kind=kind, **k)), flush=True)
state = one / '.git/squeal'
logs = lambda: '\n'.join(p.read_text(errors='replace') for p in state.rglob('*.log'))
stat = lambda: [int(x) for x in open('/proc/stat').readline().split()[1:9]]
tests = run(one, 'git', 'ls-files', 'packages/*/src/*.test.ts')[1].splitlines()
names = tests[::max(1, len(tests) // 24)][:24]
sq = pk['head'] / 'bin/squeal'; zero = time.time(); run(one, sq, 'start')
run(one, sq, 'run', 'tests', *names, '--wait', '300000')
end = time.time() + 150
while time.time() < end and 'stored for other worktrees' not in logs(): time.sleep(.5)
good = [f for f in names if (lambda o: 'no known failures' in o and 'current result' in o)(run(one, sq, 'status', f)[1])]
# A source file with few readers, all of them among those with a result, or the one with the fewest.
best = None
for f in good:
    src = f.replace('.test.ts', '.ts')
    if (one / src).exists():
        o = run(one, sq, 'status', src)[1]; m = re.search(r'it selects the (\d+) test file', o)
        if m and (best is None or int(m[1]) < best[0]): best = (int(m[1]), src)
say(tests=len(tests), good=len(good), source=best, ready=round(time.time() - zero, 1)); run(one, sq, 'stop')
what = dict(named1=[good[3]], named10=good[:10], source=[best[1]], whole=[])[kind]
for n, code in enumerate(['base', 'head', 'head', 'base']):
    sq = pk[code] / 'bin/squeal'; t = B / f't{n}'; run(one, 'git', 'worktree', 'add', '-q', '-b', f'probe-{n}', t)
    p = sp.run(['corepack', 'pnpm', 'install', '--prefer-offline', '--frozen-lockfile'], cwd=t, capture_output=True, text=True, timeout=300)
    if p.returncode: say(install=(p.stdout + p.stderr)[-500:]); continue
    was = logs().count('all confirmed here'); s0 = stat(); at = time.time(); run(t, sq, 'start')
    c, o = run(t, sq, 'status', '--wait', '180000', *what); told = round(time.time() - at, 2)
    end = time.time() + 120
    while time.time() < end and logs().count('all confirmed here') == was: time.sleep(.2)
    read = round(time.time() - at, 1); u = [y - x for x, y in zip(s0, stat())]
    say(code=code, n=n, exit=c, told=told, all_read=read, steal=round(100 * u[7] / sum(u), 1), out=o[-330:], logs=[l[-120:] for l in logs().splitlines() if 'walks of test files' in l][-2:])
    # Nothing to wait for: how long a wait takes that can answer at once.
    time.sleep(3); took = []
    for _ in range(15):
        at = time.time(); run(t, sq, 'status', '--wait', '60000', *what); took.append(time.time() - at)
    # And with an edit of one source file before it.
    edit = t / best[1]; body = edit.read_text(); late = []
    for i in range(8):
        edit.write_text(body + f'\n// {i}\n'); at = time.time()
        run(t, sq, 'status', '--wait', '60000', *(what or [])); late.append(time.time() - at)
    say(code=code, n=n, still=[round(x, 3) for x in sorted(took)], median=round(statistics.median(took), 3), edits=[round(x, 2) for x in late], edit_median=round(statistics.median(late), 2))
    run(t, sq, 'stop'); time.sleep(2)

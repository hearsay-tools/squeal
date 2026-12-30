"""PROBE ONLY (032-1227): when is a named verdict told in a new worktree, and when is the list under it confirmed here?
fence.py <label> <package> <project>"""
import contextlib, json, os, re, shutil, sqlite3, subprocess as sp, sys, time
from pathlib import Path
label, package, one = sys.argv[1], Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve()
B = Path(os.environ['RUNNER_TEMP']) / 'fw'; H = B / 'home'
for d in (H / '.config/squeal', B / 'tmp', B / 'run'): d.mkdir(parents=True)
(B / 'run').chmod(0o700)
real = os.path.expanduser('~')
env = dict(HOME=str(H), PATH=os.environ['PATH'], TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8', COREPACK_HOME=real + '/.cache/node/corepack', npm_config_store_dir=os.environ['STORE'],
           GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
def run(cwd, *a, wait=400):
    p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait); return p.returncode, (p.stdout + p.stderr).strip()
def say(**k): print('FENCE', json.dumps(dict(label=label, **k)), flush=True)
sq = package / 'bin/squeal'; state = one / '.git/squeal'
logs = lambda: '\n'.join(p.read_text(errors='replace') for p in state.rglob('*.log'))
stat = lambda: [int(x) for x in open('/proc/stat').readline().split()[1:9]]
all_tests = [f for f in run(one, 'git', 'ls-files', 'packages/*/src/*.test.ts')[1].splitlines()]
names = all_tests[::max(1, len(all_tests) // 24)][:24]
zero = time.time(); say(tests=len(all_tests), start=run(one, sq, 'start')[1][-200:])
c, o = run(one, sq, 'run', 'tests', *names, '--wait', '300000'); say(first=c, took=round(time.time() - zero, 1), out=o[-500:])
end = time.time() + 150
while time.time() < end and 'stored for other worktrees' not in logs(): time.sleep(.5)
say(listed=round(time.time() - zero, 1), logs=[l[-150:] for l in logs().splitlines() if 'walks of test files' in l][-3:])
good = []
for f in names:
    c, o = run(one, sq, 'status', f)
    if 'no known failures' in o and 'current result' in o: good.append(f)
say(good=len(good)); run(one, sq, 'stop')
for n, count in enumerate([1, 10, 1, 10]):
    if len(good) < count: continue
    t = B / f't{n}'; run(one, 'git', 'worktree', 'add', '-q', '-b', f'probe-{label}-{n}', t)
    p = sp.run(['corepack', 'pnpm', 'install', '--prefer-offline', '--frozen-lockfile'], cwd=t, capture_output=True, text=True, timeout=300); c, o = p.returncode, p.stdout + p.stderr
    if c: say(install=c, out=o[-600:]); continue
    files = [good[(n * 3) % len(good)]] if count == 1 else good[:count]
    was = logs().count('all confirmed here'); s0 = stat(); at = time.time(); run(t, sq, 'start'); a = round(time.time() - at, 2)
    c, o = run(t, sq, 'status', '--wait', '120000', *files); b = round(time.time() - at, 2)
    c2, o2 = run(t, sq, 'run', 'tests', *files, '--wait', '120000'); d = round(time.time() - at, 2)
    end = time.time() + 90
    while time.time() < end and logs().count('all confirmed here') == was: time.sleep(.2)
    s1 = stat(); u = [y - x for x, y in zip(s0, s1)]
    say(files=count, started=a, told=b, exit=c, confirmed=d, exit2=c2, all_confirmed=round(time.time() - at, 1), steal=round(100 * u[7] / sum(u), 1), out=o[-260:], out2=o2[-300:], logs=[l[-170:] for l in logs().splitlines() if 'walks of test files' in l][-3:])
    run(t, sq, 'stop'); time.sleep(2)

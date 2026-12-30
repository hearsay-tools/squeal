"""PROBE ONLY (032-1227). facts.py stable <stable> <beta> <clone a> <clone b> | facts.py lists <beta> <clone> <distance,...>"""
import json, os, re, subprocess as sp, sys, time
from pathlib import Path
B = Path(os.environ['RUNNER_TEMP']) / 'fw'; H = B / 'home'; real = os.path.expanduser('~')
for d in (H / '.config/squeal', B / 'tmp', B / 'run'): d.mkdir(parents=True)
(B / 'run').chmod(0o700)
env = dict(HOME=str(H), PATH=os.environ['PATH'], TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8', COREPACK_HOME=real + '/.cache/node/corepack',
           npm_config_store_dir=os.environ['STORE'], GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
def run(cwd, *a, wait=400):
    p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait); return p.returncode, (p.stdout + p.stderr).strip()
def say(**k): print('FACT', json.dumps(k), flush=True)
stat = lambda: [int(x) for x in open('/proc/stat').readline().split()[1:9]]
SOURCE = 'packages/web/src/components/app-shell-main-region.ts'
def logs(one): return '\n'.join(p.read_text(errors='replace') for p in (one / '.git/squeal').rglob('*.log'))
def first(one, sq, beta):
    """One worktree with results of 24 test files, and its lists stored."""
    tests = run(one, 'git', 'ls-files', 'packages/*/src/*.test.ts')[1].splitlines()
    names = tests[::max(1, len(tests) // 24)][:24]
    run(one, sq, 'start'); c, o = run(one, sq, 'run', 'tests', *names, '--wait', '300000')
    end = time.time() + 150
    while beta and time.time() < end and 'stored for other worktrees' not in logs(one): time.sleep(.5)
    good = [f for f in names if (lambda o: 'no known failures' in o and 'current result' in o)(run(one, sq, 'status', f)[1])]
    say(ready=str(sq), run=c, good=len(good), tail=o[-200:], one=run(one, sq, 'status', names[3])[1][:500]); time.sleep(5); run(one, sq, 'stop'); return names, good
def tree(one, name, at='HEAD'):
    t = B / name; run(one, 'git', 'worktree', 'add', '-q', '--detach', t, at)
    p = sp.run(['corepack', 'pnpm', 'install', '--prefer-offline', '--frozen-lockfile'], cwd=t, capture_output=True, text=True, timeout=300)
    if p.returncode: say(install=(p.stdout + p.stderr)[-300:], at=at)
    return t, p.returncode == 0
if sys.argv[1] == 'stable':
    st, be = (Path(p).resolve() / 'bin/squeal' for p in sys.argv[2:4]); a, b = (Path(p).resolve() for p in sys.argv[4:6])
    names, ga = first(a, st, False); _, gb = first(b, be, True)
    good = gb
    kinds = dict(named10=good[:10], named1=[good[3]], whole=[], source=[SOURCE])
    n = 0
    for kind, what in kinds.items():
        for code in ('stable', 'beta'):
            one, sq = (a, st) if code == 'stable' else (b, be); n += 1
            t, ok = tree(one, f't{n}')
            if not ok: continue
            s0 = stat(); at = time.time(); run(t, sq, 'start'); c, o = run(t, sq, 'status', '--wait', '180000', *what)
            told = round(time.time() - at, 1); u = [y - x for x, y in zip(s0, stat())]
            say(kind=kind, code=code, exit=c, told=told, steal=round(100 * u[7] / sum(u), 1), out=o[-260:]); run(t, sq, 'stop'); time.sleep(2)
else:
    sq = Path(sys.argv[2]).resolve() / 'bin/squeal'; one = Path(sys.argv[3]).resolve(); first(one, sq, True)
    for d in sys.argv[4].split(','):
        at = run(one, 'git', 'rev-parse', f'HEAD~{d}')[1]; diff = len(run(one, 'git', 'diff', '--name-only', at, 'HEAD')[1].splitlines())
        t, ok = tree(one, f'd{d}', at)
        if not ok: continue
        was = logs(one).count('all confirmed here'); begin = time.time(); run(t, sq, 'start'); end = begin + 200
        while time.time() < end and logs(one).count('all confirmed here') == was: time.sleep(.5)
        lines = [l.split('walks of test files: ')[1] for p in (one / '.git/squeal').rglob('*.log') if p.stat().st_mtime >= begin for l in p.read_text(errors='replace').splitlines() if 'walks of test files: ' in l]
        keep = [l for l in lines if 'taken over' in l and not l.startswith('0 taken') or 'another here' in l]
        say(behind=int(d), files_changed=diff, seconds=round(time.time() - begin), confirmed=logs(one).count('all confirmed here') > was, lines=keep[-8:]); run(t, sq, 'stop'); time.sleep(2)

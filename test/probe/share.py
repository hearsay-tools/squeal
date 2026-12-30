"""PROBE ONLY (032-1227): is a pass told in a worktree that has a file which the list, taken from another worktree, lacks?
share.py <package> <extra tests> <mode: look|ask|run>"""
import contextlib, json, os, shutil, sqlite3, subprocess as sp, sys, threading, time
from pathlib import Path
package, extra, mode = Path(sys.argv[1]).resolve(), int(sys.argv[2]), sys.argv[3]
B = Path(os.environ['RUNNER_TEMP']) / f'w-{extra}-{mode}'; H = B / 'home'
for d in (H / '.config/squeal', B / 'tmp', B / 'run'): d.mkdir(parents=True)
(B / 'run').chmod(0o700)
env = dict(HOME=str(H), PATH=f"{os.path.dirname(shutil.which('node'))}:/usr/bin:/bin", TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8',
           GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
def run(cwd, *a, wait=300):
    p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait); return p.returncode, (p.stdout + p.stderr).strip()
def must(cwd, *a):
    c, o = run(cwd, *a)
    if c: raise SystemExit(f'{a[:3]}: {c} {o[-1500:]}')
    return o
def say(**k): print('SHARE', json.dumps(dict(extra=extra, mode=mode, **k)), flush=True)
sq = package / 'bin/squeal'
one, two = B / 'one', B / 'two'
TESTS = ['alias', 'ending']
files = {'.gitignore': 'node_modules/\n', 'package.json': json.dumps(dict(name='share-fixture', private=True, type='module', devDependencies=dict(vitest='5.0.3', vite='8.4.0'))),
    'vitest.config.mjs': "export default { resolve: { alias: { '@': import.meta.dirname + '/src' } }, test: { include: ['test/*.test.ts'], maxWorkers: 2 } };\n",
    'squeal.config.json': json.dumps(dict(coverage=dict(enabled=False))),
    'src/twin.js.jsx': 'export const v = 1;\n',
    'test/alias.test.ts': "import { expect, it } from 'vitest';\nconst m = await import('@/later').catch(() => ({ v: 1 }));\nit('alias', () => expect(m.v).toBe(1));\n",
    'test/ending.test.ts': "import { expect, it } from 'vitest';\nimport { v } from '../src/twin.js';\nit('ending', () => expect(v).toBe(1));\n"}
for i in range(extra):
    files[f'src/m{i:04}.ts'] = f'export const v = {i};\n'
    files[f'test/x{i:04}.test.ts'] = f"import {{ expect, it }} from 'vitest';\nimport {{ v }} from '../src/m{i:04}';\nit('x{i}', () => expect(v).toBe({i}));\n"
for p, t in files.items(): (one / p).parent.mkdir(parents=True, exist_ok=True); (one / p).write_text(t)
must(one, 'npm', 'install', '--no-audit', '--no-fund', '--ignore-scripts')
must(one, 'git', 'init', '-q', '-b', 'main'); must(one, 'git', 'add', '.'); must(one, 'git', 'commit', '-qm', 'first')
state = one / '.git/squeal'
def sql(q, *a):
    try:
        with contextlib.closing(sqlite3.connect(f'file:{state}/store.sqlite?mode=ro', uri=True, timeout=10)) as db: return db.execute(q, a).fetchall()
    except sqlite3.OperationalError as e: return []
logs = lambda: '\n'.join(p.read_text(errors='replace') for p in state.rglob('*.log'))
must(one, sq, 'start')
c, o = run(one, sq, 'run', '--all', '--wait', '200000'); say(first=c, out=o[-160:])
end = time.time() + 60
while time.time() < end and 'stored for other worktrees' not in logs(): time.sleep(.3)
say(logs=[l[-170:] for l in logs().splitlines() if 'walks of test files' in l][-3:], files=[str(p.relative_to(state)) for p in state.rglob('*.log')][:6])
# The second worktree has both files, and they make both tests fail.
must(one, 'git', 'worktree', 'add', '-q', '-b', 'two', two)
(two / 'src/later.ts').write_text('export const v = 2;\n'); (two / 'src/twin.ts').write_text('export const v = 2;\n')
must(two, 'git', 'add', '.'); must(two, 'git', 'commit', '-qm', 'two')
must(B, 'cp', '-a', one / 'node_modules', two / 'node_modules')
c, o = run(two, 'node', 'node_modules/vitest/vitest.mjs', 'run', 'test/alias.test.ts', 'test/ending.test.ts', '--reporter=json', f'--outputFile={B}/plain.json')
if not (B / 'plain.json').exists(): raise SystemExit(f'plain Vitest: {c} {o[-1500:]}')
say(plain={Path(r['name']).name: r['status'] for r in json.loads((B / 'plain.json').read_text())['testResults']})
Q = """select c.test_path,s.outcome,s.validity,s.origin_kind,k.key from known_states s join checks c on c.id=s.check_id join worktrees w on w.id=s.worktree_id
 left join test_file_keys k on k.worktree_id=s.worktree_id and k.path=c.test_path where w.root=? and c.test_path in ('test/alias.test.ts','test/ending.test.ts')"""
zero = time.time(); stop = threading.Event(); line = {}
def poll():
    while not stop.is_set():
        for p, *s in sql(Q, str(two)):
            s[-1] = (s[-1] or '')[:8]; seen = line.setdefault(p[5:-8], [])
            if not seen or seen[-1][1] != s: seen.append((round(time.time() - zero, 2), s))
        time.sleep(.04)
w = threading.Thread(target=poll); w.start()
def cli(name, *a):
    at = time.time(); c, o = run(two, sq, *a, wait=200); say(cli=name, began=round(at - zero, 2), took=round(time.time() - at, 2), exit=c, out=o[:700])
cli('start', 'start')
if mode == 'ask':
    cli('status --wait', 'status', '--wait', '60000', 'test/alias.test.ts', 'test/ending.test.ts')
if mode == 'run':
    cli('run --all', 'run', '--all', '--wait', '60000')
end = time.time() + 60; last = 0
while time.time() < end:
    if mode == 'look' and time.time() - last > 4 and last < zero + 14: cli('status', 'status', 'test/alias.test.ts', 'test/ending.test.ts'); last = time.time()
    if 'all confirmed here' in logs(): break
    time.sleep(.2)
say(confirmed='all confirmed here' in logs(), after=round(time.time() - zero, 1)); time.sleep(5)
if mode != 'look': cli('status after', 'status', 'test/alias.test.ts', 'test/ending.test.ts')
stop.set(); w.join()
say(line=line)
say(results=[(p[5:-8], k[:8], o, Path(r).name) for p, k, o, r in sql("select c.test_path,r.key,r.outcome,w.root from results r join checks c on c.id=r.check_id join worktrees w on w.id=r.worktree_id where c.test_path in ('test/alias.test.ts','test/ending.test.ts')")])
say(logs=[l[-200:] for l in logs().splitlines() if 'walks of test files' in l][-8:])
for t in (one, two): run(t, sq, 'stop')

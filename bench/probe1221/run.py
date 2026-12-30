"""PROBE BRANCH ONLY (032-1221): rows of the shared list table while a backlog finishes in one of several worktrees at different commits.
run.py <label> <package> <seconds> <out folder>"""
import collections, contextlib, hashlib, json, os, re, shutil, sqlite3, subprocess as sp, sys, time
from pathlib import Path
label, package, seconds, out = sys.argv[1], Path(sys.argv[2]).resolve(), int(sys.argv[3]), Path(sys.argv[4]).resolve()
FILES, MODULES, TREES = int(os.environ.get('FILES', 1000)), 500, 5
B = Path('/home/runner/w'); H = B / 'home'
out.mkdir(parents=True)
for d in (H / '.config/squeal', H / 'there', B / 'tmp', B / 'run'): d.mkdir(parents=True)
(B / 'run').chmod(0o700)
(H / 'ssh').write_text('#!/bin/sh\nset -eu\nHOME="${0%/*}/there"\nexport HOME\ncd "$HOME"\nfor cmd; do :; done\nexec sh -c "$cmd"\n')
(H / 'ssh').chmod(0o755)
node = os.path.dirname(shutil.which('node'))
env = dict(HOME=str(H), PATH=f'{H}:{node}:/usr/bin:/bin', TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8',
           GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
began = time.monotonic()
def say(*a): print(f'[{time.monotonic() - began:6.1f}]', *a, flush=True)
def run(cwd, *a, ok=True, wait=400):
    p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait)
    if ok and p.returncode: raise RuntimeError(f'{a[:4]}: {p.returncode} {p.stdout[-800:]} {p.stderr[-1500:]}')
    return (p.stdout + p.stderr).strip()
sq = [package / 'bin/squeal']
trees = [B / f'w{i}' for i in range(1, TREES + 1)]
one = trees[0]
part = lambda i: f'packages/core/src/features/feature-number-{i // 10:03}/component-part-{i:04}.mjs'
def write(root):
    files = {'.gitignore': 'node_modules/\n', 'vitest.config.mjs': 'export default { test: { include: ["test/*.test.mjs"], maxWorkers: 4 } };\n',
             'package.json': json.dumps(dict(name='rows-fixture', private=True, type='module', devDependencies=dict(vitest='5.0.3', vite='8.4.0'))),
             'squeal.config.json': json.dumps(dict(coverage=dict(enabled=False))),
             'src/common.mjs': 'export const common = 1;\n', 'src/extra.mjs': 'export const extra = 1;\n'}
    for i in range(MODULES): files[part(i)] = f"import '/src/common.mjs';\nexport const v{i} = {i};\n".replace("'/src", "'" + '../' * 5 + 'src')
    for k in (0, 1): files[f'src/index{k}.mjs'] = ''.join(f"import '../{part(i)}';\n" for i in range(MODULES)) + f'export const index = {k};\n'
    for i in range(FILES):
        files[f'test/data/d{i:04}.json'] = json.dumps(dict(n=i)) + '\n'
        files[f'test/f{i:04}.test.mjs'] = f"import {{ readFileSync }} from 'node:fs';\nimport {{ expect, it }} from 'vitest';\nimport {{ index }} from '../src/index{i % 2}.mjs';\n" \
            f"it('f{i:04} index', () => expect(index).toBe({i % 2}));\nit('f{i:04} data', () => expect(JSON.parse(readFileSync('test/data/d{i:04}.json', 'utf8')).n).toBe({i}));\n"
    for p, t in files.items():
        (root / p).parent.mkdir(parents=True, exist_ok=True); (root / p).write_text(t)
one.mkdir(); write(one)
run(one, 'npm', 'install', '--no-audit', '--no-fund', '--ignore-scripts')
run(one, 'git', 'init', '-q', '-b', 'main'); run(one, 'git', 'add', '.'); run(one, 'git', 'commit', '-qm', 'first')
for n, t in enumerate(trees[1:], 2):
    run(one, 'git', 'worktree', 'add', '-q', '-b', t.name, t)
    (t / 'src/common.mjs').write_text(f'export const common = {n}; // {t.name}\n')      # another key for every file
    if n % 2:                                                                             # and another list for half of them
        f = t / 'src/index1.mjs'; f.write_text(f"import './extra{n}.mjs';\n" + f.read_text()); (t / f'src/extra{n}.mjs').write_text(f'export const e = {n};\n')
    run(t, 'git', 'add', '.'); run(t, 'git', 'commit', '-qm', t.name)
    run(B, 'cp', '-al', one / 'node_modules', t / 'node_modules')
run(B, 'cp', '-al', one / 'node_modules', H / 'there/node_modules')
(H / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(one): dict(target='fake', runners=['vitest'], lanes='all',
    start='eager', planning='remote', environmentMode='remote-key', whenLost='not-run', diskCheck=dict(enabled=False))})))
state = one / '.git/squeal'
def sql(q, *a):
    try:
        with contextlib.closing(sqlite3.connect(f'file:{state}/store.sqlite?mode=ro', uri=True, timeout=10)) as db: return db.execute(q, a).fetchall()
    except sqlite3.OperationalError as e: return [('error', str(e), 0, 0)]
def keys(): return [(Path(r[0]).name, *r[1:]) for r in sql('select w.root,count(*),count(k.key),sum(k.pending is not null) from test_file_keys k join worktrees w on w.id=k.worktree_id group by 1')]
time.sleep(3)
HOOK = lambda t, ev, **d: sp.run([str(x) for x in ([package / 'bin/squeal', 'hook', 'claude-code', ev] if (package / 'bundle.json').exists() else ['node', package / f'dist/{ev}.mjs'])],
    cwd=t, input=json.dumps(dict(d, cwd=str(t), session_id='11111111-1111-4111-8111-11111111111' + t.name[1], hook_event_name={'session-start': 'SessionStart', 'post-tool-batch': 'PostToolBatch'}[ev])),
    env=dict(env, CLAUDE_PLUGIN_ROOT=str(package), CLAUDE_PROJECT_DIR=str(t)), capture_output=True, text=True, timeout=20)
for t in trees:
    say(run(t, *sq, 'start', ok=False)[-200:])
    with contextlib.suppress(sp.TimeoutExpired): HOOK(t, 'session-start', source='startup')
end = time.monotonic() + 300
while time.monotonic() < end:
    k = keys()
    if len(k) == TREES and all(r[1] == FILES and r[2] == FILES for r in k): break
    say(k); time.sleep(5)
say('listed', keys())
time.sleep(20)
def daemon():
    best = []
    for d in Path('/proc').iterdir():
        with contextlib.suppress(OSError, ValueError):
            if d.name.isdigit():
                c = (d / 'cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace')
                if str(package) in c and '/there/' not in c and re.search(r' (?:daemon|store|--serve-live(?:-inherited)?)(?: |$)|/dist/[^ ]*daemon[^ ]*\.mjs', c): best.append(int(d.name))
    return best
def threads(pid):
    r = {}
    for t in Path(f'/proc/{pid}/task').iterdir():
        with contextlib.suppress(OSError):
            s = (t / 'stat').read_text(); f = s[s.rindex(')') + 2:].split()
            i = dict(l.split(': ') for l in (t / 'io').read_text().splitlines())
            r[t.name] = ((t / 'comm').read_text().strip(), (int(f[11]) + int(f[12])) / 100, int(i['rchar']), int(i['wchar']))
    return r
pids = daemon(); say('daemon', pids)
if not pids: say(sp.run(['ps', '-eo', 'pid,args'], capture_output=True, text=True).stdout[-3000:]); raise SystemExit('no daemon')
def io(): return {p: {k: int(v) for k, v in (l.split(': ') for l in Path(f'/proc/{p}/io').read_text().splitlines())} for p in pids if Path(f'/proc/{p}').exists()}
def lists(): return {(p, f): (a, b, hashlib.md5(c.encode()).digest(), len(c)) for p, f, a, b, c in sql("select project,path,updated_at,updated_by,closure_paths from test_files") if p != 'error'}
stat = lambda: [int(x) for x in open('/proc/stat').readline().split()[1:9]]
probe = Path('/home/runner/probe.log')
def snapshot():
    try: return lists()
    except ValueError: return None
def measure(name, secs):
    s0 = stat(); t0 = time.time(); ms = int(t0 * 1000); i0 = io(); a = {p: threads(p) for p in pids if Path(f'/proc/{p}').exists()}
    mark = probe.stat().st_size if probe.exists() else 0
    was = snapshot(); looks = []; tick = 0
    while time.time() - t0 < secs:
        time.sleep(10); tick += 1
        new = snapshot()
        if new and was:
            ch = [f for f in new if f not in was or was[f][:2] != new[f][:2]]
            looks.append((round(time.time() - t0), len(ch), sum(1 for f in ch if f not in was or was[f][2] != new[f][2]), sum(new[f][3] for f in ch)))
        was = new or was
        for t in trees:
            with contextlib.suppress(sp.TimeoutExpired):
                HOOK(t, 'post-tool-batch', tool_calls=[dict(tool_name='Read', tool_use_id='x%d' % tick, tool_input=dict(file_path=str(t / 'package.json')))])
    s1 = stat(); d = [y - x for x, y in zip(s0, s1)]; wall = time.time() - t0; i1 = io()
    cpu, rd, wr = collections.Counter(), collections.Counter(), collections.Counter()
    for p in a:
        if Path(f'/proc/{p}').exists():
            for t, (n, c, r, w) in threads(p).items():
                o = a[p].get(t, (n, 0, 0, 0)); cpu[n] += c - o[1]; rd[n] += r - o[2]; wr[n] += w - o[3]
    runs = sql("select count(*),sum(json_array_length(test_files)) from runs where ended_at>?", ms)
    res = dict(label=label, name=name, seconds=round(wall), daemon_read_mb=round(sum(i1[p]['rchar'] - i0[p]['rchar'] for p in i1 if p in i0) / 1e6),
               daemon_write_mb=round(sum(i1[p]['wchar'] - i0[p]['wchar'] for p in i1 if p in i0) / 1e6), cpu={n: round(v, 1) for n, v in cpu.most_common(8)},
               write_mb={n: round(v / 1e6) for n, v in wr.most_common(4)}, read_mb={n: round(v / 1e6) for n, v in rd.most_common(4)}, daemon_cpu=round(sum(cpu.values()), 1),
               steal=round(100 * d[7] / sum(d), 1), busy=round(100 - 100 * (d[3] + d[4]) / sum(d), 1), runs=runs, keys=keys(), text_mb=round(sum(v[3] for v in (was or {}).values()) / 1e6, 1),
               stamped=sum(x[1] for x in looks), other_text=sum(x[2] for x in looks), stamped_mb=round(sum(x[3] for x in looks) / 1e6), looks=looks)
    say(json.dumps(res)); (out / f'{name}.json').write_text(json.dumps(res))
    if probe.exists():
        with open(probe) as f:
            f.seek(mark); text = f.read()
        (out / f'{name}.probe').write_text(text)
        n = collections.Counter()
        for l in text.splitlines():
            if m := re.search(r'(LAST|AHEAD) (\S+) (.*)', l):
                got = re.findall(r'(\w+) (\d+)(?: \((\d+) B\))?', m[3]); n[m[1]] += 1
                for w, c, b in got:
                    if w not in ('total', 'from', 'known'): n[f'{m[1]} {w}'] += int(c); n[f'{m[1]} {w} MB'] += int(b or 0) / 1e6
            elif m := re.search(r'(reconcile state \d+ by .*|regrow by .*|merge_shared shared \w+ files|withdraw .*|own run growth.*|KEYS)', l):
                n[re.sub(r'\b[0-9a-f-]{12,}\b|\d+ files', '#', m[1])] += 1
        say('PROBE', name, json.dumps({k: round(v) for k, v in sorted(n.items()) if v}))
# Learn what the first runs of each file read: the backlog of one worktree, by request.
measure('rest', 30)
say(run(one, *sq, 'status', '--full', ok=False)[-1200:])
with open(out / 'run-all.txt', 'w') as f:
    job = sp.Popen([str(x) for x in sq] + ['run', '--all', '--wait', '100000'], cwd=one, env=env, stdout=f, stderr=sp.STDOUT)
    measure('backlog', seconds)
    job.kill()
say((out / 'run-all.txt').read_text()[-600:])
say(run(one, *sq, 'status', '--full', ok=False)[-1500:])
def count(q): return sql(q)[0][0]
with contextlib.closing(sqlite3.connect(f'file:{state}/store.sqlite?mode=ro', uri=True, timeout=10)) as db:
    say('integrity', db.execute('pragma quick_check').fetchone(), 'pages', db.execute('pragma page_count').fetchone())
for t in trees: run(t, *sq, 'stop', ok=False)
shutil.copytree(state / 'logs', out / 'logs', dirs_exist_ok=True)

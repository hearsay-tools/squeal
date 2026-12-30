"""Row 032-1209: count and time the linter's process starts through the real daemon.
Usage: run.py <work> <files> <load ms> <variant=command...>, a command is a JSON list."""
import json, os, random, shutil, sqlite3, subprocess as sp, sys, time, hashlib, collections, contextlib
from pathlib import Path
work, files, load = Path(sys.argv[1]).resolve(), int(sys.argv[2]), int(sys.argv[3])
variants = [(a.split('=', 1)[0], json.loads(a.split('=', 1)[1])) for a in sys.argv[4:]]
phases = os.environ.get('PHASES', 'first,whole,edit,busy').split(',')
now = time.monotonic
home = work / 'home'; home.mkdir(parents=True, exist_ok=True)
env = dict(HOME=str(home), PATH=os.environ['PATH'], TMPDIR=str(work), LANG='C.UTF-8', GIT_NO_REPLACE_OBJECTS='1')
def run(c, *a, ok=True):
    p = sp.run([str(x) for x in a], cwd=c, env=env, capture_output=True, text=True, timeout=400)
    if ok and p.returncode: print('FAILED', a, p.returncode, p.stdout[-600:], p.stderr[-900:]); raise SystemExit(1)
    return p.stdout
def configure(root, n):
    # Oxlint's own rules only. Another number is another key for every file.
    (root / '.oxlintrc.json').write_text(json.dumps({'rules': {'no-debugger': 'error', 'max-lines': ['off', {'max': 100 + n}]}}))
def make(root):
    for d in ('src', 'shared', 'tools', 'test'): (root / d).mkdir(parents=True)
    (root / '.gitignore').write_text('node_modules/\n')
    (root / 'package.json').write_text(json.dumps(dict(name='fixture', private=True, type='module', devDependencies={'vitest': '5.0.3', 'vite': '8.4.0', 'oxlint': '1.90.0'})))
    (root / 'squeal.config.json').write_text(json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['**']}, 'complexity': {'enabled': False}, 'coverage': {'enabled': False}}))
    configure(root, 0)
    for i in range(150): (root / f'shared/m{i:03}.js').write_text(f'export const m{i} = {i};\n')
    imports = ''.join(f"import {{ m{i} }} from '../shared/m{i:03}.js';\n" for i in range(150))
    (root / 'tools/plugin.js').write_text(imports + f'''
const until = process.cpuUsage().user + {load} * 1000;
let n = 0; while (process.cpuUsage().user < until) n += 1;
const sum = [{','.join(f'm{i}' for i in range(150))}].reduce((a, b) => a + b, 0);
export default {{ meta: {{ name: 'local' }}, rules: {{ 'no-marker': {{ create: (c) => ({{ Identifier(node) {{ if (node.name === 'marker') c.report({{ node, message: 'marker ' + sum }}); }} }}) }} }} }};
''')
    for i in range(files):
        body = ''.join(f'export function f{i}_{j}(a, b) {{ const c = a + b * {j}; return c > {i} ? c : b; }}\n' for j in range(30))
        if i % 10 == 3: body += 'debugger;\n'
        if i % 10 == 7: body += 'export const marker = 1;\n'
        (root / f'src/f{i:04}.js').write_text(body)
    (root / 'test/a.test.js').write_text("import { expect, test } from 'vitest'; test('a', () => expect(1).toBe(1));\n")
base = work / 'fixture'; make(base)
run(base, 'npm', 'install', '--silent', '--no-audit', '--no-fund')
run(base, 'git', 'init', '-q', '-b', 'main'); run(base, 'git', 'config', 'user.name', 'probe'); run(base, 'git', 'config', 'user.email', 'probe@example.org')
run(base, 'git', 'add', '.'); run(base, 'git', 'commit', '-qm', 'fixture')
BIN = '''#!/usr/bin/env node
import { appendFileSync } from "node:fs";
const a = process.argv.slice(2);
const kind = a.includes("--print-config") ? "config" : a.includes("--debug") ? "debug" : "lint";
const names = a.includes("--") ? a.slice(a.indexOf("--") + 1) : [];
const say = (v) => appendFileSync(LOG, JSON.stringify(v) + "\\n");
say({ pid: process.pid, at: Date.now(), kind, n: names.length, first: names[0] ?? "" });
process.on("exit", (code) => { const c = process.cpuUsage(); say({ pid: process.pid, end: Date.now(), cpu: (c.user + c.system) / 1e6, code }); });
await import("../dist/cli.js");
'''
blob = lambda p: (lambda b: hashlib.sha1(b'blob %d\0' % len(b) + b).hexdigest())(p.read_bytes())
hz = os.sysconf('SC_CLK_TCK')
def tree_cpu(root):
    # Every process of this variant that lives: its own time and its reaped children's.
    total = 0
    for p in Path('/proc').glob('[0-9]*'):
        try:
            if f'HOME={home}\0'.encode() not in (p / 'environ').read_bytes() + b'\0': continue
            if p.name == str(os.getpid()): continue
            st = (p / 'stat').read_text().rsplit(')', 1)[1].split(); total += sum(map(int, st[11:15])) / hz
        except OSError: pass
    return total
def measure(name, cli):
    root = work / name; shutil.copytree(base, root, symlinks=True); log = work / (name + '.starts')
    (root / 'node_modules/oxlint/bin/oxlint').write_text(BIN.replace('LOG', json.dumps(str(log)))); log.write_text('')
    db = root / '.git/squeal/lint.sqlite'
    def query(sql, *a):
        if not db.exists(): return []
        try:
            with contextlib.closing(sqlite3.connect(db, timeout=10)) as con: return con.execute(sql, a).fetchall()
        except sqlite3.OperationalError as e:
            if 'no such table' in str(e): return []
            raise
    def states(): return {p: r for p, *r in query('select c.path, s.outcome, s.judged_key, s.judged_blob, s.stale, s.reason, s.judged_revision from states s join checks c on c.id=s.check_id')}
    def starts(since=0):
        rows = {}; out = []
        for line in log.read_text().splitlines():
            v = json.loads(line)
            if 'at' in v: rows[v['pid']] = v; out.append(v)
            elif v['pid'] in rows: rows[v['pid']].update(v)
        return [v for v in out if v['at'] >= since]
    def current(before):
        s = states()
        if len(s) < files + 150: return 0
        return sum(1 for p, r in s.items() if r[0] in ('pass', 'fail', 'unknown') and not r[3] and r[1] and r[1] != before.get(p, [None] * 2)[1])
    def wait(before, target, limit=600):
        t = now()
        while now() - t < limit:
            if current(before) >= target: return True
            time.sleep(.1)
        print(name, 'TIMEOUT', current(before), collections.Counter((r[0], r[4]) for r in states().values()), run(root, *cli, 'status', ok=False)[:800]); return False
    def report(phase, wall, t0, cpu0, extra):
        time.sleep(1.5)
        s = starts(t0); kinds = {}
        for k in ('config', 'debug', 'lint'):
            rows = [v for v in s if v['kind'] == k]
            kinds[k] = dict(starts=len(rows), files=sum(v['n'] for v in rows), cpu=round(sum(v.get('cpu', 0) for v in rows), 1), killed=sum('end' not in v for v in rows))
        twice = collections.Counter(v['first'] for v in s if v['kind'] == 'lint').most_common(1)
        print('ROW', json.dumps(dict(variant=name, most_starts_of_one_file=twice, phase=phase, wall=round(wall, 2), starts=len(s), tree_cpu=round(tree_cpu(root) - cpu0, 1), **kinds, **extra)), flush=True)
        slow = sorted(((v['end'] - v['at']) / 1000, v['n']) for v in s if v['kind'] == 'lint' and 'end' in v)
        print('CALLS', name, phase, 'slowest', slow[-3:], 'of 16 files, middle', next(iter([x for x, n in slow if n == 16][len([1 for x, n in slow if n == 16]) // 2:]), None), 'largest', max([n for x, n in slow], default=0))
        print('SEQ', name, phase, ' '.join(f"{v['kind'][0]}{v['n']}@{(v['at'] - t0) / 1000:.1f}+{(v.get('end', v['at']) - v['at']) / 1000:.1f}" for v in s)[:1500], flush=True)
    total = None
    results = {}
    try:
        t0, t, cpu0 = time.time() * 1000, now(), tree_cpu(root)
        run(root, *cli, 'start', ok=False)
        while not states() or any(r[0] == 'pending' for r in states().values()) or len(states()) < files + 150:
            if now() - t > 600: print(name, 'first keying did not end', len(states()), run(root, *cli, 'status', ok=False)[:900], [ (p.name, p.read_text()[-900:]) for p in (root/'.git/squeal/logs').glob('*')]); return
            time.sleep(.02)
        report('first', now() - t, t0, cpu0, dict(outcomes=dict(collections.Counter(r[0] for r in states().values()))))
        def shot(phase): results[phase] = {p: [r[0], r[2], r[4], [f for f, in query('select findings from results r join checks c on c.id=r.check_id where c.path=? and r.key=?', p, r[1])]] for p, r in states().items()}
        shot('first'); total = len(states())
        for n, phase in enumerate(phases):
            if phase == 'first': continue
            time.sleep(2); before = states(); t0, t, cpu0 = time.time() * 1000, now(), tree_cpu(root)
            configure(root, n); extra = {}
            if phase == 'edits':
                # One edit after the other while the rest is still on its way.
                took, k = [], 0
                while current(before) < total * .9 and k < 60:
                    p = root / f'src/f{files - 1 - k * 7:04}.js'; k += 1
                    p.write_text(p.read_text() + f'debugger; // {n}\n'); want, te = blob(p), now()
                    left = total - current(before)
                    while now() - te < 60:
                        row = db.exists() and query('select s.judged_blob, s.stale from states s join checks c on c.id=s.check_id where c.path=?', str(p.relative_to(root)))
                        if row and row[0][0] == want and not row[0][1]: break
                        time.sleep(.01)
                    if left > total * .1: took.append(round(now() - te, 2))
                    time.sleep(.15)
                extra['edits'] = took; extra['worst_edit'] = max(took, default=None)
            if phase in ('edit', 'busy', 'save', 'gone'):
                wait(before, total // 5)
                target = 'src/f0555.js' if files > 555 else f'src/f{files - 5:04}.js'
                p = root / target; p.write_text(p.read_text() + f'debugger; // {n}\n'); want, te = blob(p), now()
                extra['at'] = round(te - t, 2)
                while now() - te < 120:
                    r = states().get(target)
                    if r and r[0] == 'fail' and r[2] == want: extra['edit_s'] = round(now() - te, 2); break
                    if phase == 'edit': time.sleep(.03)
                    else: break
                if phase in ('busy', 'save', 'gone'):
                    # An agent that writes a file the linter does not check, about twice a second.
                    i = 0; te2 = now()
                    while current(before) < total and now() - te2 < 400:
                        r = states().get(target)
                        if 'edit_s' not in extra and r and r[0] == 'fail' and r[2] == want: extra['edit_s'] = round(now() - te, 2)
                        note = root / f'note{i % 5}.txt'
                        if phase == 'busy': note.write_text(str(i))
                        else:
                            made = root / (note.name + '.tmp'); made.write_text(str(i))
                            if phase == 'save': made.replace(note)
                            else: made.unlink()
                        i += 1; time.sleep(.5)
                    extra['notes'] = i
            wait(before, total)
            report(phase, now() - t, t0, cpu0, dict(extra, outcomes=dict(collections.Counter(r[0] for r in states().values())))); shot(phase)
    finally:
        run(root, *cli, 'stop', ok=False); time.sleep(1)
    (work / (name + '.results.json')).write_text(json.dumps(results, sort_keys=True))
    return results
all_results = {name: measure(name, cli) for name, cli in variants}
first = variants[0][0]
for name, r in all_results.items():
    if r is None or all_results[first] is None: print('EQUAL', name, 'no result'); continue
    for phase in r:
        a, b = all_results[first].get(phase, {}), r[phase]
        diff = [p for p in sorted(set(a) | set(b)) if a.get(p) != b.get(p)]
        print('EQUAL', first, name, phase, len(b), 'different', len(diff), [(p, a.get(p), b.get(p)) for p in diff[:2]])

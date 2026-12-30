"""Row 1225: what a write during a lint call costs and what a lint call that saw a passing change leaves.
Usage: rule.py cases|speed <work> <variant=JSON command>..."""
import collections, contextlib, hashlib, json, os, shutil, sqlite3, subprocess as sp, sys, threading, time
from pathlib import Path
mode, work = sys.argv[1], Path(sys.argv[2]).resolve()
variants = [(a.split('=', 1)[0], json.loads(a.split('=', 1)[1])) for a in sys.argv[3:]]
now = time.monotonic
home = work / 'home'; home.mkdir(parents=True, exist_ok=True)
env = dict(HOME=str(home), PATH=os.environ['PATH'], TMPDIR=str(work), LANG='C.UTF-8', GIT_NO_REPLACE_OBJECTS='1')
def run(c, *a, ok=True):
    p = sp.run([str(x) for x in a], cwd=c, env=env, capture_output=True, text=True, timeout=300)
    if ok and p.returncode: print('FAILED', a, p.returncode, p.stdout[-600:], p.stderr[-900:]); raise SystemExit(1)
    return p.stdout
blob = lambda p: (lambda b: hashlib.sha1(b'blob %d\0' % len(b) + b).hexdigest())(p.read_bytes())
BIN = '''#!/usr/bin/env node
import { appendFileSync, existsSync, writeFileSync, rmSync } from "node:fs";
const a = process.argv.slice(2);
const kind = a.includes("--print-config") ? "config" : a.includes("--debug") ? "debug" : "lint";
const names = a.includes("--") ? a.slice(a.indexOf("--") + 1) : [];
const say = (v) => appendFileSync(HOLD + "/log", JSON.stringify(v) + "\\n");
const nap = () => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 5);
say({ pid: process.pid, at: Date.now(), kind, names });
const armed = kind === "lint" && existsSync(HOLD + "/arm");
if (armed) { rmSync(HOLD + "/arm"); writeFileSync(HOLD + "/started", ""); while (!existsSync(HOLD + "/go")) nap(); }
process.on("exit", (code) => {
  if (armed) { writeFileSync(HOLD + "/ran", ""); while (!existsSync(HOLD + "/end")) nap(); }
  const c = process.cpuUsage(); say({ pid: process.pid, end: Date.now(), cpu: (c.user + c.system) / 1e6, code });
});
await import("../dist/cli.js");
'''
PLUGIN = "export default { meta: { name: 'local' }, rules: { d: { create: (c) => ({ DebuggerStatement(node) { if (active) c.report({ node, message: 'no debugger' }); } }) } } };\n"
JS = '{"jsPlugins":["./local.mjs"],"rules":{"no-debugger":"off","local/d":"error"}}'
ON, OFF = '{"rules":{"no-debugger":"error"}}', '{"rules":{"no-debugger":"off"}}'
def fixture(root, files, config):
    (root / 'src').mkdir(parents=True)
    (root / '.gitignore').write_text('node_modules/\n')
    (root / 'package.json').write_text(json.dumps(dict(name='fixture', private=True, type='module', devDependencies={'vitest': '5.0.3', 'vite': '8.4.0', 'oxlint': '1.90.0'})))
    (root / 'squeal.config.json').write_text(json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**']}, 'complexity': {'enabled': False}, 'coverage': {'enabled': False}}))
    (root / 'test').mkdir(); (root / 'test/a.test.js').write_text("import { expect, test } from 'vitest'; test('a', () => expect(1).toBe(1));\n")
    for name, text in {**files, **config}.items(): (root / name).parent.mkdir(exist_ok=True); (root / name).write_text(text)
    run(root, 'git', 'init', '-q', '-b', 'main'); run(root, 'git', 'config', 'user.name', 'probe'); run(root, 'git', 'config', 'user.email', 'probe@example.org')
    run(root, 'git', 'add', '.'); run(root, 'git', 'commit', '-qm', 'fixture')
class Tree:
    def __init__(s, name, cli, files, config):
        s.name, s.cli, s.root, s.hold = name, cli, work / name, work / (name + '.hold')
        s.hold.mkdir(); (s.hold / 'log').write_text(''); fixture(s.root, files, config)
        shutil.copytree(work / 'deps/node_modules', s.root / 'node_modules', symlinks=True)
        (s.root / 'node_modules/oxlint/bin/oxlint').write_text(BIN.replace('HOLD', json.dumps(str(s.hold))))
        s.count = len([f for f in files if f.startswith('src/')])
    def start(s): run(s.root, *s.cli, 'start', ok=False); s.settle('start') or sys.exit('did not start')
    def stop(s): run(s.root, *s.cli, 'stop', ok=False)
    def query(s, sql):
        db = s.root / '.git/squeal/lint.sqlite'
        if not db.exists(): return []
        try:
            with contextlib.closing(sqlite3.connect(db, timeout=10)) as con: return con.execute(sql).fetchall()
        except sqlite3.OperationalError as e:
            if 'no such table' in str(e): return []
            raise
    def states(s): return {r[0]: r[1:] for r in s.query('select c.path, s.outcome, s.judged_blob, s.stale, s.reason, s.judged_key from states s join checks c on c.id=s.check_id')}
    def current(s, before={}):
        # Files judged at the bytes on disk, and under another key than before.
        return sum(1 for p, r in s.states().items() if r[0] in ('pass', 'fail') and not r[2] and r[1] == blob(s.root / p) and r[4] != before.get(p, [None] * 5)[4])
    def settle(s, what, limit=120):
        t, since = now(), None
        while now() - t < limit:
            st = s.states()
            if len(st) == s.count and s.current() == s.count:
                since = since or now()
                if now() - since > 1.5: return True
            else: since = None
            time.sleep(.05)
        print('TIMEOUT', s.name, what, s.states(), run(s.root, *s.cli, 'status', ok=False)[:700], flush=True); return False
    def log(s, since=0):
        rows, out = {}, []
        for line in (s.hold / 'log').read_text().splitlines():
            v = json.loads(line)
            if 'at' in v: rows[v['pid']] = v; out.append(v)
            else: rows[v['pid']].update(v)
        return [v for v in out if v['at'] >= since and v['kind'] == 'lint']
    def fresh(s):
        p = sp.run(['node', 'node_modules/oxlint/bin/oxlint', '--format', 'json', '--threads', '1', '--', 'src/a.js'], cwd=s.root, env=env, capture_output=True, text=True)
        return 'fail' if json.loads(p.stdout)['diagnostics'] else 'pass'
def wait(path, limit=30):
    t = now()
    while not path.exists():
        if now() - t > limit: raise TimeoutError(path)
        time.sleep(.002)
KINDS = {  # what the plugin looks at, and the change that is there while oxlint works
    'stat': ("import { statSync } from 'node:fs'; const active = statSync('info.txt').size === 2; ", 'info.txt', 'aaaa'),
    'read': ("import { readFileSync } from 'node:fs'; const active = readFileSync('info.txt', 'utf8') === 'aa'; ", 'info.txt', 'aaaa'),
    'exists': ("import { existsSync } from 'node:fs'; const active = !existsSync('flag.txt'); ", 'flag.txt', 'x'),
    'lists': ("import { readdirSync } from 'node:fs'; const active = !readdirSync('.').includes('flag.txt'); ", 'flag.txt', 'x'),
    'plugin': ('const active = true; ', 'local.mjs', 'const active = false; ' + PLUGIN),
    'config': (None, '.oxlintrc.json', OFF),
    'source': (None, 'src/a.js', None),
}
def case(variant, cli, kind, timing):
    prefix, path, changed = KINDS[kind]
    config = {'.oxlintrc.json': ON, 'info.txt': 'aa'} if prefix is None else {'.oxlintrc.json': JS, 'info.txt': 'aa', 'local.mjs': prefix + PLUGIN}
    t = Tree(f'{variant}-{kind}-{timing}', cli, {'src/a.js': 'debugger;\n', 'src/b.js': 'export const b = 1;\n'}, config)
    try:
        t.start(); time.sleep(1)
        (t.hold / 'arm').write_text(''); target = t.root / path
        (t.root / 'src/a.js').write_text('debugger; // edited\n')
        wait(t.hold / 'started'); old = target.read_bytes() if target.exists() else None
        target.write_text(changed if changed is not None else 'export const a = 1;\n')
        gap = {'long': .9, 'quick': 0, 'stays': .9}[timing]
        time.sleep(gap); (t.hold / 'go').write_text(''); wait(t.hold / 'ran')
        def back():
            if old is None: target.unlink()
            else: target.write_bytes(old)
        if timing != 'stays': back(); time.sleep(gap)
        (t.hold / 'end').write_text(''); settled = t.settle(kind)
        said = {}
        def look(when): said[when] = dict(squeal=(t.states().get('src/a.js') or ['none'])[0], fresh=t.fresh())
        if timing == 'stays':
            look('while changed'); back(); time.sleep(1.5); settled = t.settle(kind) and settled
        look('at the end')
        wrong = [w for w, v in said.items() if v['squeal'] != v['fresh']]
        print('CASE', variant, kind, timing, 'WRONG' if wrong else 'right', json.dumps(said), 'settled', settled, 'lints of a', sum('src/a.js' in v['names'] for v in t.log()), flush=True)
    except Exception as e: print('CASE', variant, kind, timing, 'ERROR', repr(e), t.states(), flush=True)
    finally:
        for f in ('go', 'end'): (t.hold / f).write_text('')
        t.stop()
SIZE, LIMIT = int(os.environ.get('SIZE', 160)), int(os.environ.get('LIMIT', 45))
PHASES = os.environ.get('PHASES', 'alone,unrelated file,unrelated file by rename,other linted files').split(',')
def speed(variant, cli):
    files = {f'src/f{i:03}.js': f'export const f{i} = {i};\n' for i in range(SIZE)}
    slow = 'const until = Date.now() + 2300; let n = 0; while (Date.now() < until) n += 1; const active = true; '
    config = lambda n: json.dumps({'jsPlugins': ['./local.mjs'], 'rules': {'local/d': 'error', 'max-lines': ['off', {'max': 100 + n}]}})
    t = Tree(variant, cli, files, {'.oxlintrc.json': config(0), 'local.mjs': slow + PLUGIN, **{f'note{i}.txt': '' for i in range(5)}})
    try:
        t.start()
        for n, phase in enumerate(PHASES, 1):
            time.sleep(2); before, t0, b = t.states(), time.time() * 1000, now()
            (t.root / '.oxlintrc.json').write_text(config(n))
            row = dict(variant=variant, files=SIZE, phase=phase)
            while t.current(before) < 32: time.sleep(.05)
            p = t.root / 'src/f150.js'; p.write_text(f'debugger; // {n}\n'); want, te, i, edit, end = blob(p), now(), 0, None, None
            while now() - te < LIMIT and (edit is None or end is None):
                r = t.states()['src/f150.js']
                if edit is None and r[0] == 'fail' and r[1] == want: edit = round(now() - te, 1)
                left = [q for q, r in t.states().items() if r[4] == before[q][4] and not q.startswith('src/f15')]
                if end is None and not left: end = round(now() - b, 1)
                if phase == 'unrelated file': (t.root / f'note{i % 5}.txt').write_text(str(i))
                if phase == 'unrelated file by rename':
                    (t.root / f'note{i % 5}.txt.tmp.{i}.a').write_text(str(i)); (t.root / f'note{i % 5}.txt.tmp.{i}.a').rename(t.root / f'note{i % 5}.txt')
                if phase == 'other linted files': (t.root / f'src/f15{1 + i % 5}.js').write_text(f'export const w = {i};\n')
                i += 1; time.sleep(.5)
            rows = t.log(t0); mid = now()
            row.update(edit_s=edit, backlog_s=end, writing_s=round(mid - te, 1), starts=len(rows), starts_of_edit=sum('src/f150.js' in v['names'] for v in rows), cpu=round(sum(v.get('cpu', 0) for v in rows), 1), left_when_writing_ended=len(left))
            t.settle(phase, 300); rows = t.log(t0)
            row.update(all_s=round(now() - b - 1.5, 1), all_starts=len(rows), all_cpu=round(sum(v.get('cpu', 0) for v in rows), 1))
            print('ROW', json.dumps(row), flush=True)
    finally: t.stop()
deps = work / 'deps'; deps.mkdir()
(deps / 'package.json').write_text(json.dumps(dict(name='d', private=True, devDependencies={'vitest': '5.0.3', 'vite': '8.4.0', 'oxlint': '1.90.0'})))
run(deps, 'npm', 'install', '--silent', '--no-audit', '--no-fund')
if mode == 'speed':
    for v in variants: speed(*v)
else:
    todo = [(v, k, m) for k in (os.environ['KINDS'].split(',') if os.environ.get('KINDS') else KINDS) for m in ('long', 'quick', 'stays') for v in variants]
    lock = threading.Lock()
    def worker():
        while True:
            with lock:
                if not todo: return
                (v, cli), k, m = todo.pop(0)
            case(v, cli, k, m)
    ts = [threading.Thread(target=worker) for _ in range(3)]
    [x.start() for x in ts]; [x.join() for x in ts]

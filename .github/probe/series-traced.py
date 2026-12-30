"""Row 1225 review. probe.py cases|random|memory <work> <name=JSON command>...
Every finding's text holds all that the plugin used, so an answer that rests on an old input differs from a fresh run."""
import contextlib, hashlib, json, os, random, shutil, signal, sqlite3, subprocess as sp, sys, threading, time, traceback
from pathlib import Path
mode, work = sys.argv[1], Path(sys.argv[2]).resolve()
variants = [(a.split('=', 1)[0], json.loads(a.split('=', 1)[1])) for a in sys.argv[3:]]
now = time.monotonic
out = threading.Lock()
def say(*a):
    with out: print(*a, flush=True)
def blob(p):
    b = p.read_bytes(); return hashlib.sha1(b'blob %d\0' % len(b) + b).hexdigest()
BIN = '''#!/usr/bin/env node
import { appendFileSync, existsSync, writeFileSync, rmSync } from "node:fs";
const a = process.argv.slice(2);
const kind = a.includes("--print-config") ? "config" : a.includes("--debug") ? "debug" : "lint";
const names = a.includes("--") ? a.slice(a.indexOf("--") + 1) : [];
const say = (v) => appendFileSync(HOLD + "/log", JSON.stringify(v) + "\\n");
const nap = () => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 5);
say({ pid: process.pid, at: Date.now(), kind: process.env.FRESH ? "fresh" : kind, names });
const armed = kind === "lint" && !process.env.FRESH && existsSync(HOLD + "/arm");
if (armed) { rmSync(HOLD + "/arm"); writeFileSync(HOLD + "/started", ""); while (!existsSync(HOLD + "/go")) nap(); }
process.on("exit", (code) => {
  if (armed) { writeFileSync(HOLD + "/ran", ""); while (!existsSync(HOLD + "/end")) nap(); }
  say({ pid: process.pid, end: Date.now(), code });
});
await import("../dist/cli.js");
'''
PLUGIN = '''import { readFileSync, statSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { v as st } from './lib/static.mjs';
import { v as linked } from 'linkedpkg';
const require = createRequire(import.meta.url);
const req = require('./lib/req.cjs').v;
const json = require('./lib/table.json').v;
const nap = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
nap(SLOW);
const dyn = (await import('./lib/dyn.mjs')).v;
const prom = (await readFile('data/prom.txt', 'utf8')).trim();
nap(SLOW);
const text = (p) => readFileSync(p, 'utf8').trim();
export default { meta: { name: 'local' }, rules: { d: { create: (c) => ({ Program(node) {
  nap(EACH);
  const seen = { own: c.sourceCode.text.split('\\n')[0], st, linked, req, json, dyn, prom, sync: text('data/sync.txt') EXTRA };
  if (c.filename.endsWith('5.js')) seen.late = text('data/late.txt');
  c.report({ node, message: JSON.stringify(seen) });
} }) } } };
'''
ROOTCFG = lambda n=0, on=True: json.dumps({'extends': ['./base.json'], 'jsPlugins': ['./local.mjs'], 'ignorePatterns': ['src/gen*'], 'rules': {'local/d': 'error', 'no-debugger': 'error' if on else 'off', 'max-lines': ['off', {'max': 100 + n}]}})
BASECFG = lambda on=True: json.dumps({'rules': {'no-empty': 'error' if on else 'off'}})
NESTED = lambda on=True: json.dumps({'rules': {'no-debugger': 'error' if on else 'off'}})
src = lambda tag: f'// {tag}\ndebugger;\nif (globalThis.x) {{}}\n'
def run(c, env, *a, ok=True, timeout=120):
    p = sp.run([str(x) for x in a], cwd=c, env=env, capture_output=True, text=True, timeout=timeout)
    if ok and p.returncode: raise RuntimeError(f'{a} {p.returncode} {p.stdout[-400:]} {p.stderr[-600:]}')
    return p.stdout
class Tree:
    def __init__(s, name, cli, slow=0, each=0, extra='', files=6, plugin=None, more={}, second=False):
        s.loose = False; s.name, s.cli, s.root, s.hold = name, cli, work / name / 'repo', work / name / 'hold'
        s.home = work / name / 'home'; s.home.mkdir(parents=True); s.hold.mkdir(); (s.hold / 'log').write_text('')
        s.env = dict(HOME=str(s.home), PATH=os.environ['PATH'], TMPDIR=str(work / name), LANG='C.UTF-8', GIT_NO_REPLACE_OBJECTS='1', PROBE_TREE=name)
        r = s.root; r.mkdir()
        plugin = (plugin or PLUGIN).replace('SLOW', str(slow)).replace('EACH', str(each)).replace('EXTRA', extra)
        t = {'.gitignore': 'node_modules/\ngenerated/\n', 'package.json': json.dumps(dict(name='fixture', private=True, type='module', devDependencies={'vitest': '5.0.3', 'vite': '8.4.0', 'oxlint': '1.90.0'})),
             'squeal.config.json': json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'complexity': {'enabled': False}, 'coverage': {'enabled': False}}),
             'test/a.test.js': "import { expect, test } from 'vitest'; test('a', () => expect(1).toBe(1));\n",
             '.oxlintrc.json': ROOTCFG(), 'base.json': BASECFG(), 'local.mjs': plugin, 'lib/static.mjs': "export const v = 's0';\n", 'lib/dyn.mjs': "export const v = 'd0';\n",
             'lib/req.cjs': "exports.v = 'r0';\n", 'lib/table.json': '{"v":"j0"}', 'packages/linked/package.json': '{"name":"linkedpkg","type":"module","exports":"./index.mjs"}', 'packages/linked/index.mjs': "export const v = 'l0';\n",
             'data/sync.txt': 'y0', 'data/late.txt': 'e0', 'data/prom.txt': 'p0', 'data/size.txt': 'aa', 'note.txt': '0', 'src/sub/x.js': src('x0'), 'src/sub/y5.js': src('y0'),
             **{f'src/f{i:02}.js': src(f'f{i}') for i in range(files)}, **more}
        for p, x in t.items(): (r / p).parent.mkdir(parents=True, exist_ok=True); (r / p).write_text(x)
        s.git('init', '-q', '-b', 'main'); s.git('config', 'user.name', 'probe'); s.git('config', 'user.email', 'probe@example.org')
        s.git('add', '.'); s.git('commit', '-qm', 'one')
        s.install(r); s.roots = [r]
        if second:
            w = work / name / 'second'; s.git('worktree', 'add', '-q', '-b', 'second', str(w)); s.install(w); s.roots.append(w)
        for r in s.roots:
            b = 'alt-' + r.name; s.git('checkout', '-q', '-b', b, root=r)
            for p, x in {'data/sync.txt': 'y-alt', 'src/f01.js': src('alt'), 'lib/dyn.mjs': "export const v = 'd-alt';\n", 'base.json': BASECFG(False)}.items(): (r / p).write_text(x)
            s.git('commit', '-qam', 'alt', root=r); s.git('checkout', '-q', '-', root=r)
    def install(s, r):
        shutil.copytree(work / 'deps/node_modules', r / 'node_modules', symlinks=True)
        (r / 'node_modules/linkedpkg').symlink_to('../packages/linked'); (r / 'node_modules/oxlint/bin/oxlint').write_text(BIN.replace('HOLD', json.dumps(str(s.hold))))
    def git(s, *a, root=None, ok=True): return run(root or s.root, s.env, 'git', *a, ok=ok)
    def start(s):
        for r in s.roots: run(r, s.env, *s.cli, 'start', ok=False)
    def stop(s):
        for r in s.roots:
            with contextlib.suppress(Exception): run(r, s.env, *s.cli, 'stop', ok=False)
    def kill(s):
        n = 0
        for p in Path('/proc').glob('[0-9]*'):
            with contextlib.suppress(OSError):
                if p.name != str(os.getpid()) and f'PROBE_TREE={s.name}\0'.encode() in (p / 'environ').read_bytes() and Path(os.readlink(p / 'exe')).name == 'squeal': os.kill(int(p.name), signal.SIGKILL); n += 1
        return n
    def query(s, sql, *a):
        db = s.root / '.git/squeal/lint.sqlite'
        if not db.exists(): return []
        for _ in range(20):
            try:
                with contextlib.closing(sqlite3.connect(db, timeout=10)) as con: return con.execute(sql, a).fetchall()
            except sqlite3.OperationalError: time.sleep(.1)
        return []
    def ids(s): return [w for w, in s.query('select distinct worktree_id from states')]
    def states(s):
        o = {}
        for w, p, *r in s.query('''select s.worktree_id, c.path, s.outcome, s.judged_blob, s.stale, s.reason, r.findings, s.judged_revision from states s join checks c on c.id=s.check_id left join results r on r.check_id=s.check_id and r.key=s.judged_key'''): o.setdefault(w, {})[p] = r
        return o
    def disk(s, r): return {str(p.relative_to(r)): blob(p) for p in r.glob('src/**/*.js') if not p.name.startswith('gen')}
    def match(s, r, st):
        # The states of this worktree: those whose blobs are its own.
        d = s.disk(r)
        for w, rows in st.items():
            rows = {p: v for p, v in rows.items() if not p.startswith('src/gen')}
            if (set(rows) <= set(d) if s.loose and rows else set(rows) == set(d)) and all(v[0] in ('pass', 'fail') and not v[2] and v[1] == d[p] for p, v in rows.items()): yield w, rows
    def busy(s):
        seen = {}
        for line in (s.hold / 'log').read_text().splitlines():
            v = json.loads(line); seen.setdefault(v['pid'], {}).update(v)
        return any('end' not in v and os.path.exists(f'/proc/{p}') for p, v in seen.items())
    def settle(s, limit=60, quiet=2.0):
        t, last, since = now(), None, now()
        while now() - t < limit:
            st = s.states()
            if st != last or s.busy(): last, since = st, now()
            if now() - since > quiet and all(any(True for _ in s.match(r, st)) for r in s.roots): return True
            time.sleep(.1)
        return False
    def fresh(s, r):
        files = sorted(s.disk(r)); a = ['node', 'node_modules/oxlint/bin/oxlint', '--format', 'json', '--threads', '1', '--', *files]
        p = sp.run(a, cwd=r, env={**s.env, 'FRESH': '1'}, capture_output=True, text=True)
        try: ds = json.loads(p.stdout)['diagnostics']
        except Exception: return 'no report: ' + (p.stdout + p.stderr)[:300]
        o = {f: [] for f in files}
        for d in ds: o.setdefault(d.get('filename'), []).append(d['message'])
        return {f: sorted(m) for f, m in o.items()}
    def compare(s, r):
        """None when equal, else what differs."""
        f = s.fresh(r)
        if isinstance(f, str): return f
        best = None
        for w, rows in s.states().items():
            diff = {}
            for p, want in f.items():
                v = rows.get(p); got = sorted(x['message'] for x in json.loads(v[4])) if v and v[4] else None
                if v is None and s.loose and not want: continue
                if v is None or v[0] not in ('pass', 'fail') or got != want: diff[p] = dict(state=v and [v[0], v[2], v[3]], got=got, want=want)
            if not diff: return None
            if best is None or len(diff) < len(best): best = diff
        return best if best is not None else 'no states'
    def lints(s):
        o = [json.loads(x) for x in (s.hold / 'log').read_text().splitlines()]
        return [x['names'] for x in o if x.get('kind') == 'lint']
def brief(d):
    if not isinstance(d, dict): return d
    p = next(iter(d)); return f'{len(d)} files, {p}: {json.dumps(d[p])[:700]}'
def wait(path, limit=30):
    t = now()
    while not path.exists():
        if now() - t > limit: raise TimeoutError(str(path))
        time.sleep(.002)
def swap(p, x):
    q = p.with_name(p.name + '.tmp~'); q.write_bytes(x if isinstance(x, bytes) else x.encode()); q.replace(p)
# ---------------------------------------------------------------- cases
STAT = dict(extra=", size: statSync('data/size.txt').size")
LINKREAD = dict(extra=", link: text('data/link.txt')")
SRCREAD = dict(extra=", other: text('src/f04.js')")
STREAM = dict(extra=", s: streamed", plugin=PLUGIN.replace('const text =', "import { createReadStream } from 'node:fs'; let streamed = ''; for await (const x of createReadStream('data/size.txt')) streamed += x;\nconst text ="))
FD = dict(extra=", s: fdText()", plugin=PLUGIN.replace('const text =', "import { openSync, readSync, closeSync } from 'node:fs'; const fdText = () => { const f = openSync('data/size.txt'), b = Buffer.alloc(9), n = readSync(f, b); closeSync(f); return b.toString('utf8', 0, n); };\nconst text ="))
CASES = {  # name: (file, other text or None for not there, tree options)
    'config': ('.oxlintrc.json', ROOTCFG(0, False), {}), 'extended': ('base.json', BASECFG(False), {}), 'nested-new': ('src/sub/.oxlintrc.json', NESTED(), {}),
    'nested-gone': ('src/sub/.oxlintrc.json', None, dict(more={'src/sub/.oxlintrc.json': NESTED()})), 'nested-edit': ('src/sub/.oxlintrc.json', NESTED(False), dict(more={'src/sub/.oxlintrc.json': NESTED()})),
    'plugin': ('local.mjs', 'PLUGIN2', {}), 'static': ('lib/static.mjs', "export const v = 's9';\n", {}), 'dynamic': ('lib/dyn.mjs', "export const v = 'd9';\n", {}),
    'required': ('lib/req.cjs', "exports.v = 'r9';\n", {}), 'json': ('lib/table.json', '{"v":"j9"}', {}), 'linkedpkg': ('packages/linked/index.mjs', "export const v = 'l9';\n", {}),
    'read-sync': ('data/sync.txt', 'y9', {}), 'read-late': ('data/late.txt', 'e9', {}), 'read-promise': ('data/prom.txt', 'p9', {}), 'linted': ('src/f00.js', src('f0-other'), {}), 'linted-2': ('src/f01.js', src('f1-other'), {}),
    'reads-linted': ('src/f04.js', src('f4-other'), SRCREAD), 'stat': ('data/size.txt', 'aaaa', STAT), 'stat-ignored-new': ('data/size.txt', 'aaaa', STAT),
    'gitignore': ('.gitignore', 'node_modules/\ngenerated/\nsrc/f03.js\n', {}), 'eslintignore': ('.eslintignore', 'src/f03.js\n', {}), 'stream': ('data/size.txt', 'aaaa', STREAM), 'fd': ('data/size.txt', 'aaaa', FD),
    'symlink': ('data/real.txt', 'k9', LINKREAD), 'relink': ('data/link.txt', 'LINK:real2.txt', LINKREAD),
    'ignored-extends': ('generated/base.json', BASECFG(False), {}), 'touch-config': ('.oxlintrc.json', 'SAME', {}), 'touch-ignored-extends': ('generated/base.json', 'SAME', {}), 'hardlink-config': ('.oxlintrc.json', 'HARD', {}), 'unrelated': ('note.txt', '9', {}),
}
MODES = os.environ.get('MODES', 'back,rename-back,quick,after,stays').split(',')
def case(variant, cli, kind):
    path, other, opt = CASES[kind]
    t = Tree(f'{variant}-{kind}', cli, **opt); target = t.root / path; t.loose = 'ignore' in kind and 'extends' not in kind
    if kind in ('symlink', 'relink'):
        (t.root / 'data/real.txt').write_text('k0'); (t.root / 'data/real2.txt').write_text('k2'); (t.root / 'data/link.txt').symlink_to('real.txt')
    if 'ignored-extends' in kind:
        (t.root / 'generated').mkdir(); (t.root / 'generated/base.json').write_text(BASECFG()); (t.root / '.oxlintrc.json').write_text(ROOTCFG().replace('./base.json', './generated/base.json'))
    if kind == 'plugin': other = (t.root / 'local.mjs').read_text().replace("name: 'local'", "name: 'local' /* 2 */").replace('own:', 'second: 1, own:')
    t.git('add', '-A'); t.git('commit', '-qm', 'two', ok=False)
    try:
        t.start()
        if not t.settle(40): say('CASE', variant, kind, 'start', 'NOT-SETTLED', json.dumps(next(iter(t.states().values()), {}))[:300]); return
        d = t.compare(t.root)
        if d: say('CASE', variant, kind, 'start', 'DIFFERS', brief(d)); return
        for n, m in enumerate(MODES):
            time.sleep(.8)
            for f in ('started', 'go', 'ran', 'end'): (t.hold / f).unlink(missing_ok=True)
            islink = target.is_symlink(); old = os.readlink(target) if islink else target.read_bytes() if target.exists() else None
            def put():
                if other is None: target.unlink()
                elif other == 'SAME': target.write_bytes(old)
                elif other == 'HARD': os.link(target, work / f'{t.name}-{n}.hard')
                elif other.startswith('LINK:'): target.unlink(); target.symlink_to(other[5:])
                elif m == 'rename-back': target.parent.mkdir(exist_ok=True); swap(target, other)
                else: target.write_text(other)
            def back():
                if other in ('SAME', 'HARD'): return
                if old is None: target.unlink()
                elif islink: target.unlink(); target.symlink_to(old)
                elif m == 'rename-back' and target.exists(): swap(target, old)
                else: target.write_bytes(old)
            calls = len(t.lints()); (t.hold / 'arm').write_text('')
            # All files in one call: a config change, else an edit of one file.
            if kind == 'stat-ignored-new': (t.root / f'src/gen{n}.js').write_text(src('gen'))
            if kind == 'linted-2': (t.root / 'src/f01.js').write_text(src(f'f1-{n}')); old = target.read_bytes()
            (t.root / 'src/f00.js').write_text(src(f'f0-{n}'))
            if kind == 'linted': old = target.read_bytes()
            wait(t.hold / 'started'); gap = 0 if m == 'quick' else .9
            if m != 'after': put(); time.sleep(gap)
            (t.hold / 'go').write_text(''); wait(t.hold / 'ran')
            if m == 'after': put(); time.sleep(gap)
            if m in ('back', 'rename-back', 'quick'): back(); time.sleep(gap)
            (t.hold / 'end').write_text(''); ok = t.settle(25); d = t.compare(t.root)
            if d and ok: time.sleep(5); ok = t.settle(25); d = t.compare(t.root)
            t1 = now(); late = None
            if not ok: late = t.settle(60); late = f'after another {now() - t1:.0f} s: {late}, ' + ('equal' if not t.compare(t.root) else 'differs')
            verdict = 'right' if ok and not d else 'WRONG' if ok else 'NOT-SETTLED'
            say('CASE', variant, kind, m, verdict, 'calls', [len(x) for x in t.lints()[calls:]], late or '', '' if verdict == 'right' else brief(d))
            if m in ('after', 'stays'):
                back(); ok = t.settle(25); d = t.compare(t.root)
                if d or not ok: say('CASE', variant, kind, m + '+undone', 'WRONG' if ok else 'NOT-SETTLED', brief(d))
    except Exception as e: say('CASE', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-300:])
    finally:
        for f in ('go', 'end'): (t.hold / f).write_text('')
        t.stop()
def passes(t, variant, since=0):
    f = Path('/tmp/T1225.log'); ids = t.ids()
    for l in (f.read_text(errors='replace').splitlines() if f.exists() else ['0 none']):
        if int(l.split(' ', 1)[0]) >= since and any(w in l for w in ids): say('PASS', variant, l[:900])
def lost(variant, cli, seed):
    g = random.Random(seed); t = Tree(f'{variant}-l{seed}', cli); n = bad = 0; end = now() + 420
    try:
        t.start(); t.settle(60)
        while now() < end and bad < 3:
            n += 1; a, b = g.uniform(0, .25), g.uniform(.005, .2); at = int(time.time() * 1000); f = t.root / 'src/f01.js'; c = t.root / 'base.json'; old = c.read_bytes()
            f.write_text(src(f'lost {seed}.{n}')); time.sleep(a); c.write_text(BASECFG(False)); time.sleep(b); c.write_bytes(old)
            if t.settle(15, 1.0): continue
            d = t.compare(t.root)
            if not d: continue
            time.sleep(20); d = t.compare(t.root)
            if d: bad += 1; say('LOST', variant, seed, n, f'config {a * 1000:.0f} ms after the edit, back after {b * 1000:.0f} ms', brief(d)); passes(t, variant, at - 50); c.write_text(BASECFG(False)); t.settle(30); c.write_bytes(old); t.settle(30)
        say('LOSTS', variant, seed, 'tries', n, 'lost', bad)
    except Exception as e: say('LOSTS', variant, seed, 'ERROR', repr(e))
    finally: t.stop()
# The steps of the round in which seed 6 lost an edit of src/f16.js: seconds, worktree, kind, hold, linted file, input.
ORDER = [[0.0, "repo", "input-swap", 0.03, "f12.js", "lib/dyn.mjs"], [0.3, "second", "input-back", 0.2, "f18.js", "data/prom.txt"], [0.6, "repo", "nested", 0.5, "f07.js", "packages/linked/index.mjs"], [0.62, "repo", "commit", 0.2, "f25.js", "data/sync.txt"], [0.93, "second", "linted-swap", 0.2, "f16.js", "data/prom.txt"], [1.24, "repo", "linted-swap", 0.9, "f05.js", "lib/req.cjs"], [1.54, "second", "linted-back", 0.5, "f28.js", "data/prom.txt"], [2.14, "second", "input-back", 0.5, "f25.js", "lib/table.json"], [2.66, "second", "input", 0.5, "f00.js", "base.json"], [3.36, "second", "input-back", 0, "f26.js", "data/late.txt"], [3.66, "second", "linted", 0.03, "f15.js", "data/late.txt"], [3.68, "second", "input-back", 0, "f00.js", "lib/table.json"], [3.78, "second", "touch", 0.9, "f16.js", "lib/req.cjs"], [4.08, "repo", "input-back", 0.5, "f09.js", "lib/static.mjs"], [5.29, "second", "note", 0.9, "f25.js", "lib/dyn.mjs"], [5.31, "repo", "touch", 0.5, "f20.js", "base.json"], [6.01, "second", "new", 0.5, "f06.js", "lib/dyn.mjs"], [6.11, "repo", "linted", 0.03, "f27.js", "lib/req.cjs"], [6.81, "repo", "linted-back", 0.2, "f04.js", "lib/table.json"], [7.31, "repo", "nested", 0.9, "f01.js", "data/late.txt"], [8.01, "repo", "input-swap", 0, "f29.js", "base.json"]]
def replay(variant, cli, seed):
    g = random.Random(seed); t = Tree(f'{variant}-p{seed}', cli, slow=500, each=15, files=30, second=True); n = bad = other = 0; end = now() + float(os.environ.get('SECONDS_LONG', 900))
    try:
        t.start(); say('REPLAY', variant, seed, 'start', t.settle(90))
        while now() < end:
            n += 1; since = int(time.time() * 1000); (t.root / '.oxlintrc.json').write_text(ROOTCFG(20000 + n)); time.sleep(g.uniform(0, 4)); k = 0; t0 = now(); shift = 0
            for at, name, kind, hold, f, p in ORDER:
                k += 1; shift += g.uniform(-.05, .06); time.sleep(max(0, t0 + at + shift - now())); r = next(x for x in t.roots if x.name == name); f, p, nested, tag = r / 'src' / f, r / p, r / 'src/sub/.oxlintrc.json', f'{seed}.{n}.{k}'
                other_text = lambda: BASECFG(False) if p.name == 'base.json' else f"export const v = '{tag}';\n" if p.suffix == '.mjs' else f"exports.v = '{tag}';\n" if p.suffix == '.cjs' else json.dumps({'v': tag}) if p.suffix == '.json' else tag
                if kind == 'linted': f.write_text(src(tag))
                if kind == 'linted-swap': swap(f, src(tag))
                if kind == 'linted-back': old = f.read_bytes(); f.write_text(src(tag)); time.sleep(hold); f.write_bytes(old)
                if kind == 'input': p.write_bytes(p.read_bytes())  # base.json got the text that it had
                if kind == 'input-swap': swap(p, p.read_bytes() if p.name == 'base.json' else other_text())
                if kind == 'input-back': old = p.read_bytes(); p.write_text(other_text()); time.sleep(hold); p.write_bytes(old)
                if kind == 'nested': nested.unlink() if nested.exists() else nested.write_text(NESTED(False))
                if kind == 'touch': os.utime(f)
                if kind == 'note': (r / 'note.txt').write_text(tag)
                if kind == 'commit': t.git('add', '-A', root=r); t.git('commit', '-qm', 'w', root=r, ok=False)
                if kind == 'new': (r / 'src/n15.js').write_text(src(tag))
            if t.settle(25, 1.0) and n % 5: continue
            if t.settle(40): d = [x for x in (t.compare(r) for r in t.roots) if x]
            else: time.sleep(5); d = [x for x in (t.compare(r) for r in t.roots) if x] or ['not settled']
            if not d: continue
            lost = [(p, v) for x in d if isinstance(x, dict) for p, v in x.items() if json.dumps(v['state'][:2]) == '["fail", 0]' or v['state'][0] == 'pass']
            bad += bool(lost); other += not lost; say('LOST' if lost else 'OTHER', variant, seed, n, [brief(x) for x in d][:2])
            if lost and bad <= 2: passes(t, f'{variant}{seed}', since)
            for r in t.roots:
                for f in r.glob('src/f*.js'): f.write_text(src(f'heal {n} {f.stem}'))
            t.settle(40)
        (t.root / 'data/sync.txt').write_text('planted'); say('PLANT', variant, seed, 'found' if t.compare(t.root) else 'MISSED')
        say('REPLAYS', variant, seed, 'tries', n, 'lost', bad, 'other', other)
    except Exception as e: say('REPLAYS', variant, seed, 'ERROR', repr(e), traceback.format_exc()[-400:])
    finally: t.stop()
# ---------------------------------------------------------------- random
def series(variant, cli, seed, rounds):
    seed, _, copy = seed.partition(':'); seed = int(seed); variant += copy; g = random.Random(seed); t = Tree(f'{variant}-r{seed}', cli, slow=500, each=15, files=30, second=seed % 3 == 0); tally = {}; kept = 0
    wrong = 0; count = [0]; trace = []; t0 = now()
    def tag(): count[0] += 1; return f'{seed}.{count[0]}'
    def text(p):
        v = tag()
        if p == '.oxlintrc.json': return ROOTCFG(count[0], g.random() < .5)
        if p == 'base.json': return BASECFG(g.random() < .5)
        if p.endswith('.oxlintrc.json'): return NESTED(g.random() < .5)
        if p.endswith('.mjs'): return f"export const v = '{v}';\n"
        if p.endswith('.cjs'): return f"exports.v = '{v}';\n"
        if p.endswith('.json'): return json.dumps({'v': v})
        return src(v) if p.endswith('.js') else v
    INPUT = ['.oxlintrc.json', 'base.json', 'lib/static.mjs', 'lib/dyn.mjs', 'lib/req.cjs', 'lib/table.json', 'packages/linked/index.mjs', 'data/sync.txt', 'data/late.txt', 'data/prom.txt']
    def step(r):
        k = g.choices(['note', 'linted', 'linted-back', 'linted-swap', 'input', 'input-back', 'input-swap', 'nested', 'nested-flash', 'touch', 'stash', 'switch', 'commit', 'new', 'gone', 'kill'], [4, 4, 4, 2, 2, 6, 2, 1, 2, 1, 1, 1, 1, 1, 1, .3])[0]
        tally[k] = tally.get(k, 0) + 1; began = now(); hold = g.choice([0, .03, .2, .5, .9]); f = r / f'src/f{g.randrange(30):02}.js'; p = r / g.choice(INPUT); nested = r / 'src/sub/.oxlintrc.json'
        trace.append([round(began - t0, 2), r.name, k, hold, f.name, str(p.relative_to(r))])
        if k == 'note': (r / 'note.txt').write_text(tag())
        if k == 'linted': f.write_text(src(tag()))
        if k == 'linted-swap': swap(f, src(tag()))
        if k == 'linted-back' and f.exists(): old = f.read_bytes(); f.write_text(src(tag())); time.sleep(hold); f.write_bytes(old)
        if k == 'input': p.write_text(text(str(p.relative_to(r))))
        if k == 'input-swap': swap(p, text(str(p.relative_to(r))))
        if k == 'input-back': old = p.read_bytes(); p.write_text(text(str(p.relative_to(r)))); time.sleep(hold); p.write_bytes(old)
        if k == 'nested': nested.unlink() if nested.exists() else nested.write_text(NESTED(g.random() < .5))
        if k == 'nested-flash':
            old = nested.read_bytes() if nested.exists() else None
            nested.write_text(NESTED(g.random() < .5)); time.sleep(hold); nested.write_bytes(old) if old else nested.unlink()
        if k == 'touch': os.utime(g.choice([f, p]) if f.exists() else p)
        if k == 'stash': t.git('stash', 'push', '-q', '-u', root=r, ok=False); time.sleep(hold); t.git('stash', 'pop', '-q', root=r, ok=False)
        if k == 'switch': t.git('add', '-A', root=r); t.git('commit', '-qm', 'w', root=r, ok=False); b = t.git('branch', '--show-current', root=r).strip(); t.git('checkout', '-q', 'alt-' + r.name, root=r); time.sleep(hold); t.git('checkout', '-q', b, root=r)
        if k == 'commit': t.git('add', '-A', root=r); t.git('commit', '-qm', 'w', root=r, ok=False)
        if k == 'new': (r / f'src/n{g.randrange(5)}5.js').write_text(src(tag()))
        if k == 'gone' and f.exists(): f.unlink()
        if k == 'kill': t.kill(); t.start()
    try:
        t.start(); ok = t.settle(90); d = [t.compare(r) for r in t.roots]; say('SERIES', variant, seed, 'start', ok, 'equal' if not any(d) else [brief(x) for x in d if x])
        for n in range(rounds):
            trace.clear(); before = len(t.lints()); (t.root / '.oxlintrc.json').write_text(ROOTCFG(10000 + n)); end, steps = now() + g.uniform(4, 9), 0
            while now() < end: time.sleep(g.choice([.02, .1, .3, .7])); step(g.choice(t.roots)); steps += 1
            ok = t.settle(75)
            d = [x for x in (t.compare(r) for r in t.roots) if x]
            if d and ok: time.sleep(6); ok = t.settle(40); d = [x for x in (t.compare(r) for r in t.roots) if x]
            wrong += bool(d) or not ok
            if d or not ok:
                say('TRACE', variant, seed, n, 'at', round(now() - t0, 1), json.dumps(trace))
                bad = sorted({p for x in d if isinstance(x, dict) for p in x})
                for q in bad[:2]:
                    for r in t.roots: say('LOOK', variant, seed, n, r.name, q, 'disk', blob(r / q) if (r / q).exists() else None, 'mtime', (r / q).stat().st_ctime if (r / q).exists() else None, 'now', time.time(), 'status', run(r, t.env, *t.cli, 'status', q, ok=False)[:900].replace('\n', ' / '))
                    for w, rows in t.states().items(): say('LOOK', variant, seed, n, w[:6], q, json.dumps([x for i, x in enumerate(rows.get(q, [])) if i != 4]))
                for w, k, v in t.query("select 1, key, value from meta where key like 'lint-cursor%' or key like 'lint-failed%' or key like 'lint-quiet%'"): say('META', variant, seed, n, k[:18], v[:300])
                for f in sorted(t.root.glob('.git/squeal/**/*.log'))[-3:]: say('LOG', variant, seed, n, f.name, f.read_text(errors='replace')[-900:].replace('\n', ' / '))
                late = t.settle(90); d2 = [x for x in (t.compare(r) for r in t.roots) if x]; say('LATER', variant, seed, n, late, 'equal' if not d2 else [brief(x) for x in d2])
                (t.root / 'note.txt').write_text(tag()); late = t.settle(40); d2 = [x for x in (t.compare(r) for r in t.roots) if x]; say('AFTER-NOTE', variant, seed, n, late, 'equal' if not d2 else [brief(x) for x in d2])
            say('REST', variant, seed, n, 'equal' if ok and not d else 'WRONG' if ok else 'NOT-SETTLED', 'steps', steps, 'calls', len(t.lints()) - before, '' if ok and not d else [brief(x) for x in d])
        (t.root / 'data/sync.txt').write_text('planted'); d = t.compare(t.root); say('PLANT', variant, seed, 'found' if d else 'MISSED')
    except Exception as e: say('SERIES', variant, seed, 'ERROR', repr(e), traceback.format_exc()[-500:])
    finally:
        t.stop()
        if wrong:
            passes(t, variant)
        say('TALLY', variant, seed, 'wrong rests', wrong, json.dumps(tally))
# ---------------------------------------------------------------- what a plugin remembers of one file for the next
MEMORY = '''const seen = new Map(); const nap = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms); nap(SLOW); nap(EACH);
export default { meta: { name: 'local' }, rules: { d: { create: (c) => ({ Program(node) { const own = c.sourceCode.text.split('\\n')[0]; seen.set(c.filename.split('/').pop(), own); EXTRA
  c.report({ node, message: JSON.stringify({ own, first: seen.get('f00.js') ?? 'none' }) }); } }) } } };
'''
def memory(variant, cli):
    t = Tree(f'{variant}-memory', cli, plugin=MEMORY)
    try:
        t.start(); say('MEMORY', variant, 'start', t.settle(60), brief(t.compare(t.root)) if t.compare(t.root) else 'equal')
        for n, m in enumerate(['during', 'later']):
            time.sleep(1)
            for f in ('started', 'go', 'ran', 'end'): (t.hold / f).unlink(missing_ok=True)
            calls = len(t.lints())
            if m == 'during': (t.hold / 'arm').write_text('')
            (t.root / '.oxlintrc.json').write_text(ROOTCFG(50 + n))
            if m == 'during':
                wait(t.hold / 'started'); (t.hold / 'go').write_text(''); wait(t.hold / 'ran'); (t.root / 'src/f00.js').write_text(src('new during')); time.sleep(.9); (t.hold / 'end').write_text('')
            else: t.settle(40); (t.root / 'src/f00.js').write_text(src('new later'))
            ok = t.settle(40); d = t.compare(t.root); say('MEMORY', variant, m, 'settled', ok, 'equal' if not d else 'WRONG ' + brief(d), 'calls', t.lints()[calls:])
    except Exception as e: say('MEMORY', variant, 'ERROR', repr(e))
    finally: t.stop()
deps = work / 'deps'; deps.mkdir(parents=True)
(deps / 'package.json').write_text(json.dumps(dict(name='d', private=True, devDependencies={'vitest': '5.0.3', 'vite': '8.4.0', 'oxlint': '1.90.0'})))
run(deps, dict(os.environ), 'npm', 'install', '--silent', '--no-audit', '--no-fund', timeout=200)
if mode == 'cases': todo = [lambda v=v, c=c, k=k: case(v, c, k) for k in (os.environ['KINDS'].split(',') if os.environ.get('KINDS') else CASES) for v, c in variants]
if mode == 'random': todo = [lambda v=v, c=c, s=s: series(v, c, s, int(os.environ.get('ROUNDS', 7))) for s in os.environ['SEEDS'].split(',') for v, c in variants]
if mode == 'lost': todo = [lambda v=v, c=c, s=s: lost(v, c, s) for s in map(int, os.environ['SEEDS'].split(',')) for v, c in variants]
if mode == 'replay': todo = [lambda v=v, c=c, s=s: replay(v, c, s) for s in map(int, os.environ['SEEDS'].split(',')) for v, c in variants]
if mode == 'memory': todo = [lambda v=v, c=c: memory(v, c) for v, c in variants]
def worker():
    while True:
        with out:
            if not todo: return
            f = todo.pop(0)
        f()
ts = [threading.Thread(target=worker) for _ in range(int(os.environ.get('THREADS', 4)))]
[x.start() for x in ts]; [x.join() for x in ts]; say('END')

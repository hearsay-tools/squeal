"""Row 1225 review. probe.py cases|random|memory <work> <name=JSON command>...
Every finding's text holds all that the plugin used, so an answer that rests on an old input differs from a fresh run."""
import contextlib, hashlib, json, os, random, re, shutil, signal, sqlite3, subprocess as sp, sys, threading, time, traceback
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
if (kind === "config" && existsSync(HOLD + "/armc")) { rmSync(HOLD + "/armc"); writeFileSync(HOLD + "/startedc", ""); while (!existsSync(HOLD + "/goc")) nap(); }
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
    f = t.home / 'T1225.log'
    for l in (f.read_text(errors='replace').splitlines() if f.exists() else ['0 none']):
        if int(l.split(' ', 1)[0]) >= since: say('PASS', variant, l[:900])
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
STATIC = "export const v = 's0';\n"
HANG = "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 60000); export const v = 's0';\n"
def taken(variant, cli, kind, tries):
    # An edit of a linted file, and a tool that cannot take it at once. At rest the file has the answer for its text.
    g = random.Random(kind); t = Tree(f'{variant}-t-{kind}', cli, slow=100 if kind in ('busyflash', 'killflash') else 0); bad = unsettled = 0; most = 0; idle = 0
    f, lib, base = t.root / 'src/f01.js', t.root / 'lib/static.mjs', t.root / 'base.json'
    try:
        t.start()
        if not t.settle(60): say('TAKEN', variant, kind, 'NOT-SETTLED at the start'); return
        for n in range(tries):
            time.sleep(.5); calls = len(t.lints()); began = now()
            if kind in ('hang7', 'hang14'): lib.write_text(HANG); f.write_text(src(f'{kind} {n}')); time.sleep(7 if kind == 'hang7' else 14); lib.write_text(STATIC)
            if kind == 'throw': lib.write_text("throw new Error('no');\n"); f.write_text(src(f'{kind} {n}')); time.sleep(g.choice([.4, 1.5, 3])); lib.write_text(STATIC)
            if kind == 'exit': lib.write_text('process.exit(3);\n'); f.write_text(src(f'{kind} {n}')); time.sleep(g.choice([.4, 1.5, 3])); lib.write_text(STATIC)
            if kind == 'hangkill': lib.write_text(HANG); f.write_text(src(f'{kind} {n}')); time.sleep(g.uniform(.3, 7)); t.kill(); t.start(); time.sleep(g.uniform(0, 7)); lib.write_text(STATIC)
            if kind == 'killflash':
                f.write_text(src(f'{kind} {n}')); time.sleep(g.uniform(0, .5)); t.kill(); w = threading.Thread(target=t.start); w.start()
                old = base.read_bytes(); time.sleep(g.uniform(0, .6)); base.write_text(BASECFG(False)); time.sleep(g.uniform(.01, .25)); base.write_bytes(old); w.join()
            if kind == 'busyflash':
                (t.root / 'src/f02.js').write_text(src(f'other {n}')); time.sleep(g.uniform(.1, .4)); f.write_text(src(f'{kind} {n}')); old = base.read_bytes(); time.sleep(g.uniform(0, .3)); base.write_text(BASECFG(False)); time.sleep(g.uniform(.01, .25)); base.write_bytes(old)
            ok = t.settle(40); d = t.compare(t.root)
            if d: time.sleep(10); d = t.compare(t.root)
            c = [x for x in t.lints()[calls:] if 'src/f01.js' in x]; most = max(most, len(c)); rest = len(t.lints()); time.sleep(3); idle += len(t.lints()) - rest
            if d or not ok:
                bad += bool(d); unsettled += not ok; say('TAKEN', variant, kind, n, 'LOST' if ok or 'src/f01.js' in (d or '') and d['src/f01.js']['state'][0] == 'fail' else 'NOT-SETTLED', f'after {now() - began:.0f} s', 'calls with it', len(c), brief(d) if d else 'equal'); passes(t, variant, int((time.time() - (now() - began)) * 1000) - 100)
                (t.root / '.oxlintrc.json').write_text(ROOTCFG(500 + n)); say('TAKEN', variant, kind, n, 'after another config', t.settle(60), 'equal' if not t.compare(t.root) else 'differs')
        say('TAKENS', variant, kind, 'tries', tries, 'lost', bad, 'unsettled', unsettled, 'most calls of the edited file', most, 'calls while at rest', idle)
    except Exception as e: say('TAKENS', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-300:])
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
# ---------------------------------------------------------------- round two: a config that is written all the time, and what an agent is told
def ignored(t):
    (t.root / 'generated').mkdir(); (t.root / 'generated/base.json').write_text(BASECFG()); (t.root / '.oxlintrc.json').write_text(ROOTCFG().replace('./base.json', './generated/base.json'))
    t.git('add', '-A'); t.git('commit', '-qm', 'two', ok=False)
def starts(t): return [json.loads(x)['at'] for x in (t.hold / 'log').read_text().splitlines() if json.loads(x).get('kind') == 'lint']
def grow(variant, cli, kind):
    where, every = kind.split('@'); every = float(every); t = Tree(f'{variant}-g-{kind}', cli, slow=500); n = [0]; stop = threading.Event()
    try:
        ignored(t); c = t.root / ('generated/base.json' if where == 'ignored' else '.oxlintrc.json'); f = t.root / 'src/f01.js'; t.start()
        if not t.settle(60): say('GROW', variant, kind, 'NOT-SETTLED at the start'); return
        def writer():
            while not stop.is_set(): c.write_bytes(c.read_bytes()); n[0] += 1; stop.wait(every)
        time.sleep(2); w = threading.Thread(target=writer); w.start(); time.sleep(.5); a = time.time(); f.write_text(src('grown')); first = None
        while time.time() - a < 60:
            if first is None and any(rows.get('src/f01.js', [None, None])[1] == blob(f) and rows['src/f01.js'][0] == 'fail' for rows in t.states().values()): first = round(time.time() - a, 1)
            time.sleep(.2)
        during = [round(x / 1000 - a, 1) for x in starts(t) if x / 1000 > a]; one = [r['src/f01.js'][0:1] + r['src/f01.js'][3:4] for r in t.states().values() if 'src/f01.js' in r]
        stop.set(); w.join(); b = time.time(); ok = t.settle(75, .5); took = round(time.time() - b, 1); d = t.compare(t.root); time.sleep(3); rest = len(starts(t)); time.sleep(40)
        say('GROW', variant, kind, 'writes', n[0], 'first answer for the edit after', first, 'state at 60 s', one, 'calls started at', during, '| after the last write', 'settled' if ok else 'NOT-SETTLED', took, 's', 'equal' if not d else brief(d), 'calls in 40 s of rest', len(starts(t)) - rest)
        for i in range(2):  # the pauses begin at one second again: one write in one call, twice
            for x in ('started', 'go', 'ran', 'end'): (t.hold / x).unlink(missing_ok=True)
            (t.hold / 'arm').write_text(''); f.write_text(src(f'one {i}')); wait(t.hold / 'started'); time.sleep(.2); c.write_bytes(c.read_bytes()); (t.hold / 'go').write_text(''); wait(t.hold / 'ran'); (t.hold / 'end').write_text(''); b = time.time(); ok = t.settle(60, .5); d = t.compare(t.root)
            say('GROW1', variant, kind, i, 'one write in a call:', 'settled' if ok else 'NOT-SETTLED', round(time.time() - b, 1), 's', 'equal' if not d else brief(d)); time.sleep(3)
    except Exception as e: say('GROW', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-300:])
    finally: stop.set(); t.stop()
NEWS = """export default { meta: { name: 'local' }, rules: { d: { create: (c) => ({ Program(node) { if (c.sourceCode.text.includes('BAD')) c.report({ node, message: 'the bad ' + c.sourceCode.text.split('\\n')[0] }); } }) } } };
"""
def news(variant, cli, kind):
    fine = {f'src/f{i:02}.js': f'export const a = {i};\n' for i in range(6)}
    t = Tree(f'{variant}-n-{kind}', cli, plugin=NEWS, more={**fine, 'src/sub/x.js': 'export const x = 1;\n', 'src/sub/y5.js': 'export const y = 1;\n'}); f = t.root / 'src/f01.js'
    def hook(name, event, **extra):
        p = sp.run([*cli, 'hook', 'claude-code', name], cwd=t.root, env={**t.env, 'CLAUDE_CODE_SESSION_ATTENDED': '1', 'CLAUDE_PROJECT_DIR': str(t.root)}, input=json.dumps(dict(session_id='11111111-2222-4333-8444-555555555555', transcript_path='/dev/null', cwd=str(t.root), permission_mode='default', hook_event_name=event, **extra)), capture_output=True, text=True, timeout=30)
        return p.stdout.strip() + (' ERR ' + p.stderr.strip()[:200] if p.stderr.strip() else '')
    def tell(what, o):
        if o: say('TOLD', variant, kind, what, o[:900].replace('\n', ' / '))
    try:
        ignored(t); c = t.root / ('generated/base.json' if kind == 'ignored' else '.oxlintrc.json'); t.start(); say('NEWS', variant, kind, 'start', t.settle(60), 'equal' if not t.compare(t.root) else 'differs')
        tell('session-start', hook('session-start', 'SessionStart', source='startup')); tell('prompt', hook('user-prompt-submit', 'UserPromptSubmit', prompt='go'))
        for _ in range(4): tell('before', hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Read'}])); time.sleep(.3)
        for i, text in enumerate(['export const a = 1; // BAD one\n', 'export const a = 2;\n', 'export const a = 3; // BAD two\n']):
            time.sleep(1.5); last = (t.query('select max(id) from transitions') or [[0]])[0][0] or 0
            for x in ('started', 'go', 'ran', 'end'): (t.hold / x).unlink(missing_ok=True)
            hook('pre-tool-use', 'PreToolUse', tool_name='Edit', tool_input={'file_path': str(f)}); (t.hold / 'arm').write_text(''); f.write_text(text); a = now(); wait(t.hold / 'started'); time.sleep(.2)
            if kind != 'none': c.write_bytes(c.read_bytes())
            time.sleep(.2); (t.hold / 'go').write_text(''); wait(t.hold / 'ran'); (t.hold / 'end').write_text(''); end = now() + 12
            while now() < end: tell(f'{i} batch {now() - a:.1f} s', hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}])); time.sleep(.3)
            tell(f'{i} stop', hook('stop', 'Stop', stop_hook_active=False))
            say('NEWS', variant, kind, i, 'now', 'fail' if 'BAD' in text else 'pass', 'settled', t.settle(40, .5), 'equal' if not t.compare(t.root) else 'differs', 'transitions', t.query('select c.path, t.kind from transitions t join checks c on c.id=t.check_id where t.id>?', last), 'meta', [(k.split(':')[0], v[:200]) for k, v in t.query("select key, value from meta where key like 'lint-keying%' or key like 'lint-failure%'")])
    except Exception as e: say('NEWS', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-300:])
    finally:
        for x in ('go', 'end'): (t.hold / x).write_text('')
        t.stop()
# ---------------------------------------------------------------- round three: what survives a refused pass
OTHERCFG = BASECFG(False)
def own_config(t):
    for r in t.roots:
        (r / 'generated').mkdir(exist_ok=True); (r / 'generated/base.json').write_text(BASECFG()); (r / '.oxlintrc.json').write_text(ROOTCFG().replace('./base.json', './generated/base.json')); t.git('add', '-A', root=r); t.git('commit', '-qm', 'own', root=r, ok=False)
def refuse(t, act):
    """`act` starts a pass. Its lint call sees the ignored config written again with the same bytes. True when the call was held."""
    c = t.root / 'generated/base.json'
    for x in ('started', 'go', 'ran', 'end'): (t.hold / x).unlink(missing_ok=True)
    (t.hold / 'arm').write_text(''); act()
    try: wait(t.hold / 'started', 12)
    except TimeoutError: (t.hold / 'arm').unlink(missing_ok=True); return False
    time.sleep(.05); c.write_bytes(c.read_bytes()); (t.hold / 'go').write_text(''); wait(t.hold / 'ran'); (t.hold / 'end').write_text(''); return True
STORM = ['other', 'other-back', 'edit-again', 'undo', 'delete', 'edit-two', 'new', 'nested', 'root-config', 'refuse-again', 'kill', 'kill-edit', 'kill-other', 'second', 'commit', 'nothing']
def storm(variant, cli, seed):
    g = random.Random(seed); t = Tree(f'{variant}-s{seed}', cli, slow=100, files=10, second=int(seed) % 2 == 0); end = now() + 330; n = bad = late = 0; tally = {}; other = False
    try:
        own_config(t); t.start(); say('STORM', variant, seed, 'start', t.settle(90))
        while now() < end:
            k = STORM[n % len(STORM)] if n < len(STORM) else g.choice(STORM); n += 1; tally[k] = tally.get(k, 0) + 1; r = t.root; c = r / 'generated/base.json'; f = r / f'src/f{g.randrange(8):02}.js'; old = f.read_bytes() if f.exists() else None; f2 = r / f'src/f{g.randrange(8, 10):02}.js'; v = f'{seed}.{n}'
            time.sleep(.6); many = g.random() < .3
            def act():
                if many: (r / '.oxlintrc.json').write_text(ROOTCFG(100 + n).replace('./base.json', './generated/base.json'))
                f.write_text(src(v))
            held = refuse(t, act); time.sleep(g.choice([.05, .2, .5, .8]))
            def flip(): c.write_text(BASECFG() if json.loads(c.read_text()) == json.loads(OTHERCFG) else OTHERCFG)
            if k == 'other': flip()
            if k == 'other-back': b = c.read_bytes(); flip(); time.sleep(g.choice([.05, .5, 1])); c.write_bytes(b)
            if k == 'edit-again': f.write_text(src(v + ' again'))
            if k == 'undo' and old: f.write_bytes(old)
            if k == 'delete': f.unlink()
            if k == 'edit-two': f2.write_text(src(v + ' two'))
            if k == 'new': (r / f'src/n{g.randrange(3)}.js').write_text(src(v + ' new'))
            if k == 'nested': x = r / 'src/sub/.oxlintrc.json'; x.unlink() if x.exists() else x.write_text(NESTED(False))
            if k == 'root-config': (r / '.oxlintrc.json').write_text(ROOTCFG(200 + n, g.random() < .5).replace('./base.json', './generated/base.json'))
            if k == 'refuse-again': refuse(t, lambda: None); refuse(t, lambda: None)
            if k == 'kill': t.kill(); t.start()
            if k == 'kill-edit': t.kill(); f.write_text(src(v + ' killed')); f2.write_text(src(v + ' killed')); t.start()
            if k == 'kill-other': t.kill(); flip(); t.start()
            if k == 'second' and len(t.roots) > 1: w = t.roots[1]; (w / 'src' / f.name).write_text(src(v + ' second')); (w / 'generated/base.json').write_bytes((w / 'generated/base.json').read_bytes())
            if k == 'commit': t.git('add', '-A'); t.git('commit', '-qm', v, ok=False)
            ok = t.settle(50, 1.6); d = [x for x in (t.compare(q) for q in t.roots) if x]
            if d and ok: time.sleep(4); d = [x for x in (t.compare(q) for q in t.roots) if x]
            if d or not ok:
                bad += 1; say('STORMROW', variant, seed, n, k, 'many' if many else 'one', 'held', held, f.name, 'WRONG' if ok else 'NOT-SETTLED', [brief(x)[:420] for x in d]); (r / 'note.txt').write_text(v); s2 = t.settle(40, 1.6); d = [x for x in (t.compare(q) for q in t.roots) if x]; say('STORMROW', variant, seed, n, 'after a write to another file', s2, 'equal' if not d else [brief(x)[:300] for x in d])
                if d: (r / '.oxlintrc.json').write_text(ROOTCFG(900 + n).replace('./base.json', './generated/base.json')); t.settle(40)
        (t.root / 'data/sync.txt').write_text('planted'); say('STORMS', variant, seed, 'rounds', n, 'not equal', bad, 'planted', 'found' if t.compare(t.root) else 'MISSED', json.dumps(tally))
    except Exception as e: say('STORMS', variant, seed, 'ERROR', repr(e), traceback.format_exc()[-400:])
    finally:
        for x in ('go', 'end'): (t.hold / x).write_text('')
        t.stop()
def shown(variant, cli, kind):
    """What the commands say while the ignored config is written without a pause and no call can count."""
    fine = {f'src/f{i:02}.js': f'export const a = {i};\n' for i in range(6)}; every = .02 if 'fast' in kind else .3
    t = Tree(f'{variant}-w-{kind}', cli, plugin=NEWS, more={**fine, 'src/sub/x.js': 'export const x = 1;\n', 'src/sub/y5.js': 'export const y = 1;\n', 'src/f02.js': 'export const a = 1; if (a) {}\n'}); stop = threading.Event(); hold = threading.Lock()
    try:
        own_config(t); c = t.root / 'generated/base.json'; t.start(); say('SHOWN', variant, kind, 'start', t.settle(60), 'equal' if not t.compare(t.root) else 'differs')
        def writer():
            while not stop.is_set():
                with hold: c.write_bytes(c.read_bytes())
                stop.wait(every)
        time.sleep(1); w = threading.Thread(target=writer); w.start(); time.sleep(.3)
        if 'other' in kind:
            with hold: c.write_text(OTHERCFG)
        if 'root' in kind: (t.root / '.oxlintrc.json').write_text(json.dumps({**json.loads(ROOTCFG(1).replace('./base.json', './generated/base.json')), 'rules': {'local/d': 'off', 'no-empty': 'off'}}))
        (t.root / 'src/f01.js').write_text('export const a = 1; // BAD one\n'); a = now()
        for at in (4, 14):
            time.sleep(max(0, a + at - now())); st = {p: v[0:1] + v[2:4] for rows in t.states().values() for p, v in rows.items() if p in ('src/f01.js', 'src/f02.js', 'src/f03.js')}
            say('SHOWN', variant, kind, f'{at} s', 'rows', json.dumps(st))
            for a2 in (['status', 'src/f01.js', 'src/f02.js'], ['lint'], ['status', '--wait', '1500', 'src/f01.js']): say('SHOWN', variant, kind, f'{at} s', ' '.join(a2), '=>', run(t.root, t.env, *cli, *a2, ok=False)[:700].replace('\n', ' / '))
        stop.set(); w.join(); b = now(); ok = t.settle(75, .5); d = t.compare(t.root); say('SHOWN', variant, kind, 'after the last write', ok, round(now() - b, 1), 's', 'equal' if not d else brief(d))
    except Exception as e: say('SHOWN', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-300:])
    finally: stop.set(); t.stop()
def backlog(variant, cli, kind):
    """A config change asks for all of 90 files in several calls. One call is refused, and a file that has its answer already is edited in the pause."""
    files = {f'src/f{i:02}.js': f'export const a = {i};\n' for i in range(90)}
    t = Tree(f'{variant}-b-{kind}', cli, plugin=NEWS.replace("export default", "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 300);\nexport default"), more={**files, 'src/sub/x.js': 'export const x = 1;\n', 'src/sub/y5.js': 'export const y = 1;\n'})
    def hook(name, event, **extra):
        p = sp.run([*cli, 'hook', 'claude-code', name], cwd=t.root, env={**t.env, 'CLAUDE_CODE_SESSION_ATTENDED': '1', 'CLAUDE_PROJECT_DIR': str(t.root)}, input=json.dumps(dict(session_id='11111111-2222-4333-8444-555555555555', transcript_path='/dev/null', cwd=str(t.root), permission_mode='default', hook_event_name=event, **extra)), capture_output=True, text=True, timeout=30); return p.stdout.strip()
    try:
        own_config(t); t.start(); t.settle(60); hook('session-start', 'SessionStart', source='startup'); hook('user-prompt-submit', 'UserPromptSubmit', prompt='go')
        for i in range(3):
            time.sleep(1.5); calls = len(t.lints()); last = (t.query('select max(id) from transitions') or [[0]])[0][0] or 0; r = t.root / '.oxlintrc.json'
            for x in ('started', 'go', 'ran', 'end'): (t.hold / x).unlink(missing_ok=True)
            r.write_text(ROOTCFG(300 + i).replace('./base.json', './generated/base.json')); a = now()
            while len(t.lints()) == calls and now() - a < 20: time.sleep(.005)
            (t.hold / 'arm').write_text(''); wait(t.hold / 'started', 20); first = t.lints()[calls][0]; c = t.root / 'generated/base.json'; f = t.root / first; bad = 'BAD' not in f.read_text(); state = [v[first][0] for v in t.states().values() if first in v]
            if kind == 'refused': c.write_bytes(c.read_bytes())
            time.sleep(.2); (t.hold / 'go').write_text(''); wait(t.hold / 'ran'); (t.hold / 'end').write_text(''); time.sleep(.3); hook('pre-tool-use', 'PreToolUse', tool_name='Edit', tool_input={'file_path': str(f)}); f.write_text(f'export const a = {i}; // {"BAD" if bad else "fine"} {i}\n'); a = now(); told = []
            while now() - a < 14:
                o = hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}])
                if o: told.append(f'{now() - a:.1f} s ' + json.loads(o)['hookSpecificOutput']['additionalContext'][:330].replace('\n', ' / '))
                time.sleep(.3)
            ok = t.settle(40, .5); d = t.compare(t.root); say('BACKLOG', variant, kind, i, first, 'was', state, 'becomes', 'fail' if bad else 'pass', 'settled', ok, 'equal' if not d else brief(d), 'calls', [len(x) for x in t.lints()[calls:]], 'transitions', t.query('select c.path, t.kind from transitions t join checks c on c.id=t.check_id where t.id>?', last), 'told', told)
    except Exception as e: say('BACKLOG', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-300:])
    finally:
        for x in ('go', 'end'): (t.hold / x).write_text('')
        t.stop()
# ---------------------------------------------------------------- round three, repeated: an answer for an old text or config while no pass can key. Every write is a rename.
def unkeyed(variant, cli, kind):
    what, every = kind.split('@'); fine = {f'src/f{i:02}.js': f'export const a = {i};\n' for i in range(6)}
    t = Tree(f'{variant}-u-{kind}', cli, plugin=NEWS, more={**fine, 'src/sub/x.js': 'export const x = 1;\n', 'src/sub/y5.js': 'export const y = 1;\n', 'src/f02.js': 'export const a = 1; if (a) {}\n'}); stop = threading.Event(); hold = threading.Lock(); w = None
    def hook(name, event, **extra):
        q = sp.run([*cli, 'hook', 'claude-code', name], cwd=t.root, env={**t.env, 'CLAUDE_CODE_SESSION_ATTENDED': '1', 'CLAUDE_PROJECT_DIR': str(t.root)}, input=json.dumps(dict(session_id='11111111-2222-4333-8444-555555555555', transcript_path='/dev/null', cwd=str(t.root), permission_mode='default', hook_event_name=event, **extra)), capture_output=True, text=True, timeout=30); return q.stdout.strip()
    def look(at):
        rows = {p[4:]: v[0] for r in t.states().values() for p, v in r.items() if p in ('src/f01.js', 'src/f02.js', 'src/f03.js')}; want = {f[4:]: 'fail' if m else 'pass' for f, m in t.fresh(t.root).items() if f in ('src/f01.js', 'src/f02.js', 'src/f03.js')}
        say('UNKEYED', variant, kind, at, 'rows', json.dumps(rows), 'fresh run', json.dumps(want), '| squeal lint:', run(t.root, t.env, *cli, 'lint', ok=False)[:420].replace('\n', ' / '))
        say('UNKEYED', variant, kind, at, 'status:', run(t.root, t.env, *cli, 'status', ok=False)[:600].replace('\n', ' / '), '| wait:', run(t.root, t.env, *cli, 'status', '--wait', '300', 'src/f01.js', 'src/f03.js', ok=False)[:500].replace('\n', ' / '))
    try:
        own_config(t); c = t.root / 'generated/base.json'; t.start(); say('UNKEYED', variant, kind, 'start', t.settle(60), 'equal' if not t.compare(t.root) else 'differs')
        hook('session-start', 'SessionStart', source='startup'); hook('user-prompt-submit', 'UserPromptSubmit', prompt='go'); time.sleep(1)
        if every == 'once':
            (t.hold / 'armc').write_text(''); swap(c, OTHERCFG); (t.root / 'src/f01.js').write_text('export const a = 1; // BAD one\n'); a = now()
            wait(t.hold / 'startedc', 15); time.sleep(.05); swap(c, c.read_bytes()); (t.hold / 'goc').write_text(''); time.sleep(.35); look('0.4 s'); b = now(); ok = t.settle(60, .5); say('UNKEYED', variant, kind, 'settled', ok, round(now() - b, 1), 's', 'equal' if not t.compare(t.root) else 'differs'); return
        def writer():
            while not stop.is_set():
                with hold: swap(c, c.read_bytes())
                stop.wait(float(every))
        w = threading.Thread(target=writer); w.start(); time.sleep(.3)
        if what == 'other':
            with hold: swap(c, OTHERCFG)
        (t.root / 'src/f01.js').write_text('export const a = 1; // BAD one\n'); a = now(); told = []
        for at in (6, 14, 22):
            while now() - a < at:
                o = hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}])
                if o: told.append(f'{now() - a:.1f} s ' + json.loads(o)['hookSpecificOutput']['additionalContext'][:260].replace('\n', ' / '))
                time.sleep(.5)
            if at == 6: (t.root / 'src/f03.js').write_text('export const a = 3; // BAD three\n')
            else: look(f'{at} s')
        say('UNKEYED', variant, kind, 'told', told, 'stop', hook('stop', 'Stop', stop_hook_active=False)[:500]); stop.set(); w.join(); b = now(); time.sleep(3); look('3 s after the last write'); ok = t.settle(75, .5); say('UNKEYED', variant, kind, 'after the last write', ok, round(now() - b, 1), 's', 'equal' if not t.compare(t.root) else brief(t.compare(t.root)))
    except Exception as e: say('UNKEYED', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-300:])
    finally:
        stop.set(); (t.hold / 'goc').write_text(''); t.stop()
def paused(variant, cli, seed):
    """Other bytes in the pause, by a rename. At rest: right, or unknown, never an old answer."""
    g = random.Random(int(seed)); t = Tree(f'{variant}-p{seed}', cli, files=6); n = 0; tally = {}; end = now() + 200
    try:
        own_config(t); t.start(); t.settle(60); c = t.root / 'generated/base.json'
        while now() < end:
            n += 1; time.sleep(.5); f = t.root / f'src/f{g.randrange(6):02}.js'; refuse(t, lambda: f.write_text(src(f'{seed}.{n}'))); z = g.uniform(0, 1.6); time.sleep(z); swap(c, BASECFG() if json.loads(c.read_text()) == json.loads(OTHERCFG) else OTHERCFG); ok = t.settle(12, 2.5); d = t.compare(t.root)
            r = 'equal' if ok and not d else 'other'
            if r == 'other': o = sorted({v[0] for x in t.states().values() for v in x.values()}); r = 'unknown' if o == ['unknown'] else 'OLD ' + ','.join(o); say('PAUSED', variant, seed, n, f'other bytes {z * 1000:.0f} ms after the call', r, brief(d)[:260] if d else ''); (t.root / 'note.txt').write_text(str(n)); t.settle(30); say('PAUSED', variant, seed, n, 'after a write', 'equal' if not t.compare(t.root) else 'differs')
            tally[r] = tally.get(r, 0) + 1
        say('PAUSES', variant, seed, n, json.dumps(tally))
    except Exception as e: say('PAUSES', variant, seed, 'ERROR', repr(e), traceback.format_exc()[-300:])
    finally:
        for x in ('go', 'end'): (t.hold / x).write_text('')
        t.stop()
# ---------------------------------------------------------------- round four: the way back
FINE = {**{f'src/f{i:02}.js': f'export const a = {i};\n' for i in range(6)}, 'src/sub/x.js': 'export const x = 1;\n', 'src/sub/y5.js': 'export const y = 1;\n', 'src/f02.js': 'export const a = 1; if (a) {}\n'}
def tries(t): return [(json.loads(x)['at'] / 1000, json.loads(x)['kind']) for x in (t.hold / 'log').read_text().splitlines() if json.loads(x).get('kind') in ('config', 'debug', 'lint')]
def late(variant, cli, kind):
    """Other config text, then the same bytes every 0.02 s for T seconds. How long after the last write are the answers right?"""
    T = float(kind.split('#')[0]); t = Tree(f'{variant}-l-{kind}', cli, plugin=NEWS, more=FINE); stop = threading.Event(); hold = threading.Lock(); w = None
    try:
        own_config(t); c = t.root / 'generated/base.json'; f = t.root / 'src/f01.js'; t.start(); t.settle(60); time.sleep(1)
        def writer():
            while not stop.is_set():
                with hold: swap(c, c.read_bytes())
                stop.wait(.02)
        w = threading.Thread(target=writer); w.start(); time.sleep(.3)
        with hold: swap(c, OTHERCFG)
        a = time.time(); f.write_text('export const a = 1; // BAD one\n'); time.sleep(T); stop.set(); w.join(); b = time.time(); right = None
        while time.time() - b < 60:
            st = next(iter(t.states().values()), {})
            if st.get('src/f01.js', [0])[0] == 'fail' and st['src/f02.js'][0] == 'pass' and all(v[0] in ('pass', 'fail') for v in st.values()): right = time.time() - b; break
            time.sleep(.05)
        xs = [x for x, _ in tries(t) if x > a - .3]; groups = [x for i, x in enumerate(xs) if not i or x - xs[i - 1] > .7]; before = [x for x in groups if x < b]; after = [x for x in groups if x >= b]
        say('LATE', variant, kind, 'right after', round(right, 1) if right is not None else 'NEVER in 60', 's | tries started at', [round(x - a, 1) for x in groups], '| writes stopped at', round(b - a, 1), '| next try came', round(after[0] - b, 1) if after else None, 's after the stop,', round(after[0] - before[-1], 1) if after and before else None, 's after the last try |', 'equal' if t.settle(30, .5) and not t.compare(t.root) else 'DIFFERS')
    except Exception as e: say('LATE', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-300:])
    finally: stop.set(); t.stop()
def turn(variant, cli, kind):
    what, *how = kind.split('-'); group = how[0] if how and how[0] in ('commit', 'pause') else None
    more = dict(FINE)
    if group: more['squeal.config.json'] = json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'checks': [{'name': 'style', 'lint': True, 'at': group}], 'complexity': {'enabled': False}, 'coverage': {'enabled': False}})
    t = Tree(f'{variant}-t-{kind}', cli, plugin=NEWS, more=more, second='two' in how); r = t.root; c = r / 'generated/base.json'; told = []
    def hook(name, event, **extra):
        q = sp.run([*cli, 'hook', 'claude-code', name], cwd=r, env={**t.env, 'CLAUDE_CODE_SESSION_ATTENDED': '1', 'CLAUDE_PROJECT_DIR': str(r)}, input=json.dumps(dict(session_id='11111111-2222-4333-8444-555555555555', transcript_path='/dev/null', cwd=str(r), permission_mode='default', hook_event_name=event, **extra)), capture_output=True, text=True, timeout=30); return q.stdout.strip()
    def tell(o, at):
        lines = [x for x in o.replace('\\n', '\n').split('\n') if 'int' in x and ('FAIL lint' in x or 'PASS lint' in x or x.startswith('Lint') or 'lint config' in x or 'findings' in x)]
        if lines: told.append(f'{at} ' + ' / '.join(lines)[:260])
    def refused(act):
        for x in ('startedc', 'goc'): (t.hold / x).unlink(missing_ok=True)
        (t.hold / 'armc').write_text(''); act()
        try: wait(t.hold / 'startedc', 8)
        except TimeoutError: (t.hold / 'armc').unlink(missing_ok=True); return False
        time.sleep(.03); swap(c, c.read_bytes()); (t.hold / 'goc').write_text(''); return True
    def rows(): return {w[:3]: ' '.join(f'{p[4:-3]}={v[0]}' for p, v in sorted(x.items())) for w, x in t.states().items()}
    try:
        own_config(t); t.start()
        if group:
            time.sleep(4)
            for f in sorted(r.glob('src/**/*.js')): f.write_text(f.read_text() + '// v\n')
            t.git('add', '-A'); t.git('commit', '-qm', 'all')
        say('TURN', variant, kind, 'start', t.settle(60), 'equal' if not t.compare(r) else 'differs'); hook('session-start', 'SessionStart', source='startup'); hook('user-prompt-submit', 'UserPromptSubmit', prompt='go')
        for i, bad in enumerate((True, False, True)):
            time.sleep(1.2); told.clear(); f0, f3 = r / 'src/f00.js', r / 'src/f03.js'; new = lambda f: f.write_text(f'export const a = {i}; // {"BAD" if bad else "good"} {f.stem} {i}\n'); last = (t.query('select max(id) from transitions') or [[0]])[0][0] or 0; base = c.read_bytes(); hook('pre-tool-use', 'PreToolUse', tool_name='Edit', tool_input={'file_path': str(f3)}); a = now(); first = None
            if what == 'edit':  # a refused lint call closes the tool, so that the next edit asks for the config again
                if not group: first = refuse(t, lambda: new(f0))
                else: swap(c, base)
                got = refused(lambda: new(f3))
            else: got = refused(lambda: (swap(c, OTHERCFG if json.loads(base) != json.loads(OTHERCFG) else BASECFG()), new(f3)))
            if 'two' in how: s2 = t.roots[1]; swap(s2 / 'generated/base.json', (s2 / 'generated/base.json').read_bytes()); (s2 / 'src/f01.js').write_text(f'export const a = {i}; // {"BAD" if bad else "good"} second {i}\n')
            time.sleep(.2); seen = rows()
            if what == 'back': swap(c, base)
            if 'kill' in how: t.kill(); t.start()
            b = now(); lint = run(r, t.env, *cli, 'lint', ok=False)[:200].replace('\n', ' / ') if 'kill' not in how else ''
            if group:
                time.sleep(5); held = rows(); held_text = run(r, t.env, *cli, 'lint', ok=False)[:260].replace('\n', ' / '); t.git('add', '-A'); t.git('commit', '-qm', f'c{i}')
            right = None
            while now() - b < 45:
                st = t.states(); x = all(any(True for _ in t.match(q, st)) for q in t.roots)
                if x and not any(t.compare(q) for q in t.roots): right = round(now() - b, 1); break
                if 'stop' not in how: tell(hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}]), f'batch {now() - a:.1f}')
                time.sleep(.2)
            if 'stop' in how: tell(hook('stop', 'Stop', stop_hook_active=False), 'stop')
            end = now() + 5
            while now() < end: tell(hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}]), f'batch {now() - a:.1f}'); time.sleep(.4)
            tell(hook('stop', 'Stop', stop_hook_active=False), 'last stop'); text = ' '.join(told); word = 'FAIL lint' if bad else 'PASS lint'
            say('TURN', variant, kind, i, 'becomes', 'fail' if bad else 'pass', 'refused lint', first, 'refused config', got, '| rows then', seen, '| lint then', lint, '| right after', right, 's', '| f00 named', text.count('src/f00.js'), 'f03 named', text.count('src/f03.js'), word, text.count(word), 'told', told, 'transitions', t.query('select c.path, t.kind from transitions t join checks c on c.id=t.check_id where t.id>?', last))
            if group: say('TURN', variant, kind, i, 'before the commit: rows', held, 'lint', held_text)
    except Exception as e: say('TURN', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-400:])
    finally:
        for x in ('go', 'end', 'goc'): (t.hold / x).write_text('')
        t.stop()
def stuck(variant, cli, kind):
    """Group style. The config changes, the call for it is refused, the old config is back before the retry. No hooks, no commit for 15 s, then a commit of the edited file. Which files have no answer, and how long?"""
    group, act = kind.split('-'); more = dict(FINE)
    if group != 'edit': more['squeal.config.json'] = json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'checks': [{'name': 'style', 'lint': True, 'at': group}], 'complexity': {'enabled': False}, 'coverage': {'enabled': False}})
    t = Tree(f'{variant}-s-{kind}', cli, plugin=NEWS, more=more); r = t.root; c = r / 'generated/base.json'; f3 = r / 'src/f03.js'
    def open_(): return [p[4:-3] + '=' + v[0] for x in t.states().values() for p, v in sorted(x.items()) if v[0] not in ('pass', 'fail') or v[2]]
    def cursor(): return [str(v)[:60] for k, v in t.query("select key, value from meta where key like 'lint-cursor%'")]
    try:
        own_config(t); t.start()
        if group != 'edit':
            time.sleep(4)
            for f in sorted(r.glob('src/**/*.js')): f.write_text(f.read_text() + '// v\n')
            t.git('add', '-A'); t.git('commit', '-qm', 'all')
        say('STUCK', variant, kind, 'start', t.settle(60), t.compare(r) or 'equal')
        for i, delay in enumerate((.2, .2, .2, .05, .5, .8, .2, .2)):
            time.sleep(1.5); base = c.read_bytes(); before = cursor(); n = len(tries(t))
            for x in ('startedc', 'goc'): (t.hold / x).unlink(missing_ok=True)
            (t.hold / 'armc').write_text(''); swap(c, OTHERCFG)
            if act == 'edit': swap(f3, f'export const a = 1; // good f03 {i}\n')
            try: wait(t.hold / 'startedc', 8); got = True
            except TimeoutError: (t.hold / 'armc').unlink(missing_ok=True); got = False
            time.sleep(.03); swap(c, c.read_bytes()); (t.hold / 'goc').write_text(''); time.sleep(delay); first = open_(); swap(c, base)
            b, line, last = now(), [], None
            while now() - b < 15:
                o = open_()
                if o != last: line.append(f'{now() - b:.1f}s {len(o)} ' + (','.join(o) if len(o) < 3 else o[0].split('=')[1])); last = o
                if not o and now() - b > 3: break
                time.sleep(.1)
            left = run(r, t.env, *cli, 'lint', ok=False)[:160].replace('\n', ' / '); calls = [k for _, k in tries(t)[n:]]; mid = cursor()
            t.git('add', '-A'); t.git('commit', '-qm', f'c{i}', ok=False); b = now(); after = None
            while now() - b < 12:
                if not open_() and not t.compare(r): after = round(now() - b, 1); break
                time.sleep(.2)
            say('STUCK', variant, kind, i, 'back after', delay, 'refused', got, '| at the refusal', len(first), sorted({x.split('=')[1] for x in first}), '| then', line, '| lint', left, '| after the commit', after, 'still open', open_(), '| calls', calls, '| cursor', before, mid)
            if after is None and open_():
                for f in sorted(r.glob('src/**/*.js')): f.write_text(f.read_text() + '// w\n')
                t.git('add', '-A'); t.git('commit', '-qm', 'heal'); t.settle(20)
    except Exception as e: say('STUCK', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-400:])
    finally:
        for x in ('go', 'end', 'goc'): (t.hold / x).write_text('')
        t.stop()
def lost_release(variant, cli, kind):
    """As `stuck`, but an ordinary edit is linted and committed first, so that no release of an earlier commit is left over. With `turn`: an agent's turn is open."""
    group, how = kind.split('-'); more = dict(FINE); hooks = 'turn' in how
    more['squeal.config.json'] = json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'checks': [{'name': 'style', 'lint': True, 'at': group}], 'complexity': {'enabled': False}, 'coverage': {'enabled': False}})
    t = Tree(f'{variant}-r-{kind}', cli, plugin=NEWS, more=more); r = t.root; c = r / 'generated/base.json'; f3 = r / 'src/f03.js'
    def hook(name, event, **extra):
        if hooks: sp.run([*cli, 'hook', 'claude-code', name], cwd=r, env={**t.env, 'CLAUDE_CODE_SESSION_ATTENDED': '1', 'CLAUDE_PROJECT_DIR': str(r)}, input=json.dumps(dict(session_id='11111111-2222-4333-8444-555555555555', transcript_path='/dev/null', cwd=str(r), permission_mode='default', hook_event_name=event, **extra)), capture_output=True, text=True, timeout=30)
    def open_(): return [p[4:-3] + '=' + v[0] for x in t.states().values() for p, v in sorted(x.items()) if v[0] not in ('pass', 'fail') or v[2]]
    def meta():
        d = {k.split(':')[0]: json.loads(v) for k, v in t.query("select key, value from meta where key like 'lint-cursor%' or key like 'lint-release%' or key like 'lint-quiet%' or key like 'lint-keying%'")}
        return dict(rev=d.get('lint-cursor', {}).get('revision'), env=d.get('lint-cursor', {}).get('environment', '')[:6], release=sorted(d.get('lint-release', {})), quiet=len(d.get('lint-quiet', [])), keying=(d.get('lint-keying', {}).get('seq'), d.get('lint-keying', {}).get('mode')))
    def watch(T, stop=lambda: False, poke=False):
        b, line, last = now(), [], None
        while now() - b < T:
            o = open_()
            if o != last: line.append(f'{now() - b:.1f}s {len(o)}' + (' ' + ','.join(o) if len(o) < 3 else '')); last = o
            if stop() and now() - b > 2: break
            if poke: hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}])
            time.sleep(.2)
        return line
    try:
        own_config(t); t.start(); time.sleep(4)
        for f in sorted(r.glob('src/**/*.js')): f.write_text(f.read_text() + '// v\n')
        t.git('add', '-A'); t.git('commit', '-qm', 'all'); say('LEFT', variant, kind, 'start', t.settle(60), t.compare(r) or 'equal')
        hook('session-start', 'SessionStart', source='startup')
        for i in range(3):
            f1 = r / 'src/f01.js'
            for n in range(2):  # two ordinary edits, each linted
                swap(f1, f'export const a = 1; // f01 {i} {n}\n'); t.git('add', '-A'); t.git('commit', '-qm', f'p{i}{n}'); t.settle(30)
            hook('user-prompt-submit', 'UserPromptSubmit', prompt='go'); time.sleep(1); base = c.read_bytes(); m0 = meta(); o0 = open_()
            for x in ('startedc', 'goc'): (t.hold / x).unlink(missing_ok=True)
            (t.hold / 'armc').write_text(''); swap(c, OTHERCFG); swap(f3, f'export const a = 1; // good f03 {i}\n')
            try: wait(t.hold / 'startedc', 8); got = True
            except TimeoutError: (t.hold / 'armc').unlink(missing_ok=True); got = False
            time.sleep(.03); swap(c, c.read_bytes()); (t.hold / 'goc').write_text(''); time.sleep(.3); m1 = meta(); first = open_(); swap(c, base)
            held = watch(15, poke=True); m2 = meta(); lint = run(r, t.env, *cli, 'lint', ok=False)[:260].replace('\n', ' / ')
            hook('stop', 'Stop', stop_hook_active=False); t.git('add', '-A'); t.git('commit', '-qm', f'c{i}'); after = watch(25, lambda: not open_()); m3 = meta()
            swap(f1, f'export const a = 1; // f01 {i} last\n'); t.git('add', '-A'); t.git('commit', '-qm', f'l{i}'); later = watch(15, lambda: not open_())
            say('LEFT', variant, kind, i, 'refused', got, '| before', o0, m0, '| at the refusal', len(first), sorted({x.split('=')[1] for x in first}), m1, '| old config back', held, m2, '| lint', lint, '| after the end of the turn and a commit of f03', after, m3, '| after a commit of f01', later, '| fresh', t.compare(r) or 'equal')
            if open_():
                for f in sorted(r.glob('src/**/*.js')): f.write_text(f.read_text() + '// w\n')
                t.git('add', '-A'); t.git('commit', '-qm', 'heal'); t.settle(20)
    except Exception as e: say('LEFT', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-400:])
    finally:
        for x in ('go', 'end', 'goc'): (t.hold / x).write_text('')
        t.stop()
def ordinary(variant, cli, kind):
    """`package`: package.json and one file are edited in a turn, the ignored config is written again with the SAME bytes while the config is asked for (after a restart when `-kill`). `cached`: a new worktree of a commit group has all its answers from the shared results; its config changes, is refused and comes back."""
    what, *how = kind.split('-'); group = 'commit' if what == 'cached' else 'pause'; more = dict(FINE)
    more['squeal.config.json'] = json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'checks': [{'name': 'style', 'lint': True, 'at': group}], 'complexity': {'enabled': False}, 'coverage': {'enabled': False}})
    t = Tree(f'{variant}-o-{kind}', cli, plugin=NEWS, more=more); r = t.root
    def hook(name, event, **extra): sp.run([*cli, 'hook', 'claude-code', name], cwd=r, env={**t.env, 'CLAUDE_CODE_SESSION_ATTENDED': '1', 'CLAUDE_PROJECT_DIR': str(r)}, input=json.dumps(dict(session_id='11111111-2222-4333-8444-555555555555', transcript_path='/dev/null', cwd=str(r), permission_mode='default', hook_event_name=event, **extra)), capture_output=True, text=True, timeout=30)
    first_ids = set()
    def open_(): return [p[4:-3] + '=' + v[0] for w, x in t.states().items() if w not in first_ids for p, v in sorted(x.items()) if v[0] not in ('pass', 'fail') or v[2]]
    def watch(T, stop=False, poke=False):
        b, line, last = now(), [], None
        while now() - b < T:
            o = open_()
            if o != last: line.append(f'{now() - b:.1f}s {len(o)}' + (' ' + ','.join(o) if len(o) < 3 else '')); last = o
            if stop and not o and now() - b > 2: break
            if poke: hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}])
            time.sleep(.2)
        return line
    def lint(): return run(r, t.env, *cli, 'lint', ok=False)[:260].replace('\n', ' / ')
    try:
        own_config(t); t.start(); time.sleep(4)
        for f in sorted(r.glob('src/**/*.js')): f.write_text(f.read_text() + '// v\n')
        t.git('add', '-A'); t.git('commit', '-qm', 'all'); say('ORD', variant, kind, 'start', t.settle(60), t.compare(r) or 'equal')
        if what == 'cached':
            first_ids.update(t.states()); w = work / t.name / 'late'; t.git('worktree', 'add', '-q', '-b', 'late', str(w)); t.install(w); (w / 'generated').mkdir(); (w / 'generated/base.json').write_text(BASECFG())
            t.roots.append(w); r = w; n = len(tries(t)); run(r, t.env, *cli, 'start', ok=False); b = now()
            while now() - b < 40 and (len(t.states()) < 2 or open_()): time.sleep(.3)
            time.sleep(2); say('ORD', variant, kind, 'the new worktree has', len(t.states()), 'worktrees, open', open_(), 'calls', [k for _, k in tries(t)[n:]], 'lint', lint())
        c = r / 'generated/base.json'; f1, f3 = r / 'src/f01.js', r / 'src/f03.js'
        if group == 'pause':
            for n in range(2): swap(f1, f'export const a = 1; // {n}\n'); t.settle(30)
            hook('session-start', 'SessionStart', source='startup'); hook('user-prompt-submit', 'UserPromptSubmit', prompt='go'); time.sleep(1)
        for i in range(2):
            base = c.read_bytes()
            for x in ('startedc', 'goc'): (t.hold / x).unlink(missing_ok=True)
            if 'kill' in how: t.kill()
            (t.hold / 'armc').write_text('')
            if what == 'package': d = json.loads((r / 'package.json').read_text()); d['scripts'] = {'x': f'echo {i}'}; swap(r / 'package.json', json.dumps(d)); swap(c, base)
            else: swap(c, OTHERCFG)
            swap(f3, f'export const a = 1; // good f03 {i}\n')
            if 'kill' in how: run(r, t.env, *cli, 'start', ok=False)
            try: wait(t.hold / 'startedc', 10); got = True
            except TimeoutError: (t.hold / 'armc').unlink(missing_ok=True); got = False
            time.sleep(.03); swap(c, c.read_bytes()); (t.hold / 'goc').write_text(''); time.sleep(.3); first = open_(); swap(c, base)
            held = watch(20, poke=group == 'pause'); text = lint()
            if group == 'pause': hook('stop', 'Stop', stop_hook_active=False)
            else: t.git('add', '-A', root=r); t.git('commit', '-qm', f'c{i}', root=r)
            after = watch(15, True)
            swap(f1, f'export const a = 1; // f01 {i} last\n'); t.git('add', '-A', root=r); t.git('commit', '-qm', f'l{i}', root=r); later = watch(15, True); end = lint()
            say('ORD', variant, kind, i, 'refused', got, '| at the refusal', len(first), sorted({x.split('=')[1] for x in first}), '| then', held, '| lint', text, '| after Stop or the commit of f03', after, '| after a commit of f01', later, '| lint', end)
            if group == 'pause': hook('user-prompt-submit', 'UserPromptSubmit', prompt='go'); time.sleep(1)
    except Exception as e: say('ORD', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-400:])
    finally:
        for x in ('go', 'end', 'goc'): (t.hold / x).write_text('')
        t.stop()
# ---------------------------------------------------------------- round five: news, stale findings and calls after refusals
def tool_names(o): return re.findall(r'src/([\w/.]+?)\.js', o)
class Agent:
    """One Claude Code session that calls a tool all the time and keeps all it was told about lint."""
    def __init__(s, t, cli, r, sid): s.t, s.cli, s.r, s.sid, s.told = t, cli, r, sid, []
    def hook(s, name, event, **extra):
        root = Path(s.cli[1]).parent.parent if s.cli[0] == 'sh' else None; cmd = ['node', str(root / f'dist/{name}.mjs')] if root else [*s.cli, 'hook', 'claude-code', name]
        q = sp.run(cmd, cwd=s.r, env={**s.t.env, **({'CLAUDE_PLUGIN_ROOT': str(root)} if root else {}), 'CLAUDE_CODE_SESSION_ATTENDED': '1', 'CLAUDE_PROJECT_DIR': str(s.r)}, input=json.dumps(dict(session_id=s.sid, transcript_path='/dev/null', cwd=str(s.r), permission_mode='default', hook_event_name=event, **extra)), capture_output=True, text=True, timeout=40)
        o = q.stdout.strip()
        for x in o.replace('\\n', '\n').split('\n'):
            if 'lint' in x.lower() and ('FAIL lint' in x or 'PASS lint' in x or 'findings' in x or 'finding' in x or 'unknown' in x): s.told.append((name, x.strip()[:260]))
        return o
    def open(s): s.hook('session-start', 'SessionStart', source='startup'); s.hook('user-prompt-submit', 'UserPromptSubmit', prompt='go')
    def poke(s): s.hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}])
    def poke2(s): return s.hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}])
    def stop(s): s.hook('stop', 'Stop', stop_hook_active=False)
    def named(s, f): return [(('FAIL' if 'FAIL lint' in x else 'PASS'), (re.findall(r'the bad [^)]*?(\w+\.\d+)', x) or [''])[0]) for _, x in s.told if f in x and ('FAIL lint' in x or 'PASS lint' in x)]
def chain(variant, cli, kind):
    """<group>:<seed>. Random edits, repairs, deletes, renames, ignores, other configs, kills and new sessions; the config is written again with the same bytes in a config or a lint call. At rest: right, nothing waits, every change of a file told once by name (or as one count after another config or a start)."""
    group, seed = kind.split(':'); g = random.Random(seed); more = dict(FINE)
    if group != 'edit': more['squeal.config.json'] = json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'checks': [{'name': 'style', 'lint': True, 'at': group}], 'complexity': {'enabled': False}, 'coverage': {'enabled': False}})
    t = Tree(f'{variant}-c-{group}-{seed}', cli, plugin=NEWS, more=more); r = t.root; c = r / 'generated/base.json'; n = 0; files = [f'src/f{i:02}.js' for i in range(6)]; tot = dict(rounds=0, right=0, calls=0, files=0, config=0, missing=0, repeat=0, stale=0, late=0, counts=0)
    a = Agent(t, cli, r, '11111111-2222-4333-8444-555555555555')
    def msg(p):
        q = r / p
        if not q.exists() or p in gone: return None
        return (re.findall(r'BAD (\w+\.\d+)', q.read_text()) or [''])[0]
    def config(): return 'other' if json.loads(c.read_bytes()) == json.loads(OTHERCFG) else 'base'
    def arm(which):
        for x in (('startedc', 'goc') if which == 'config' else ('started', 'go', 'ran', 'end')): (t.hold / x).unlink(missing_ok=True)
        (t.hold / ('armc' if which == 'config' else 'arm')).write_text('')
    def refuse_now(which, limit=2.5):
        # Held in the tool: the same bytes again, by a rename. False when no such call came.
        x, y = ('startedc', 'goc') if which == 'config' else ('started', 'go')
        try: wait(t.hold / x, limit)
        except TimeoutError: (t.hold / ('armc' if which == 'config' else 'arm')).unlink(missing_ok=True); (t.hold / y).write_text(''); (t.hold / 'end').write_text(''); return False
        time.sleep(.03); swap(c, c.read_bytes()); (t.hold / y).write_text(''); (t.hold / 'end').write_text(''); return True
    def look():
        o = run(r, t.env, *cli, 'lint', ok=False); return o
    gone = set()
    try:
        own_config(t); t.start(); time.sleep(3)
        for f in sorted(r.glob('src/**/*.js')): f.write_text(f.read_text() + '// v\n')
        t.git('add', '-A'); t.git('commit', '-qm', 'all'); say('CHAIN', variant, kind, 'start', t.settle(60), 'equal' if not t.compare(r) else 'differs'); a.open(); a.poke(); a.told.clear()
        for i in range(9):
            time.sleep(1.2); before = {f: msg(f) for f in files}; cfg = config(); log = []; mark = len(tries(t)); names = len(t.lints()); a.told.clear(); killed = False; stale = {}; which = g.choice(['config', 'config', 'lint', 'lint', 'none']); steps = g.choice([1, 2, 2, 3])
            for k in range(steps):
                op = g.choice(['bad', 'bad', 'repair', 'repair', 'bad', 'delete', 'rename', 'ignore', 'other', 'there-and-back', 'kill', 'session']); f = g.choice(files); q = r / f; n += 1
                if op == 'repair': f = next((x for x in files if msg(x)), f); q = r / f
                if op in ('delete', 'rename', 'ignore') and (sum((r / x).exists() for x in files) < 4 or not q.exists()): op = 'bad'
                if which != 'none': arm(which)
                if which == 'config': swap(c, c.read_bytes() if op not in ('other', 'there-and-back') else (BASECFG() if config() == 'other' else OTHERCFG))
                elif op in ('other', 'there-and-back'): swap(c, BASECFG() if config() == 'other' else OTHERCFG)
                a.hook('pre-tool-use', 'PreToolUse', tool_name='Edit', tool_input={'file_path': str(q)})
                if op in ('bad', 'other', 'there-and-back', 'session', 'kill'): q.write_text(f'export const a = {n}; // BAD {q.stem}.{n}\n' if op in ('bad', 'session', 'kill') else f'export const a = {n};\n'); gone.discard(f)
                if op == 'repair': q.write_text(f'export const a = {n};\n')
                if op == 'delete': q.unlink()
                if op == 'rename': q.rename(q.with_name(f'r{n:03}.js')); files.append(f'src/r{n:03}.js'); before[f'src/r{n:03}.js'] = None
                if op == 'ignore': (r / '.gitignore').write_text((r / '.gitignore').read_text() + f'{f}\n'); t.git('rm', '-q', '--cached', f, ok=False); gone.add(f)
                hit = refuse_now(which) if which != 'none' else None; log.append(f'{op} {q.stem}{"" if hit is None else "*" if hit else "-"}')
                if op == 'there-and-back': time.sleep(g.choice([0, .3])); swap(c, BASECFG() if cfg == 'base' else OTHERCFG)
                if op == 'kill': t.kill(); t.start(); killed = True
                if op == 'session': b = Agent(t, cli, r, f'22222222-2222-4333-8444-{n:012}'); b.open()
                a.poke(); time.sleep(g.choice([0, .2, .7, 1.3]))
            began = now(); rest = {f: msg(f) for f in files}; cfg2 = config()
            if group != 'edit': a.poke(); a.stop(); t.git('add', '-A'); t.git('commit', '-qm', f'c{i}', ok=False)
            ok = False; waits = None
            while now() - began < 40:
                o = look(); at = now()
                shown = {m for m in re.findall(r'the bad [^\n]*?(\w+\.\d+)', o)}; wrong = shown - {m for m in rest.values() if m}
                for m in wrong: stale.setdefault(m, at)
                for m in list(stale):
                    if m not in wrong and now() - stale[m] < 1.5: stale.pop(m)
                d = t.compare(r) if 'pending' not in o and 'unknown' not in o and 'Linting' not in o else 'waits'
                a.poke()
                if not d: ok = True; waits = round(at - began, 1); break
                time.sleep(.3)
            bad_stale = {m: round(now() - x, 1) for m, x in stale.items() if now() - x >= 1.5}
            for _ in range(4): a.poke(); time.sleep(.3)
            a.stop(); time.sleep(.4); a.hook('user-prompt-submit', 'UserPromptSubmit', prompt='go'); a.poke(); a.stop(); a.hook('user-prompt-submit', 'UserPromptSubmit', prompt='go')
            count = any(re.search(r'files? with findings', x) for _, x in a.told); miss = []; twice = []
            for f in files:
                tell = a.named(f)
                if any(tell[j] == tell[j - 1] for j in range(1, len(tell))): twice.append((f[4:-3], tell))
                last = tell[-1] if tell else None
                if rest[f] is None or f in gone: 
                    if last and last[0] == 'FAIL' and last[1]: miss.append((f[4:-3], 'gone but told', last))
                    continue
                want = ('FAIL', rest[f]) if rest[f] else ('PASS', '')
                if rest[f] != before.get(f) and not (before.get(f) is None and not rest[f]):
                    if last is None or last[0] != want[0] or (want[1] and last[1] != want[1]): miss.append((f[4:-3], before.get(f), 'to', rest[f], 'told', tell))
                elif last and (last[0] != want[0] or want[1] and last[1] and last[1] != want[1]): miss.append((f[4:-3], 'same', rest[f], 'told', tell))
            calls = tries(t)[mark:]; tot['rounds'] += 1; tot['right'] += ok; tot['calls'] += sum(k == 'lint' for _, k in calls); tot['config'] += sum(k == 'config' for _, k in calls); tot['files'] += sum(len(x) for x in t.lints()[names:]); tot['repeat'] += bool(twice); tot['stale'] += bool(bad_stale); tot['late'] = max(tot['late'], waits or 99); excused = killed or cfg != cfg2 or any('back' in x or 'other' in x for x in log)
            tot['missing'] += bool(miss) and not excused; tot['counts'] += count
            if not ok or twice or bad_stale or miss: say('CHAIN', variant, kind, i, which, log, 'right' if ok else 'NOT-RIGHT ' + str(brief(t.compare(r)) if d else d)[:400] + ' | ' + look()[-300:].replace('\n', ' / '), 'after', waits, '| missing' + (' (a count is due)' if excused else ''), miss, '| twice', twice, '| stale', bad_stale, '| told', [x[-170:] for _, x in a.told][:7])
            else: say('CHAIN', variant, kind, i, which, log, 'right after', waits, 'told', [(f[4:-3], a.named(f)) for f in files if a.named(f)], 'count' if count else '')
            if not ok: swap(c, BASECFG()); t.settle(20)
        # Planted: a file changes and no hook is asked. The check of the news must miss it.
        rest = len(tries(t)); time.sleep(6); say('CHAINS', variant, kind, tot, 'calls while at rest', len(tries(t)) - rest)
    except Exception as e: say('CHAINS', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-500:])
    finally:
        for x in ('go', 'end', 'goc'): (t.hold / x).write_text('')
        t.stop()
def planted(variant, cli, kind):
    """The ledger must find a missing and a repeated piece of news, and `look` an old finding."""
    t = Tree(f'{variant}-p', cli, plugin=NEWS, more=FINE); a = Agent(t, cli, t.root, 'x'); a.told = [('h', 'FAIL lint: src/f01.js (oxlint): 1 finding, +1 local(d) (the bad export const a = 1; // BAD f01.1)'), ('h', 'FAIL lint: src/f01.js (oxlint): 1 finding, +1 local(d) (the bad export const a = 1; // BAD f01.1)')]
    say('PLANTED', variant, 'twice is seen', a.named('src/f01.js')[0] == a.named('src/f01.js')[1], 'another file has none', a.named('src/f02.js') == [])
def killall(t):
    for q in Path('/proc').glob('[0-9]*'):
        with contextlib.suppress(OSError):
            if q.name != str(os.getpid()) and f'PROBE_TREE={t.name}\0'.encode() in (q / 'environ').read_bytes(): os.kill(int(q.name), signal.SIGKILL)
def versions(variant, cli, kind):
    """The head marks its cursor and is killed. Each version then reads that store: head > beta.260 > stable > head. `kind`: the group, and whether the old config is back."""
    group, back = kind.split('-'); by = dict(variants); more = dict(FINE)
    if group != 'edit': more['squeal.config.json'] = json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'checks': [{'name': 'style', 'lint': True, 'at': group}], 'complexity': {'enabled': False}, 'coverage': {'enabled': False}})
    t = Tree(f'v-{kind}', by['now'], plugin=NEWS, more=more); r = t.root; c = r / 'generated/base.json'
    def meta(): return [v[:150] for v, in t.query("select value from meta where key like 'lint-cursor%'")]
    def commit(m):
        if group == 'commit': t.git('add', '-A'); t.git('commit', '-qm', m, ok=False)
    def good(limit=45):
        b = now()
        while now() - b < limit:
            if not t.compare(r) and all(v[0] in ('pass', 'fail') and not v[2] for x in t.states().values() for v in x.values()): return round(now() - b, 1)
            time.sleep(.2)
        return None
    try:
        own_config(t); t.start(); time.sleep(3)
        for f in sorted(r.glob('src/**/*.js')): f.write_text(f.read_text() + '// v\n')
        t.git('add', '-A'); t.git('commit', '-qm', 'all'); t.settle(60); (r / 'src/f04.js').write_text('export const a = 4; // BAD f04.1\n'); commit('f04'); say('STORE', kind, 'start', good())
        for i, v in enumerate(['prev', 'stable', 'now', 'stable', 'prev', 'now']):
            t.cli = by['now']; t.start(); good(20); time.sleep(1); base = c.read_bytes(); f = r / 'src/f03.js'
            for x in ('startedc', 'goc'): (t.hold / x).unlink(missing_ok=True)
            (t.hold / 'armc').write_text(''); swap(c, BASECFG() if json.loads(base) == json.loads(OTHERCFG) else OTHERCFG); f.write_text(f'export const a = {i}; // {"BAD f03." + str(i) if i % 2 == 0 else "good"}\n')
            try: wait(t.hold / 'startedc', 10)
            except TimeoutError: say('STORE', kind, i, v, 'no config call')
            time.sleep(.03); swap(c, c.read_bytes()); (t.hold / 'goc').write_text(''); b = now()
            while now() - b < .9 and not any('refused' in m for m in meta()): time.sleep(.01)
            killall(t); marked = meta(); held = [x[0] for w in t.states().values() for x in w.values()]
            if back == 'back': swap(c, base)
            t.cli = by[v]; n = len(tries(t)); t.start(); a = Agent(t, t.cli, r, f'33333333-2222-4333-8444-{i:012}'); a.open(); b = now(); shown = []
            while now() - b < 8:
                o = run(r, t.env, *t.cli, 'lint', ok=False); x = (round(now() - b, 1), sorted(set(re.findall(r'the bad [^\n]*?(\w+\.\d+)', o))), re.findall(r'\d+ (?:pending|unknown)', o)); a.poke()
                if not shown or shown[-1][1:] != x[1:]: shown.append(x)
                time.sleep(.3)
            ver = run(r, t.env, *t.cli, '--version', ok=False).strip()[:30]; early = good(3); a.stop(); commit(f'c{i}'); late = good(40); a.poke(); told0 = [x[-170:] for _, x in a.told]; a.told.clear(); n2 = len(tries(t)); time.sleep(5); idle = len(tries(t)) - n2, t.query("select value from meta where key like 'lint-quiet%'"); e = r / 'src/f01.js'; e.write_text(f'export const a = {i}; // BAD f01.{i}\n'); commit(f'e{i}'); b = now()
            while now() - b < 6: a.poke(); time.sleep(.3)
            say('STORE', kind, i, 'read by', v, ver, '| marked', marked, 'rows', {x: held.count(x) for x in set(held)}, '| right in the turn', early, 'after Stop or commit', late, '| shown', shown, '| told', told0, '| calls in 5 s of rest, quiet list', idle, '| then an edit of f01', good(20), [x[-150:] for _, x in a.told], '| cursor', meta(), '| calls', [k for _, k in tries(t)[n:]], '| wants', {q.stem: (re.findall(r'BAD (\S+)', q.read_text()) or [''])[0] for q in (f, e, r / 'src/f04.js')})
            run(r, t.env, *t.cli, 'stop', ok=False); killall(t)
    except Exception as e: say('STORE', kind, 'ERROR', repr(e), traceback.format_exc()[-500:])
    finally:
        for x in ('go', 'end', 'goc'): (t.hold / x).write_text('')
        t.stop(); killall(t)
def both(variant, cli, group):
    """ESLint beside oxlint. ESLint's config imports a git-ignored module, oxlint's extends a git-ignored file. Both are written again with the same bytes for a while after an edit."""
    cfg = {'lint': {'enabled': True, 'tools': ['eslint', 'oxlint'], 'include': ['src/**/*.js']}, 'complexity': {'enabled': False}, 'coverage': {'enabled': False}}
    if group != 'edit': cfg['checks'] = [{'name': 'style', 'lint': True, 'at': group}]
    more = {**FINE, 'squeal.config.json': json.dumps(cfg), 'eslint.config.mjs': "import { rules } from './generated/rules.mjs';\nexport default [{ files: ['src/**/*.js'], rules }];\n"}
    t = Tree(f'{variant}-e-{group}', cli, plugin=NEWS, more=more); r = t.root; (r / 'generated').mkdir(exist_ok=True); m = r / 'generated/rules.mjs'; c = r / 'generated/base.json'; m.write_text("export const rules = { 'no-var': 'error' };\n"); a = Agent(t, cli, r, '11111111-2222-4333-8444-555555555555')
    def state(): return {(tool, p): (o, st, b, len(json.loads(f)) if f else None) for tool, p, o, st, b, f in t.query('select c.tool, c.path, s.outcome, s.stale, s.judged_blob, r.findings from states s join checks c on c.id=s.check_id left join results r on r.check_id=s.check_id and r.key=s.judged_key')}
    def wrong():
        st, d = state(), t.disk(r); w = []
        for p, b in d.items():
            x = (r / p).read_text(); ox = ('BAD' in x) + ('{}' in x and json.loads(c.read_text())['rules']['no-empty'] == 'error'); es = x.count('var ')
            for tool, want in (('oxlint', ox), ('eslint', es)):
                v = st.get((tool, p))
                if not v or v[0] not in ('pass', 'fail') or v[1] or v[2] != b or v[3] != want: w.append((tool, p, v and (v[0], v[1], v[3]), want))
        return w
    def rest(limit):
        b = now()
        while now() - b < limit:
            if not wrong(): return round(now() - b, 1)
            time.sleep(.3)
    try:
        own_config(t); t.start(); time.sleep(3)
        for f in sorted(r.glob('src/**/*.js')): f.write_text(f.read_text() + '// v\n')
        t.git('add', '-A'); t.git('commit', '-qm', 'all'); say('BOTH', variant, group, 'start', rest(60), wrong()[:3]); a.open(); a.poke()
        for i, (o3, e4, T) in enumerate(((1, 1, 1.5), (0, 0, 1.5), (1, 0, 3), (0, 1, 3), (1, 1, 0), (0, 0, 0))):
            time.sleep(1.2); a.told.clear(); last = (t.query('select max(id) from transitions') or [[0]])[0][0] or 0; (r / 'src/f03.js').write_text(f'export const a = {i};{" // BAD f03." + str(i) if o3 else ""}\n'); (r / 'src/f04.js').write_text(f'{"var" if e4 else "let"} b = {i}; export {{ b }};\n'); b = now()
            while now() - b < T: swap(m, m.read_bytes()); swap(c, c.read_bytes()); time.sleep(.1)
            b = now(); first = rest(12) if group == 'edit' else None
            while now() - b < 3: a.poke(); time.sleep(.3)
            keep = len(wrong()); a.stop()
            if group in ('commit',): t.git('add', '-A'); t.git('commit', '-qm', f'c{i}')
            late = rest(45); a.poke(); time.sleep(.5); a.poke(); a.stop(); a.hook('user-prompt-submit', 'UserPromptSubmit', prompt='go')
            say('BOTH', variant, group, i, f'f03 oxlint {"fail" if o3 else "pass"}, f04 eslint {"fail" if e4 else "pass"}, written for {T} s | right', first, '| before Stop or commit', keep, 'not right | then right after', late, wrong()[:4], '| told', [x[-190:] for _, x in a.told], '| transitions', t.query('select c.tool, c.path, t.kind from transitions t join checks c on c.id=t.check_id where t.id>?', last))
    except Exception as e: say('BOTH', variant, group, 'ERROR', repr(e), traceback.format_exc()[-500:])
    finally: t.stop()
def register(variant, cli, kind):
    """A session opens at one moment. Is the number of files with findings it is told the real one, and does it hear the rest later? Fresh oxlint is the judge."""
    how, _, group = kind.partition('+'); more = {**FINE, 'src/f04.js': 'export const a = 4; // BAD f04.0\n', 'src/f01.js': 'export const a = 1; // BAD f01.0\n'}
    if group: more['squeal.config.json'] = json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'checks': [{'name': 'style', 'lint': True, 'at': group}], 'complexity': {'enabled': False}, 'coverage': {'enabled': False}})
    t = Tree(f'{variant}-r-{kind}', cli, plugin=NEWS, more=more); r = t.root; c = r / 'generated/base.json'; f = r / 'src/f03.js'; halt = threading.Event(); w = None
    def rows(): x = [v[0] for q in t.states().values() for v in q.values()]; return {k: x.count(k) for k in sorted(set(x))}
    def meta(): return [(k[5:12], v[:110]) for k, v in t.query("select key, value from meta where key like 'lint-cursor%' or key like 'lint-quiet%' or key like 'lint-failed%'")]
    def truth(): return sorted(k[4:-3] for k, m in t.fresh(r).items() if m)
    def words(o): return [x.strip()[:230] for x in o.replace('\\n', '\n').split('\n') if 'lint' in x.lower()]
    try:
        own_config(t); t.start(); time.sleep(3)
        for q in sorted(r.glob('src/**/*.js')): q.write_text(q.read_text().rstrip('\n') + ' // v\n')
        t.git('add', '-A'); t.git('commit', '-qm', 'all'); say('REG', variant, kind, 'start', t.settle(60), rows(), truth())
        for i in range(3):
            time.sleep(1.5); other = json.loads(c.read_bytes()) == json.loads(BASECFG()); b0 = now(); base = c.read_bytes()
            for x in ('startedc', 'goc'): (t.hold / x).unlink(missing_ok=True)
            bad = f'export const a = {i}; // BAD f03.{i}\n' if i % 2 == 0 else f'export const a = {i};\n'
            if how != 'rest' and how != 'writer': (t.hold / 'armc').write_text('')
            if how != 'rest': swap(c, OTHERCFG if other else BASECFG())
            f.write_text(bad)
            if how == 'rest': t.settle(20)
            elif how == 'writer':
                halt.clear()
                def writer():
                    while not halt.is_set(): swap(c, c.read_bytes()); halt.wait(.1)
                w = threading.Thread(target=writer); w.start(); time.sleep(5)
            else:
                wait(t.hold / 'startedc', 12); time.sleep(.05)
                if how.startswith('refused'):
                    swap(c, c.read_bytes()); (t.hold / 'goc').write_text(''); b = now()
                    while now() - b < .8 and not any('refused' in v for _, v in meta()) and 'unknown' not in rows(): time.sleep(.01)
                if how.endswith('kill'): killall(t); (t.hold / 'goc').write_text(''); swap(c, base) if 'back' in how else None; t.start()
            at = rows(), meta(); a = Agent(t, cli, r, f'44444444-2222-4333-8444-{i:012}')
            first = words(a.hook('session-start', 'SessionStart', source='startup')); after = rows(); swap(c, base) if how == 'refused-back' else None; first2 = words(a.hook('user-prompt-submit', 'UserPromptSubmit', prompt='go'))
            if how == 'held': (t.hold / 'goc').write_text('')
            if how == 'writer': time.sleep(3); halt.set(); w.join()
            later = []; b = now()
            while now() - b < 12: later += [(round(now() - b, 1), x) for x in words(a.poke2())]; time.sleep(.3)
            o = a.hook('stop', 'Stop', stop_hook_active=False); later += [('stop', x) for x in words(o)]; time.sleep(1); later += [('last', x) for x in words(a.poke2())]; real = truth()
            told = [int(n) for x in first + first2 for n in re.findall(r'(\d+) files? with findings', x)]; fixed = any('files with findings' in x or 'file with findings' in x for _, x in later); names = sorted({n for _, x in later for n in re.findall(r'(?:FAIL|PASS) lint: src/(\w+)', x)})
            say('REG', variant, kind, i, 'at the open', at[0], at[1], '| after the hook', after, '| SessionStart', first, '| UserPromptSubmit', first2, '| later', later, '| real', real, '| told number', told, 'real number', len(real), '| a later count', fixed, '| later names', names, '| states now', rows(), '| VERDICT', 'ok' if not told or fixed or not set(real) - set(names) or told[-1] >= len(set(real) - set(names)) else 'LEFT WITH A WRONG NUMBER')
            t.settle(40)
    except Exception as e: say('REG', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-500:])
    finally:
        halt.set(); (t.hold / 'goc').write_text(''); t.stop(); killall(t)
def readers(variant, cli, kind):
    """The config call is refused three times, so the pause is 4 s. All who read the store then, at once. `kind`: the group, and whether the old config is back."""
    group, back = kind.split('-'); more = {**FINE, 'src/f04.js': 'export const a = 4; // BAD f04.0\n', 'src/f01.js': 'export const a = 1; // BAD f01.0\n'}
    if group != 'edit': more['squeal.config.json'] = json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'checks': [{'name': 'style', 'lint': True, 'at': group}], 'complexity': {'enabled': False}, 'coverage': {'enabled': False}})
    t = Tree(f'{variant}-q-{kind}', cli, plugin=NEWS, more=more); r = t.root; c = r / 'generated/base.json'; f = r / 'src/f03.js'
    def rows(): x = [v[0] for q in t.states().values() for v in q.values()]; return {k: x.count(k) for k in sorted(set(x))}
    def marked(): return any('refused' in v for v, in t.query("select value from meta where key like 'lint-cursor%'"))
    def words(o): return [x.strip()[:200] for x in o.replace('\\n', '\n').split('\n') if 'lint' in x.lower()][:6]
    try:
        own_config(t); t.start(); time.sleep(3)
        for q in sorted(r.glob('src/**/*.js')): q.write_text(q.read_text().rstrip('\n') + ' // v\n')
        t.git('add', '-A'); t.git('commit', '-qm', 'all'); say('READ', variant, kind, 'start', t.settle(60), rows())
        old = Agent(t, cli, r, '55555555-2222-4333-8444-000000000000'); say('READ', variant, kind, 'the running session', words(old.hook('session-start', 'SessionStart', source='startup'))); old.hook('user-prompt-submit', 'UserPromptSubmit', prompt='go'); old.poke()
        stopper = Agent(t, cli, r, '55555555-2222-4333-8444-000000000001'); stopper.open(); stopper.poke(); time.sleep(1); base = c.read_bytes()
        for x in ('startedc', 'goc'): (t.hold / x).unlink(missing_ok=True)
        (t.hold / 'armc').write_text(''); swap(c, OTHERCFG); f.write_text('export const a = 3; // BAD f03.0\n')
        for n in range(3):
            wait(t.hold / 'startedc', 15); time.sleep(.05); swap(c, c.read_bytes())
            if n < 2: (t.hold / 'startedc').unlink(); (t.hold / 'goc').write_text(''); time.sleep(.1); (t.hold / 'goc').unlink(); (t.hold / 'armc').write_text('')
            else: (t.hold / 'goc').write_text('')
        b = now()
        while now() - b < 1 and not marked(): time.sleep(.01)
        time.sleep(.3); before = marked(), rows(); new = Agent(t, cli, r, '55555555-2222-4333-8444-000000000002'); got = {}
        def do(name, act):
            a = now(); o = act(); got[name] = (round(now() - a, 2), 'in the pause' if marked() else 'after it', o)
        jobs = dict(session=lambda: words(new.hook('session-start', 'SessionStart', source='startup')), status=lambda: words(run(r, t.env, *cli, 'status', ok=False)), lint=lambda: run(r, t.env, *cli, 'lint', ok=False).split('\n')[:4],
            wait=lambda: words(run(r, t.env, *cli, 'status', '--wait', '20000', 'src/f00.js', 'src/f03.js', ok=False)), tool=lambda: words(old.poke2()), stop=lambda: words(stopper.hook('stop', 'Stop', stop_hook_active=False)))
        ts = [threading.Thread(target=do, args=x) for x in jobs.items()]; [x.start() for x in ts]; b = now()
        while now() - b < 2.5 and any(x.is_alive() for k, x in zip(jobs, ts) if k != 'wait'): time.sleep(.02)
        inside = marked(), rows()
        if back == 'back': swap(c, base)
        [x.join(60) for x in ts]
        if group == 'commit': t.git('add', '-A'); t.git('commit', '-qm', 'f03')
        for k in jobs: say('READ', variant, kind, k, got.get(k, 'NO ANSWER'))
        later = {'new': [], 'running': []}; b = now()
        while now() - b < 12: later['new'] += words(new.poke2()); later['running'] += words(old.poke2()); time.sleep(.3)
        later['new'] += words(new.hook('stop', 'Stop', stop_hook_active=False)); real = sorted(k[4:-3] for k, m in t.fresh(r).items() if m); told = got['session'][2]
        count = sum(f'{len(real)} files with findings' in x for x in later['new']); named = sum('FAIL lint: src/f03' in x for x in later['running'])
        ok = before[0] and before[1] == {'pending': 8} and any('linting, 0 of 8' in x for x in told) and count == 1 and got['wait'][0] < 20 and got['stop'][0] < 20 and named + sum('files with findings' in x for x in later['running']) == 1 and rows().get('pending', 0) == 0
        say('READ', variant, kind, 'before', before, 'after the readers', inside, '| later', later, '| real', real, '| states', rows(), '| VERDICT', 'ok' if ok else 'WRONG')
    except Exception as e: say('READ', variant, kind, 'ERROR', repr(e), traceback.format_exc()[-500:])
    finally: (t.hold / 'goc').write_text(''); t.stop(); killall(t)
deps = work / 'deps'; deps.mkdir(parents=True)
(deps / 'package.json').write_text(json.dumps(dict(name='d', private=True, devDependencies={'vitest': '5.0.3', 'vite': '8.4.0', 'oxlint': '1.90.0', **({'eslint': '10.13.0'} if mode == 'both' else {})})))
run(deps, dict(os.environ), 'npm', 'install', '--silent', '--no-audit', '--no-fund', timeout=200)
if mode == 'cases': todo = [lambda v=v, c=c, k=k: case(v, c, k) for k in (os.environ['KINDS'].split(',') if os.environ.get('KINDS') else CASES) for v, c in variants]
if mode == 'random': todo = [lambda v=v, c=c, s=s: series(v, c, s, int(os.environ.get('ROUNDS', 7))) for s in os.environ['SEEDS'].split(',') for v, c in variants]
if mode == 'taken': todo = [lambda v=v, c=c, k=k, n=n: taken(v, c, k, n) for k, n in (('hang7', 6), ('hang14', 5), ('throw', 8), ('exit', 8), ('hangkill', 8), ('killflash', 25), ('busyflash', 40)) for v, c in variants]
if mode == 'lost': todo = [lambda v=v, c=c, s=s: lost(v, c, s) for s in map(int, os.environ['SEEDS'].split(',')) for v, c in variants]
if mode == 'two': todo = [lambda v=v, c=c, g=g, k=k: g(v, c, k) for g, k in ((grow, 'ignored@0.1'), (grow, 'ignored@3'), (grow, 'tracked@3'), (grow, 'tracked@0.1'), (grow, 'ignored@1'), (grow, 'ignored@0.5'), (news, 'none'), (news, 'ignored'), (news, 'tracked')) if not os.environ.get('KINDS') or k in os.environ['KINDS'].split(',') for v, c in variants]
if mode == 'storm': todo = [lambda v=v, c=c, s=s: storm(v, c, s) for s in os.environ['SEEDS'].split(',') for v, c in variants]
if mode == 'three': todo = [lambda v=v, c=c, g=g, k=k: g(v, c, k) for g, k in ((shown, 'edit'), (shown, 'edit-fast'), (shown, 'other'), (shown, 'other-fast'), (shown, 'root-fast'), (backlog, 'refused'), (backlog, 'plain')) for v, c in variants] + [lambda k=k: news(*variants[0], k) for k in ('none', 'ignored', 'tracked')]
if mode == 'unkeyed': todo = [lambda v=v, c=c, k=k: unkeyed(v, c, k) for k in ('other@once', 'other@0.02', 'other@0.020', 'same@0.02', 'other@0.1', 'other@0.5') for v, c in variants]
if mode == 'paused': todo = [lambda v=v, c=c, s=s: paused(v, c, s) for s in ('1', '2') for v, c in variants]
if mode == 'late': todo = [lambda v=v, c=c, k=k: late(v, c, k) for k in ('20#1', '20#2', '20#3', '5#1', '12#1') for v, c in variants]
if mode == 'turn': todo = [lambda v=v, c=c, k=k: turn(v, c, k) for k in ('edit', 'edit-stop', 'edit-kill', 'edit-two', 'back', 'back-commit', 'back-pause', 'edit-commit', 'other', 'other-commit', 'other-kill') for v, c in variants]
if mode == 'stuck': todo = [lambda v=v, c=c, k=k: stuck(v, c, k) for k in ('commit-edit', 'commit-only', 'pause-edit', 'edit-edit') for v, c in variants]
if mode == 'left': todo = [lambda v=v, c=c, k=k: lost_release(v, c, k) for k in ('commit-quiet', 'commit-turn', 'pause-turn') for v, c in variants]
if mode == 'ordinary': todo = [lambda v=v, c=c, k=k: ordinary(v, c, k) for k in ('package-kill', 'package', 'cached') for v, c in variants]
if mode == 'chain': todo = [lambda v=variants[0]: planted(*v, '')] + [lambda v=v, c=c, k=k: chain(v, c, k) for k in os.environ['SEEDS'].split(',') for v, c in variants]
if mode == 'versions': todo = [lambda k=k: versions(*variants[0], k) for k in ('edit-back', 'edit-stays', 'pause-back', 'commit-back')]
if mode == 'both': todo = [lambda v=v, c=c, k=k: both(v, c, k) for k in ('edit', 'pause', 'commit', 'stop') for v, c in variants]
if mode == 'register': todo = [lambda v=v, c=c, k=k: register(v, c, k) for k in os.environ['KINDS'].split(',') for v, c in variants]
if mode == 'readers': todo = [lambda v=v, c=c, k=k: readers(v, c, k) for k in ('edit-stays', 'edit-back', 'commit-stays', 'commit-back') for v, c in variants if v != 'stable']
if mode == 'memory': todo = [lambda v=v, c=c: memory(v, c) for v, c in variants]
def worker():
    while True:
        with out:
            if not todo: return
            f = todo.pop(0)
        f()
ts = [threading.Thread(target=worker) for _ in range(int(os.environ.get('THREADS', 4)))]
[x.start() for x in ts]; [x.join() for x in ts]; say('END')

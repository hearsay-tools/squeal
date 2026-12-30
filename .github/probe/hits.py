"""Does an import's result reach each worktree without an edit, and when? base and head side by side."""
import sys, statistics, random, threading
from world import *
N = 14; CAP = 25
CONFIG = {"nodeTest": [{"name": "app", "include": ["**/*.test.mjs"]}], "coverage": {"enabled": False}, "baseline": {"onStart": "lookup-only"}, "shared": {"ref": "refs/squeal", "lookAgain": {"everySeconds": 1, "forSeconds": 600}}}
HEAD = "import {test} from 'node:test'; import fs from 'node:fs'; import {setTimeout as wait} from 'node:timers/promises';\n"
VIT = P(os.environ['TREE'])/'node_modules/vitest'; V = False
def mods(t):
    (t/'node_modules').mkdir()
    if V: (t/'node_modules/vitest').symlink_to(VIT.resolve())
def body(i, kind):
    s = HEAD + f"test('one {i}',()=>{{}});\n"
    if kind == 'reads': s += "test('reads',()=>{ " + ("fs.readFileSync(new URL('./data.json',import.meta.url)); fs.existsSync(new URL('./maybe.json',import.meta.url));" if V else "process.getBuiltinModule('node:module').createRequire(import.meta.url)('./'+['data','json'].join('.'));") + " });\n"
    if kind == 'red': s += "test('red',()=>{ if(fs.existsSync(process.env.HOME+'/red')) throw Error('red'); });\n"
    if kind == 'slow': s += "test('slow',async()=>{ await wait(1500); });\n"
    return s.replace("{test} from 'node:test'", "{test} from 'vitest'") if V else s
def donor(w, kind):
    r = w.base/'d'; r.mkdir(); w.git(r, 'init', '-qb', 'main')
    (r/'squeal.config.json').write_text(json.dumps({k: v for k, v in CONFIG.items() if not V or k != 'nodeTest'}))
    if V: (r/'vitest.config.mjs').write_text('export default {test:{include:["*.test.mjs"]}};\n')
    (r/'.gitignore').write_text('node_modules/\n'); (r/'data.json').write_text('{}'); (r/'package.json').write_text('{"type":"module"}')
    for i in range(N): (r/f'f{i:02}.test.mjs').write_text(body(i, kind if i % 3 == 0 else ''))
    w.git(r, 'add', '.'); w.git(r, 'commit', '-qm', 'one')
    if kind == 'new': (r/'new.test.mjs').write_text(body(99, 'reads')); w.git(r, 'add', '.'); w.git(r, 'commit', '-qm', 'two')
    mods(r)
    remote = w.base/'r.git'; w.git(w.base, 'clone', '-q', '--bare', r, remote); w.git(r, 'remote', 'add', 'origin', remote); w.git(r, 'fetch', '-q', 'origin'); w.git(r, 'remote', 'set-head', 'origin', '--auto')
    return r, remote
def record(w, r, name, only=None):
    w.run(r, 'start'); w.run(r, 'run', *(only or ['--all']), '--wait'); w.run(r, 'stop'); out = w.base/name; w.run(r, 'export', '--out', out); return out
def clone(w, remote):
    a = w.base/'a'; w.git(w.base, 'clone', '-q', remote, a); mods(a); return a
def peer(w, a, name, at='HEAD'):
    b = w.base/name; w.git(a, 'worktree', 'add', '-qb', name, b, at); mods(b); return b
def ready(w, a, trees):
    end = time.monotonic() + 30
    want = {str(t): len(list(t.glob('*.test.mjs'))) for t in trees}
    while time.monotonic() < end:
        have = dict(w.q(a, "SELECT w.root,count(k.key) FROM test_file_keys k JOIN worktrees w ON w.id=k.worktree_id GROUP BY 1"))
        if all(have.get(t, 0) >= n for t, n in want.items()): time.sleep(.7); return
        time.sleep(.05)
    raise Exception(('not ready', have, want))
def watch(w, a, want, t0, cap=CAP, exact=None):
    """Seconds until each tree has all its files current; None when it never does."""
    took = {}
    while time.monotonic() - t0 < cap and len(took) < len(want):
        for t, files in want.items():
            if t in took: continue
            c = w.current(a, t)
            if all(f in c for f in files): took[t] = round(time.monotonic() - t0, 2)
        time.sleep(.03)
    return [took.get(t) for t in want]
def files(t, without=()): return sorted(p.name for p in t.glob('*.test.mjs') if p.name not in without)
def keys(w, a): return dict(((r, p), k) for r, p, k in w.q(a, "SELECT w.root,k.path,k.key FROM test_file_keys k JOIN worktrees w ON w.id=k.worktree_id"))
def scenario(kind, label, n):
    global V
    V = kind.startswith('v'); full = kind; kind = kind[1:] if V else kind
    w = World(label, f'{kind}{n}{label[0]}'); trees = []
    try:
        d, remote = donor(w, {'cli': 'reads', 'stablecli': 'reads', 'late': 'reads', 'edited': 'reads', 'redpeer': 'red', 'redrace': 'red', 'race': 'slow', 'wait': 'slow', 'waitrace': 'slow'}.get(kind, kind))
        out = record(w, d, 'x.gz'); a = clone(w, remote); trees = [a]
        extra = {}
        if kind == 'late':  # results of the parent first, then of the commit
            w.run(d, 'ci', 'publish', out)
            for i in (0, 1, 5): p = d/f'f{i:02}.test.mjs'; p.write_text(p.read_text() + '// two\n')
            (d/'data.json').write_text('{"two":2}'); w.git(d, 'commit', '-qam', 'two'); w.git(d, 'push', '-q', 'origin', 'main'); w.git(a, 'pull', '-q')
        b = peer(w, a, 'b', 'HEAD~1' if kind == 'new' else 'HEAD'); trees.append(b)
        c = peer(w, a, 'c'); trees.append(c)
        for i in range(0, N, 2): p = c/f'f{i:02}.test.mjs'; p.write_text(p.read_text() + '// other\n')
        w.git(c, 'commit', '-qam', 'other')
        if kind == 'new': shutil.copy(d/'new.test.mjs', b/'new.test.mjs')   # untracked, CI knows it, this store does not
        if kind == 'edited': (b/'data.json').write_text('{"b":1}')            # only what an observation reads differs
        red = kind in ('redpeer', 'redrace')
        if red: (w.home/'red').touch()
        for t in trees: w.run(t, 'start')
        ready(w, a, trees)
        without = {a: [], b: [], c: [f'f{i:02}.test.mjs' for i in range(0, N, 2)]}
        if kind == 'edited': without[b] = [f'f{i:02}.test.mjs' for i in range(0, N, 3)]
        want = {t: files(t, without[t]) for t in trees}
        if kind == 'late':
            t0 = time.monotonic(); first = watch(w, a, {t: [f for f in want[t] if f in ('f03.test.mjs', 'f07.test.mjs', 'f13.test.mjs')][-2 if t != c else -3:] for t in trees}, t0, 12); extra['parent'] = first
            out = record(w, d, 'y.gz')
        if kind == 'redpeer': extra['peer'] = w.run(b, 'run', 'tests', 'f00.test.mjs', 'f03.test.mjs', '--wait', ok=False).returncode
        proc = []; before = keys(w, a)
        if kind in ('wait', 'waitrace'):
            proc.append(w.popen(a, 'status', '--wait', '40000', 'f00.test.mjs', 'f03.test.mjs', '--json')); time.sleep(.3 if kind == 'waitrace' else .02)
        if kind == 'race': proc.append(w.popen(b, 'run', '--all', '--wait'))
        if kind == 'redrace': proc.append(w.popen(b, 'run', 'tests', 'f00.test.mjs', 'f03.test.mjs', '--wait'))
        t0 = time.monotonic()
        if kind == 'cli': w.run(a, 'import', out)
        elif kind == 'stablecli': w.run(a, 'import', out, label='stable')
        else: w.run(d, 'ci', 'publish', out)
        done = []
        for p in proc: threading.Thread(target=lambda p=p: (p.wait(), done.append(round(time.monotonic() - t0, 2))), daemon=True).start()
        took = watch(w, a, want, t0)
        for p in proc: p.wait(60)
        if proc: time.sleep(.1); extra['session'] = done
        time.sleep(1.2)
        if proc: extra['codes'] = [p.returncode for p in proc]
        after = keys(w, a); extra['rekeyed'] = {t.name: sum(before.get(k) != v for k, v in after.items() if k[0] == str(t)) for t in trees}
        final = {t.name: {f: ''.join(sorted(o[0] for o in v)) for f, v in sorted(w.current(a, t).items())} for t in trees}
        reds = {t: sorted(f[:3] for f, o in v.items() if 'f' in o) for t, v in final.items()}
        wrong = [f for f in without[b] if kind == 'edited' and f in final['b']]
        if wrong: print('WRONG', full, label, n, wrong, flush=True)
        runs = w.q(a, 'SELECT count(*) FROM runs')[0][0]
        print('CASE', full, label, n, 'took', took, 'current', {t: len(v) for t, v in final.items()}, 'red', reds, 'runs', runs, extra, flush=True)
        return took, {t: len(v) for t, v in final.items()}, reds, extra
    except Exception as e:
        print('BROKEN', full, label, n, repr(e)[:1500], flush=True); return None
    finally: w.stop(*trees, w.base/'d'); shutil.rmtree(w.base, ignore_errors=True)
if __name__ == '__main__':
    kind, times, labels = sys.argv[1], int(sys.argv[2]), sys.argv[3].split(',')
    got = collections.defaultdict(list)
    for n in range(times):
        for label in (labels if n % 2 == 0 else labels[::-1]): got[label].append(scenario(kind, label, n))
    for label in labels:
        ok = [g for g in got[label] if g]
        col = [[g[0][i] for g in ok] for i in range(3)]
        print('SUM', kind, label, 'n', len(ok), *[f"{t}: never {sum(x is None for x in c)} median {statistics.median([CAP if x is None else x for x in c]) if c else '-'} max {max([CAP if x is None else x for x in c], default='-')}" for t, c in zip('abc', col)], 'session', [g[3].get('session') for g in ok], 'red', collections.Counter(str(g[2]) for g in ok).most_common(4), 'current', collections.Counter(str(g[1]) for g in ok).most_common(4), flush=True)

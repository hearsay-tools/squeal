"""One import beside three worktrees: rows, bytes, check-ignore children, CPU. Same machine for all three."""
import sys
from world import *
SIZE, TESTS, IDLE, WINDOW = 800, 20, 25, 75
CONFIG = {"coverage": {"enabled": False}, "baseline": {"onStart": "lookup-only"}, "shared": {"ref": "refs/squeal", "lookAgain": {"everySeconds": 2, "forSeconds": 900}}}
def procs(w):
    out = {}
    for p in P('/proc').glob('[0-9]*'):
        try:
            if str(w.base).encode() not in (p/'cmdline').read_bytes() + (p/'environ').read_bytes(): continue
            st = (p/'stat').read_text().rsplit(') ', 1)[1].split(); io = dict(x.split(': ') for x in (p/'io').read_text().splitlines())
            out[p.name + '/' + st[19]] = (sum(map(int, st[11:15])) / 100, int(io['wchar']), (p/'cmdline').read_bytes().replace(b'\0', b' ').decode()[-60:])
        except (OSError, ProcessLookupError): pass
    return out
def steal():
    v = list(map(int, P('/proc/stat').read_text().split('\n', 1)[0].split()[1:9])); return v[7], sum(v)
def snap(w):
    rows = [float(l.split()[2]) for l in w.rows.read_text().splitlines()]; calls = collections.Counter(l.split()[1] for l in w.calls.read_text().splitlines() if len(l.split()) > 1)
    return dict(p=procs(w), rows=sum(rows), commits=len(rows), calls=calls, steal=steal())
def diff(a, b):
    cpu = by = 0
    for k, v in b['p'].items(): o = a['p'].get(k, (0, 0)); cpu += v[0] - o[0]; by += v[1] - o[1]
    st, al = b['steal'][0] - a['steal'][0], b['steal'][1] - a['steal'][1]
    return dict(rows=int(b['rows'] - a['rows']), commits=b['commits'] - a['commits'], MB=round(by / 1e6, 1), cpu=round(cpu, 2), check_ignore=b['calls']['check-ignore'] - a['calls']['check-ignore'], git=sum((b['calls'] - a['calls']).values()), steal=round(100 * st / max(al, 1), 2))
def one(label, n):
    w = World(label, f'g{label[0]}'); w.rows = HERE/'rows'; w.rows.write_text(''); w.env['PROBE_ROWS'] = str(w.rows); d = w.base/'d'; d.mkdir(); trees = []
    vit = P(os.environ['TREE'])/'node_modules/vitest'
    def mods(t): (t/'node_modules').mkdir(); (t/'node_modules/vitest').symlink_to(vit.resolve())
    try:
        w.git(d, 'init', '-qb', 'main'); mods(d)
        (d/'.gitignore').write_text('node_modules/\n'); (d/'package.json').write_text('{"type":"module"}'); (d/'squeal.config.json').write_text(json.dumps(CONFIG))
        (d/'vitest.config.mjs').write_text('export default {test:{include:["*.test.mjs"],maxWorkers:4,isolate:false}};\n'); (d/'data.json').write_text('{}')
        for i in range(SIZE):
            more = 'import fs from "node:fs";it("reads",()=>{fs.readFileSync(new URL("./data.json",import.meta.url));fs.existsSync(new URL("./.out/x%d.json",import.meta.url));});\n' % i if i % 8 == 0 else ''
            (d/f'f{i:03}.test.mjs').write_text('import {it} from "vitest";for(let i=0;i<%d;i++)it(`t ${i}`,()=>{});\n' % TESTS + more)
        w.git(d, 'add', '.'); w.git(d, 'commit', '-qm', 'one')
        remote = w.base/'r.git'; w.git(w.base, 'clone', '-q', '--bare', d, remote); w.git(d, 'remote', 'add', 'origin', remote); w.git(d, 'fetch', '-q', 'origin'); w.git(d, 'remote', 'set-head', 'origin', '--auto')
        w.run(d, 'start'); w.run(d, 'run', '--all', '--wait', '180000'); w.run(d, 'stop'); out = w.base/'x.gz'; w.run(d, 'export', '--out', out)
        a, b, c = (w.base/x for x in 'abc'); trees = [a, b, c]
        w.git(w.base, 'clone', '-q', remote, a); w.git(a, 'worktree', 'add', '-qb', 'b', b); w.git(a, 'worktree', 'add', '-qb', 'c', c)
        for t in trees: mods(t)
        for t, step in ((b, 1), (c, 2)):
            for i in range(0, SIZE, step): p = t/f'f{i:03}.test.mjs'; p.write_text(p.read_text() + '// other\n')
            w.git(t, 'commit', '-qam', 'other')
        for t in trees: w.run(t, 'start')
        end = time.monotonic() + 90
        while time.monotonic() < end and w.q(a, 'SELECT count(key) FROM test_file_keys')[0][0] < 3 * SIZE: time.sleep(.2)
        keyed = w.q(a, 'SELECT count(key) FROM test_file_keys')[0][0]
        time.sleep(8); s0 = snap(w); time.sleep(IDLE); s1 = snap(w)
        t0 = time.monotonic(); w.run(d, 'ci', 'publish', out); took = None
        # the publisher is not the daemon: what it wrote and used ended with its process
        while time.monotonic() - t0 < WINDOW:
            if took is None and w.q(a, "SELECT count(DISTINCT c.test_path) FROM known_states s JOIN checks c ON c.id=s.check_id JOIN worktrees w ON w.id=s.worktree_id WHERE s.validity='current' AND w.root=?", str(a))[0][0] == SIZE: took = round(time.monotonic() - t0, 1)
            time.sleep(.5)
        s2 = snap(w); cur = w.q(a, "SELECT count(DISTINCT s.worktree_id||c.test_path) FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.validity='current'")[0][0]
        print('GAIN', label, n, 'keyed', keyed, 'idle', diff(s0, s1), 'import', diff(s1, s2), 'full-after', took, 'current', cur, 'kinds', dict(kinds(w, s1)), flush=True)
        for k, v in sorted(s2['p'].items(), key=lambda x: -x[1][0])[:5]: print('  proc', k, v)
    except Exception as e: print('BROKEN', label, n, repr(e)[:1500], flush=True)
    finally: w.stop(*trees, d); shutil.rmtree(w.base, ignore_errors=True)
def kinds(w, s1):
    k = collections.Counter()
    for l in w.rows.read_text().splitlines()[s1['commits']:]: f = l.split(); k[f[3] if len(f) > 3 else '?'] += int(f[2])
    return k
n = int(sys.argv[1]); order = ['base', 'head', 'stable']
for label in order[n % 3:] + order[:n % 3]: one(label, n)

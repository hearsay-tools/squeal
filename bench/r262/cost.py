from w import *
import collections
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'beta-check/load'))
import recorder, rows
label = sys.argv[1]; N = 200
files = {f'src/m{i:02}.mjs': 'export const v=1;\n' for i in range(20)}
files.update({f'test/f{i:03}.test.mjs': T + f"import {{v}} from '../src/m{i % 20:02}.mjs';\n" + ''.join(f"it('c{k}',()=>{{}});\n" for k in range(5)) + "it('v',()=>expect(v).toBe(1));\n" for i in range(N)})
s = World('cost', files, {}, label=label); s.state.mkdir(exist_ok=True); out = s.b / 'out'; out.mkdir()
f = sp.Popen([sys.executable, '-B', str(Path(recorder.__file__)), s.state, out, out / 'stop'])
full = {k: 'pass' for k in files if k.startswith('test/')}; marks = []
def quiet(sec=5):
    last, t, lim = None, time.monotonic(), time.monotonic() + 60
    while time.monotonic() - t < sec and time.monotonic() < lim:
        x = recorder.signature(s.state)
        if last is None or recorder.apart(last, x) > 24: last, t = x, time.monotonic()
        time.sleep(.1)
def step(what, do, done):
    a, at = time.monotonic_ns(), int(time.time() * 1000); do(); ok = done(); quiet(); marks.append((what, a, time.monotonic_ns(), s.runs(at), ok))
step('start', lambda: (s.start(), s.sq('run', '--all', '--wait', '100000')), lambda: s.until(full, 90))
for i in range(3 if len(sys.argv) > 2 else 10): step('edit', lambda: s.put(f'src/m{i:02}.mjs', f'export const v=1; // {i}\n'), lambda: (time.sleep(1), s.until(full, 60))[1])
for i in range(3):
    full[f'test/n{i}.test.mjs'] = 'pass'; step('new', lambda: s.put(f'test/n{i}.test.mjs', T + "it('n',()=>{});\n"), lambda: s.until(full, 60))
if len(sys.argv) > 2:
    for i in range(3): step('new-plain', lambda: s.put(f'src/plain{i}.mjs', 'export {};\n'), lambda: (time.sleep(2), s.until(full, 60))[1])
    for i in range(2): step('new-test-again', lambda: (full.update({f'test/o{i}.test.mjs': 'pass'}), s.put(f'test/o{i}.test.mjs', T + "it('n',()=>{});\n")), lambda: s.until(full, 60))
(out / 'stop').touch(); f.wait(30); s.sq('stop')
w = list(rows.changes(out, s.state)); tot = collections.defaultdict(list); tab = collections.defaultdict(collections.Counter)
for what, a, b, r, ok in marks:
    mine = [x for x in w if a < x[0] <= b]; c = sum((x[2] for x in mine), collections.Counter()); tab[what] += c
    tot[what].append((c.total(), sum(r.values()), sum(x[4] for x in mine), ok))
for k, v in tot.items(): log('COST', label, k, 'rows', sum(x[0] for x in v), 'test file runs', sum(x[1] for x in v), 'unseen', sum(x[2] for x in v), 'each', v, dict(tab[k].most_common(9)))
check(all(x[3] is not None for v in tot.values() for x in v), 'every step got its results'); end()

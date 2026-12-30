"""Resume and the five hooks after it, on a used store. usage: gain.py <files> <rounds> <label>...
Each label has its own clone; the blocks alternate."""
import json, os, pathlib, statistics as st, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import news
P = pathlib.Path
N, ROUNDS, labels = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3:]
news.FILES = N; GAP = .25

def cpu(pid):
    total = 0
    for t in P(f'/proc/{pid}/task').iterdir():
        try: total += int((t / 'schedstat').read_text().split()[0])
        except OSError: pass
    return total / 1e6
def steal():
    v = list(map(int, P('/proc/stat').read_text().split('\n')[0].split()[1:9])); return v[7], sum(v)

class W(news.World):
    def settle(s, root=None):
        for _ in range(6):
            r = s.cmd('status', '--wait', '60000', 'src/m0.js', '--json', cwd=root or s.a)
            try:
                if json.loads(r.stdout)['selection']['result'] in ('pass', 'fail'): return
            except ValueError: pass
            time.sleep(1)
        raise SystemExit('unsettled ' + r.stdout[:300] + r.stderr[:300])

def prepare(label, tmp):
    t = time.monotonic(); w = W(label, tmp / label); w.seed, w.errors, w.sid = 0, [], 'old'
    w.git('worktree', 'add', '-q', '--detach', str(w.tmp / 'c')); w.cmd('start', cwd=w.tmp / 'c'); w.settle(w.tmp / 'c')
    db = news.sqlite3.connect(f'file:{w.store}?mode=ro', uri=True)
    for _ in range(240):
        n = db.execute('select count(*) from test_file_keys where key is not null and pending is null').fetchone()[0]
        if n >= 3 * N: break
        time.sleep(1)
    print('store', label, n, db.execute('select count(*) from known_states').fetchone(), w.store.stat().st_size >> 20, 'MiB'); db.close()
    # use it: sessions, edits that fail and recover, a commit
    for k in range(6):
        w.sid = f'old{k}'; w.hook('claude-code', 'session-start', 'SessionStart', source='startup')
        w.put(0, k % 2 == 1); w.settle(); tool(w, 'post')
    w.git('commit', '-qam', 'used'); time.sleep(2)
    print('ready', label, round(time.monotonic() - t, 1)); return w

T = dict(tool_name='Read', tool_input=dict(file_path='x'), tool_use_id='t')
def tool(w, kind):
    if kind == 'pre': return w.hook('claude-code', 'pre-tool-use', 'PreToolUse', **T)
    return w.hook('claude-code', 'post-tool-batch', 'PostToolBatch', tool_calls=[T])
STEPS = ['resume', 'pre1', 'post1', 'pre2', 'post2', 'pre3']

def block(w, pair, rows):
    w.sid = f'gain{pair}'; pid = w.daemon()
    w.hook('claude-code', 'session-start', 'SessionStart', source='startup'); tool(w, 'pre'); tool(w, 'post'); time.sleep(1)
    s0 = steal(); mine = {k: [] for k in STEPS}; cpus = {k: [] for k in STEPS}
    for r in range(ROUNDS):
        if r % 2: w.hook('claude-code', 'session-end', 'SessionEnd', reason='other')
        time.sleep(1)
        for k in STEPS:
            c = cpu(pid); t = time.monotonic()
            out = w.hook('claude-code', 'session-start', 'SessionStart', source='resume') if k == 'resume' else tool(w, k[:-1])
            mine[k].append((time.monotonic() - t) * 1000); time.sleep(GAP); cpus[k].append(cpu(pid) - c)
            if k == 'resume': assert 'registered' in out, out[:300]
            elif news.news(news.text(out)): print('unexpected', out[:300])
    s1 = steal(); share = 100 * (s1[0] - s0[0]) / max(1, s1[1] - s0[1])
    for k in STEPS:
        rows.setdefault((w.label, k), []).append((mine[k], cpus[k]))
        print(f'PAIR {pair} {w.label:5} {k:7} ms median {st.median(mine[k]):7.2f} longest {max(mine[k]):7.2f} | daemon cpu ms median {st.median(cpus[k]):7.2f} | steal {share:.2f}%')
    five = [sum(mine[k][r] for k in STEPS[1:]) for r in range(ROUNDS)]
    print(f'PAIR {pair} {w.label:5} next five together: median {st.median(five):.2f} longest {max(five):.2f}; cpu of all six {sum(sum(c) for c in cpus.values()) / ROUNDS:.2f}'); sys.stdout.flush()

with tempfile.TemporaryDirectory(dir=news.BASE, prefix='g-') as tmp:
    ws = {l: prepare(l, P(tmp)) for l in labels}
    try:
        rows = {}
        for pair in (1, 2, 3):
            for l in labels if pair % 2 else labels[::-1]: block(ws[l], pair, rows)
        for k in STEPS:
            print('ALL', k, *[f'{l}: median {st.median(sum((m for m, _ in rows[l, k]), [])):.2f} longest {max(sum((m for m, _ in rows[l, k]), [])):.2f} cpu {st.median(sum((c for _, c in rows[l, k]), [])):.2f}' for l in labels], sep=' | ')
        print('errors', {l: w.errors[:3] for l, w in ws.items()})
    finally:
        for w in ws.values(): w.cmd('stop')

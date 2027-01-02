"""PROBE BRANCH ONLY (032-1220): processor time of each engine thread while a backlog runs on "another machine".
run.py <label> <package> <seconds> <out folder>"""
import collections, contextlib, json, os, re, shutil, sqlite3, subprocess as sp, sys, time
from pathlib import Path
label, package, seconds, out = sys.argv[1], Path(sys.argv[2]).resolve(), int(sys.argv[3]), Path(sys.argv[4]).resolve()
SHA = '1c4034343015b754f5892789f8f02141aeeb48ca'
B = Path('/home/runner/w'); H = B / 'home'
out.mkdir(parents=True)
for d in (H / '.config/squeal', H / 'there', B / 'tmp', B / 'run'): d.mkdir(parents=True)
(B / 'run').chmod(0o700)
(H / 'ssh').write_text('#!/bin/sh\nset -eu\nHOME="${0%/*}/there"\nexport HOME\ncd "$HOME"\nfor cmd; do :; done\nexec sh -c "$cmd"\n')
(H / 'ssh').chmod(0o755)
(H / 'ssh').rename(H / 'ssh.real')
for n in ('ssh', 'git'): shutil.copy('/home/runner/timed', H / n)   # each call writes its own processor time
node = os.path.dirname(shutil.which('node'))
env = dict(HOME=str(H), PATH=f'{H}:{node}:/usr/bin:/bin', TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8',
           GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
began = time.monotonic()
def say(*a): print(f'[{time.monotonic() - began:6.1f}]', *a, flush=True)
def run(cwd, *a, ok=True, wait=400):
    p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait)
    if ok and p.returncode: raise RuntimeError(f'{a[:4]}: {p.returncode} {p.stdout[-800:]} {p.stderr[-1500:]}')
    return (p.stdout + p.stderr).strip()
if label == 'stablemap': env['NODE_OPTIONS'] = '--perf-basic-prof-only-functions'
sq = [package / 'bin/squeal']
trees = [B / f'w{i}' for i in range(1, 1 + int(os.environ.get('TREES') or 4))]
src = os.environ['GITHUB_WORKSPACE'] + '/project'
run(B, 'git', 'clone', '-q', src, trees[0])
run(trees[0], 'git', 'checkout', '-q', '-B', 'w1', SHA)
for t in trees[1:]: run(trees[0], 'git', 'worktree', 'add', '-q', '-b', t.name, t, SHA)
if os.environ.get('PACKAGES') == 'cp':
    for t in trees + [H / 'there']: run(B, 'cp', '-al', src + '/node_modules', t / 'node_modules')
else:                                           # as the other machine does it: from the lockfile
    env['PATH'] += ':' + os.path.dirname(shutil.which('pnpm'))
    for t in trees: run(t, 'pnpm', 'install', '--frozen-lockfile')
time.sleep(3)                                   # or git reads files as young as the index again at every status
for t in trees: run(t, 'git', 'status', '--porcelain')
def why():
    for root in [trees[0]] + [p.parent for p in (H / 'there').rglob('squeal.config.json') if (p.parent / 'pnpm-lock.yaml').exists() and 'fixtures' not in str(p)][:2]:
        nm = root / 'node_modules'
        say('packages of', root, nm.exists() and sorted(x.name for x in nm.iterdir())[:70])
        for f in ('.modules.yaml', '.pnpm/lock.yaml', '.pnpm-workspace-state-v1.json'):
            with contextlib.suppress(OSError):
                text = (nm / f).read_text(); (out / f"{root.name}-{f.replace('/', '-')}").write_text(text); say(f, len(text), hash(text), text[:700] if 'modules' in f else '')
        with contextlib.suppress(OSError): (out / f'{root.name}-folders').write_text('\n'.join(sorted(x.name for x in (nm / '.pnpm').iterdir())))
    for l in sorted((state / 'logs').glob('*.log')): say(l.name, l.read_text()[-1500:])
    say(sp.run(['ps', '-eo', 'pid,etimes,args'], capture_output=True, text=True).stdout[-4000:])
(H / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(trees[0]): dict(target='fake', runners=['vitest'], lanes='all',
    start='eager', planning='remote', environmentMode='remote-key', whenLost='not-run', diskCheck=dict(enabled=False))})))
state = trees[0] / '.git/squeal'
def sql(q, *a):
    try:
        with contextlib.closing(sqlite3.connect(f'file:{state}/store.sqlite?mode=ro', uri=True, timeout=10)) as db: return db.execute(q, a).fetchall()
    except sqlite3.OperationalError as e: return [('error', str(e))]
def keys(): return sql('select w.root,count(*),count(k.key),sum(k.pending is not null) from test_file_keys k join worktrees w on w.id=k.worktree_id group by 1')
time.sleep(3)
say(run(trees[0], *sq, 'import', src + '/../results.json.gz', ok=False)[-600:])
if label in ('L', 'P'):                         # lists as long as in a store of months: each test file has read the modules that it loads
    import gzip
    run(trees[0], *sq, 'stop', ok=False); time.sleep(2)
    files = [f for f in json.load(gzip.open(src + '/../results.json.gz'))['testFiles'] if f['project'] == 'isolated']
    with contextlib.closing(sqlite3.connect(state / 'store.sqlite', timeout=20)) as db, db:
        got = db.execute("select value from meta where key='observed.isolated'").fetchone()
        o = json.loads(got[0]) if got else {}; n0 = sum(map(len, o.values()))
        every = sum(len(f['closure']['paths']) for f in files); share = (1057123 - n0) / every; k = 0
        for f in files:
            add = []
            for p in f['closure']['paths']:
                k += 1
                if int(k * share) != int((k - 1) * share) and p != f['path']: add.append(p)
            o[f['path']] = sorted(set(o.get(f['path'], [])) | set(add))
        text = json.dumps(o, separators=(',', ':')); db.execute("insert or replace into meta(key,value) values('observed.isolated',?)", (text,))
        say('lists', len(o), 'files, before', n0, 'after', sum(map(len, o.values())), 'bytes', len(text))
junk = int(os.environ.get('JUNK', '0'))
if junk:                                        # the scratch names that months of runs on another machine left in the shared sets
    import uuid
    run(trees[0], *sq, 'stop', ok=False); time.sleep(2)
    with contextlib.closing(sqlite3.connect(state / 'store.sqlite', timeout=20)) as db, db:
        got = db.execute("select value from meta where key='observed.isolated'").fetchone()
        o = json.loads(got[0]) if got else {}
        names = sorted(o)[:400] or [f'test/runners/vitest/{x}.test.ts' for x in ('filters-from', 'coverage-default')]
        say('observed before', len(o), sum(map(len, o.values())))
        for i, f in enumerate(names):
            add = []
            while len(add) < junk // len(names):
                d = f'test/fixtures/vitest/.tmp/own-provider-{uuid.uuid4()}'
                add += [d, d + '/', d + '/squeal.config.json', d + '/package.json', d + '/src/a.ts', d + '/src/', d + '/test/a.test.ts', d + '/.git/squeal/runs/x/y.mark']
            o[f] = sorted(set(o.get(f, [])) | set(add))
        db.execute("insert or replace into meta(key,value) values('observed.isolated',?)", (json.dumps(o, separators=(',', ':')),))
        say('observed after', sum(map(len, o.values())))
for t in trees: say(run(t, *sq, 'start', ok=False)[-200:])
HOOK = lambda t, ev, **d: sp.run([str(x) for x in ([package / 'bin/squeal', 'hook', 'claude-code', ev] if (package / 'bundle.json').exists() else ['node', package / f'dist/{ev}.mjs'])],
    cwd=t, input=json.dumps(dict(d, cwd=str(t), session_id='11111111-1111-4111-8111-11111111111' + t.name[1], hook_event_name={'session-start': 'SessionStart', 'post-tool-batch': 'PostToolBatch'}[ev])),
    env=dict(env, CLAUDE_PLUGIN_ROOT=str(package), CLAUDE_PROJECT_DIR=str(t)), capture_output=True, text=True, timeout=20)
for t in trees:
    with contextlib.suppress(sp.TimeoutExpired): HOOK(t, 'session-start', source='startup')
end = time.monotonic() + float(os.environ.get('WAIT', '420'))
while time.monotonic() < end:
    k = keys()
    if len(k) == len(trees) and all(r[1] > 2000 and r[2] > .98 * r[1] for r in k): break
    said = ''.join(l.read_text() for l in (state / 'logs').glob('*.log')) if (state / 'logs').exists() else ''
    if 'refused:' in said: why(); raise SystemExit('the other machine was refused')
    say(k); time.sleep(10)
else:
    why(); raise SystemExit('the tests were never listed')
say('listed', keys())
time.sleep(15)
say(run(trees[0], *sq, 'status', '--full', ok=False)[-1500:])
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
            r[t.name] = ((t / 'comm').read_text().strip(), int(f[11]) / 100, int(f[12]) / 100)
    return r
def kids(pid):                                 # processor time of ended children, from the kernel
    with contextlib.suppress(OSError):
        s = Path(f'/proc/{pid}/stat').read_text(); f = s[s.rindex(')') + 2:].split(); return (int(f[13]) + int(f[14])) / 100
    return 0
pids = daemon(); say('daemon', pids)
if not pids: say(sp.run(['ps', '-eo', 'pid,args'], capture_output=True, text=True).stdout[-3000:]); raise SystemExit('no daemon')
UUID = re.compile(r'[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}|\.tmp/')
def learned():
    got = collections.Counter(); every = 0
    for k, v in sql("select key,value from meta where key like 'observed.%'"):
        if k == 'error': return {}, 0
        with contextlib.suppress(ValueError, AttributeError):
            for f, ps in json.loads(v).items():
                every += len(ps); got[f] += sum(1 for x in ps if isinstance(x, str) and UUID.search(x))
    return got, every
def whole():                                      # also of threads that have ended
    return {p: sum(int(x) for x in Path(f'/proc/{p}/stat').read_text().rsplit(')', 1)[1].split()[11:13]) / os.sysconf('SC_CLK_TCK') for p in pids if Path(f'/proc/{p}').exists()}
class Cost(dict):                                # whole-process time, also of daemons and runner hosts that begin or end meanwhile
    def look(self):
        for p in daemon():
            with contextlib.suppress(OSError):
                v = sum(int(x) for x in Path(f'/proc/{p}/stat').read_text().rsplit(')', 1)[1].split()[11:13]) / 100
                c = Path(f'/proc/{p}/cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace').replace(str(package), 'pkg')[:90]
                first = self[p][0] if p in self else (v if self.start else 0.0)
                self[p] = (first, max(v, self.get(p, (0, 0))[1]), c)
    start = True
def io(): return {p: {k: int(v) for k, v in (l.split(': ') for l in Path(f'/proc/{p}/io').read_text().splitlines())} for p in pids if Path(f'/proc/{p}').exists()}

stat = lambda: [int(x) for x in open('/proc/stat').readline().split()[1:9]]
probe = Path('/home/runner/probe.log')
def bare_keys(stop, got):                         # how long files stand without a key: [time, {worktree: files}]
    with contextlib.closing(sqlite3.connect(f'file:{state}/store.sqlite?mode=ro', uri=True, timeout=1)) as db:
        last = None
        while not stop.is_set():
            with contextlib.suppress(sqlite3.OperationalError):
                now = dict(db.execute('select w.root,count(*) from test_file_keys k join worktrees w on w.id=k.worktree_id where k.key is null group by 1').fetchall())
                if now != last: got.append((round(time.time(), 2), now)); last = now
            stop.wait(.25)
TRACE = """
tracepoint:syscalls:sys_enter_execve { printf("E %lld %d ", nsecs, pid); join(args.argv); }
tracepoint:sched:sched_process_fork { printf("F %lld %d %d\\n", nsecs, pid, args.child_pid); }
"""
COUNTS = TRACE + """
tracepoint:raw_syscalls:sys_enter { @calls[pid, comm, args.id] = count(); }
tracepoint:syscalls:sys_exit_read, tracepoint:syscalls:sys_exit_pread64 /args.ret > 0/ { @readb[pid, comm] = sum(args.ret); }
tracepoint:syscalls:sys_exit_write, tracepoint:syscalls:sys_exit_pwrite64 /args.ret > 0/ { @writeb[pid, comm] = sum(args.ret); }
uprobe:SQUEAL:sqlite3BtreeInsert { @rows[pid, comm] = count(); }
uprobe:SQUEAL:sqlite3BtreeDelete { @deleted[pid, comm] = count(); }
uprobe:SQUEAL:sqlite3VdbeExec { @steps[pid, comm] = count(); }
uprobe:NODE:sqlite3BtreeInsert { @rows[pid, comm] = count(); }
uprobe:NODE:sqlite3BtreeDelete { @deleted[pid, comm] = count(); }
uprobe:NODE:sqlite3VdbeExec { @steps[pid, comm] = count(); }
"""
HOOKS = []
def below():                                    # the processes under the daemon that still live, with their time
    all_ = {}
    for d in Path('/proc').iterdir():
        with contextlib.suppress(OSError, ValueError):
            if d.name.isdigit():
                t = (d / 'stat').read_text(); f = t[t.rindex(')') + 2:].split()
                all_[int(d.name)] = (int(f[1]), sum(map(int, f[11:15])) / 100, (d / 'cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace')[:140])
    got = []
    for p, (up, used_, cmd) in all_.items():
        q = up
        while q in all_ and q not in pids: q = all_[q][0]
        if q in pids: got.append((p, up, used_, cmd))
    return got
def measure(name, secs, perf=False, begin=None):
    import threading
    rec = trace = None
    if perf and os.environ['PERF'] == 'only':
        rec = sp.Popen(['sudo', 'perf', 'record', '-q', '-e', 'cpu-clock', '-F', '99', '-g', '-o', '/home/runner/perf.data', '-p', ','.join(map(str, pids)), '--', 'sleep', str(secs)])
    elif perf:
        script = COUNTS if os.environ['PERF'] == 'counts' else TRACE
        for a_, b_ in (('SQUEAL', str(package / 'bin/squeal')), ('NODE', os.path.realpath(shutil.which('node')))): script = script.replace(a_, b_)
        script = '\n'.join(l for l in script.splitlines() if not l.startswith('uprobe:') or b'sqlite3BtreeInsert' in sp.run(['grep', '-ao', '-m1', 'sqlite3BtreeInsert', l.split(':')[1]], capture_output=True).stdout)
        (out / 'trace.bt').write_text(script)
        trace = sp.Popen(['sudo', 'env', 'BPFTRACE_MAX_MAP_KEYS=400000', 'BPFTRACE_PERF_RB_PAGES=4096', 'BPFTRACE_MAX_PROBES=4096', 'bpftrace', '-o', '/home/runner/trace.txt', str(out / 'trace.bt')], stderr=open(out / 'bpftrace.err', 'w'))
        time.sleep(6)
        ps = sp.run(['ps', '-eo', 'pid,ppid,cputimes,args', '-ww'], capture_output=True, text=True).stdout; (out / 'ps0.txt').write_text(ps)
        if os.environ['PERF'] == 'all':
            rec = sp.Popen(['sudo', 'perf', 'record', '-q', '-a', '-e', 'cpu-clock', '-F', '99', '-g', '-o', '/home/runner/perf.data', '--', 'sleep', str(secs)])
    if begin: begin()
    stop, bare = threading.Event(), []; watch = threading.Thread(target=bare_keys, args=(stop, bare), daemon=True); watch.start()
    live0 = below(); a = {p: threads(p) for p in pids if Path(f'/proc/{p}').exists()}; s0 = stat(); t0 = time.time(); ms = int(t0 * 1000)
    l0, e0 = learned(); i0 = io()
    mark = probe.stat().st_size if probe.exists() else 0
    late = 0
    cost = Cost(); cost.look(); cost.start = False
    w0 = whole(); series = []; last = a; ended = []; k0 = {p: kids(p) for p in a}
    while time.time() - t0 < secs:
        time.sleep(2)
        for p in a: k = max(kids(p), k0[p]); ended.append((time.time() - t0, k - k0[p])); k0[p] = k
        cost.look()
        cur = {p: threads(p) for p in a if Path(f'/proc/{p}').exists()}
        c = collections.Counter()
        for p in cur:
            for t, (n, u, s) in cur[p].items():
                o = last.get(p, {}).get(t, (n, 0, 0)); c[n] += u + s - o[1] - o[2]
        series.append((round(time.time(), 1), {n: round(v, 2) for n, v in c.items() if v > 0})); last = cur
        if False:
            for t in trees[:1] if os.environ.get('BESIDE') else trees:
                with contextlib.suppress(sp.TimeoutExpired):
                    HOOK(t, 'post-tool-batch', tool_calls=[dict(tool_name='Read', tool_use_id='x%d' % len(series), tool_input=dict(file_path=str(t / 'package.json')))])
    if rec: rec.wait()
    if trace:
        (out / 'ps1.txt').write_text(sp.run(['ps', '-eo', 'pid,ppid,cputimes,args', '-ww'], capture_output=True, text=True).stdout)
        sp.run(['sudo', 'pkill', '-INT', '-x', 'bpftrace']); trace.wait(120)
        sp.run(f"sudo gzip -c /home/runner/trace.txt > {out}/trace.txt.gz; sudo rm -f /home/runner/trace.txt", shell=True)
    stop.set(); watch.join(5); w1 = whole(); live1 = below()
    s1 = stat(); d = [y - x for x, y in zip(s0, s1)]; total = collections.Counter()
    for _, c in series: total.update(c)
    wall = time.time() - t0
    runs = sql("select w.root,json_array_length(r.test_files),r.started_at-?,r.ended_at-?,r.end_state from runs r join worktrees w on w.id=r.worktree_id where r.ended_at>? order by r.ended_at", ms, ms, ms)
    l1, e1 = learned(); i1 = io(); more = collections.Counter({f: n - l0.get(f, 0) for f, n in l1.items() if n > l0.get(f, 0)})
    all_runs = [(r[0], r[1] - ms, [f['path'] if isinstance(f, dict) else f for f in json.loads(r[2])]) for r in sql("select worktree_id,ended_at,test_files from runs where ended_at>? order by ended_at", ms) if r[0] != 'error']
    ran = collections.Counter((w, f) for w, _, fs in all_runs for f in fs)
    res = dict(label=label, names=e1, names_more=e1 - e0, made_up_more=sum(more.values()), made_up_top=more.most_common(12), file_runs=sum(ran.values()), distinct=len(ran), most_repeated=ran.most_common(5),
               read_mb=round(sum(i1[p]['rchar'] - i0[p]['rchar'] for p in i1 if p in i0) / 1e6), write_mb=round(sum(i1[p]['wchar'] - i0[p]['wchar'] for p in i1 if p in i0) / 1e6), name=name, seconds=round(wall), cpu={n: round(v, 1) for n, v in total.most_common(14)}, engines=round(sum(v for n, v in total.items() if n.startswith('engine-')), 1),
               daemon=round(sum(total.values()), 1), busy=round(100 - 100 * (d[3] + d[4]) / sum(d), 1), steal=round(100 * d[7] / sum(d), 1),
               all_runs=all_runs, per_minute=[[sum(len(fs) for _, at, fs in all_runs if at // 60000 == m), round(sum(v for at, c in series for n, v in c.items() if int((at - t0) // 60) == m), 1)] for m in range(int(secs // 60))], bare=bare, groups=len(runs), files=sum(r[1] for r in runs if isinstance(r[1], int)), keys=keys(), runs=runs, series=series)
    res['cost'] = [(p, c, round(v - f, 2)) for p, (f, v, c) in cost.items()]; res['cost_sum'] = round(sum(x[2] for x in res['cost']), 1)
    res['results'] = sql("select c.test_path,r.started_at-?,max(x.recorded_at)-?,r.end_state,sum(x.outcome='fail') from results x join checks c on c.id=x.check_id join runs r on r.id=x.run_id where x.recorded_at>? and r.worktree_id=(select id from worktrees where root=?) group by 1,x.run_id order by 3", ms, ms, ms, str(trees[0]))
    say('cost', res['cost_sum'], [x for x in res['cost'] if x[2] > .5], 'results', len(res['results']), res['results'][:3])
    res['whole'] = round(sum(w1[p] - w0[p] for p in w1 if p in w0), 1); say('whole', res['whole'])
    res['t0'], res['t1'], res['pids'], res['live0'], res['live1'] = t0, t0 + wall, pids, live0, live1
    res['hooks'] = [h for h in HOOKS if t0 <= h[0] <= t0 + wall]
    res['ended'] = [(round(at, 1), round(v, 2)) for at, v in ended if v > 0]
    res['kids_per_minute'] = [round(sum(v for at, v in ended if int(at // 60) == m), 1) for m in range(int(secs // 60))]
    say(json.dumps({k: v for k, v in res.items() if k not in ('series', 'all_runs', 'bare', 'runs', 'ended')}))
    (out / f'{name}.json').write_text(json.dumps(res))
    if probe.exists():
        with open(probe) as f: f.seek(mark); (out / f'{name}.probe').write_text(f.read())
def reports(name=''):
    if Path('/home/runner/perf.data').exists():
        sp.run('sudo chown root /tmp/perf-*.map 2>/dev/null; sudo perf script -f -i /home/runner/perf.data -F comm,pid,tid,ip,sym,dso 2>/dev/null | gzip > ' + str(out / f'perf-{name}.txt.gz') + '; sudo rm -f /home/runner/perf.data /tmp/perf-*.map', shell=True)
if os.environ.get('IDLE'):                      # nobody edits, and nothing is left to run
    last, count, end = time.monotonic(), None, time.monotonic() + 900
    while time.monotonic() - last < 150 and time.monotonic() < end:
        now = sql("select count(*),max(ended_at) from runs")
        if now != count: last, count = time.monotonic(), now
        time.sleep(5)
    say('calm after', round(time.monotonic() - began), count)
    measure('idle', seconds)
    say(run(trees[0], *sq, 'status', '--full', ok=False)[-1500:])
    for t in trees: run(t, *sq, 'stop', ok=False)
    if (state / 'logs').exists(): shutil.copytree(state / 'logs', out / 'logs', dirs_exist_ok=True)
    raise SystemExit
def used(): return sum(u + s for p in pids if Path(f'/proc/{p}').exists() for _, u, s in threads(p).values())
low, before, end = 0, used(), time.monotonic() + 420     # start-up work is not the question
while low < 4 and time.monotonic() < end:
    time.sleep(5); now = used(); low = low + 1 if now - before < .5 else 0; before = now
say('start-up work is over' if low >= 4 else 'STILL BUSY', round(time.monotonic() - began))
measure('rest', 40)
dirs = 'policy state store keys status lint code shared fs verdict capacity presence watcher reach helpers retry proof kit contracts commit scheduler'.split()
names = sorted((p for d in dirs for p in (trees[0] / 'test' / d).rglob('*.test.ts') if 'fixtures' not in str(p) and not re.search(r'vi\.mock\(["\']node:fs', p.read_text())), key=lambda p: p.stat().st_size)[:300]
pair = [trees[0] / 'src/core/checkout/commit-worktree.ts', trees[0] / 'test/checkout/commit-worktree.test.ts']
assert len(names) == 300 and all(p.exists() for p in pair)
def one(k): p = pair[k % 2]; p.write_text(p.read_text() + f'// edit {k}\n'); return [p]
def ten(k):
    n = 400 if k % 2 else 3
    for i, p in enumerate(names[10 * k:10 * k + 10]):
        p.write_text(p.read_text() + f'import {{ existsSync as thereAt }} from "node:fs";\nfor (let n = 0; n < {n}; n++) thereAt(`nowhere/portion-{k}-{i}/some/folder/${{n}}.json`);\n')
    return names[10 * k:10 * k + 10]
def every10(edit):
    import threading
    def go():
        t0 = time.monotonic() + 5
        for k in range(30):
            time.sleep(max(0, t0 + 10 * k - time.monotonic())); ps = edit(k); at = time.time(); u = os.times()
            try: HOOK(trees[0], 'post-tool-batch', tool_calls=[dict(tool_name='Edit', tool_use_id=f'{edit.__name__}{k}-{i}', tool_input=dict(file_path=str(p), old_string='', new_string='// edit')) for i, p in enumerate(ps)]); end = 'ok'
            except sp.TimeoutExpired: end = 'late'
            v = os.times(); HOOKS.append((at, round(time.time() - at, 2), round(v[2] + v[3] - u[2] - u[3], 3), end))
    threading.Thread(target=go, daemon=True).start()
def settled():
    low, before, end = 0, used(), time.monotonic() + 420
    while low < 6 and time.monotonic() < end: time.sleep(5); now = used(); low = low + 1 if now - before < .5 else 0; before = now
    say('settled' if low >= 6 else 'STILL BUSY')
def tell(t, k, ps):
    at = time.time(); u = os.times()
    try: HOOK(t, 'post-tool-batch', tool_calls=[dict(tool_name='Edit', tool_use_id=f'{k}-{i}', tool_input=dict(file_path=str(p), old_string='', new_string='// edit')) for i, p in enumerate(ps)]); end = 'ok'
    except sp.TimeoutExpired: end = 'late'
    v = os.times(); HOOKS.append((at, round(time.time() - at, 2), round(v[2] + v[3] - u[2] - u[3], 3), end, t.name, ps[0].name))
def steady(every, count, which, where):          # which(k): the file of edit k, for each worktree
    import threading
    def go():
        t0 = time.monotonic() + 5
        for k in range(count):
            time.sleep(max(0, t0 + every * k - time.monotonic())); many = []
            for t in where:
                p = t / which(k); p.write_text(p.read_text() + f'// edit {k}\n'); many.append(threading.Thread(target=tell, args=(t, k, [p]), daemon=True))
            for m in many: m.start()
    threading.Thread(target=go, daemon=True).start()
SOURCE, TEST = 'src/core/checkout/commit-worktree.ts', 'test/checkout/commit-worktree.test.ts'
import gzip
reached = sorted(f['path'] for f in json.load(gzip.open(src + '/../results.json.gz'))['testFiles'] if SOURCE in f['closure']['paths'])
text_ = lambda f: (trees[0] / f).read_text() if (trees[0] / f).exists() else ''
direct = [f for f in reached if 'commit-worktree.js"' in text_(f)]
(out / 'reached.json').write_text(json.dumps(dict(reached=reached, direct=direct))); say('reached', len(reached), 'direct', len(direct), direct)
both = lambda k: (SOURCE, TEST)[k % 2]
if os.environ['SCENE'] == 'slow':                 # a near test takes longer than the time between two edits
    slow = trees[0] / 'test/checkout/commit-kept.test.ts'
    slow.write_text('import { test as slowly } from "vitest";\n' + slow.read_text() + '\nslowly("takes 12 s", async () => { await new Promise((done) => setTimeout(done, 12_000)); }, 60_000);\n')
    HOOK(trees[0], 'post-tool-batch', tool_calls=[dict(tool_name='Edit', tool_use_id='slow', tool_input=dict(file_path=str(slow), old_string='', new_string='//'))])
    say(run(trees[0], *sq, 'status', '--wait', '120000', 'test/checkout/commit-kept.test.ts', ok=False)[-500:]); settled()
    HOOKS.clear(); measure('turns', 200, begin=lambda: steady(10, 19, both, trees[:1])); measure('turns-after', 100); settled()
    measure('each', 150, begin=lambda: steady(10, 14, lambda k: SOURCE, trees[:1])); measure('each-after', 100)
elif os.environ['SCENE'] == 'open':               # an edit while a background run has been open for 3 s
    def meets():
        import threading
        def go():
            end = time.monotonic() + 760; k = 0; since = None; seen = None
            while time.monotonic() < end and k < 9:
                time.sleep(.3)
                tail = sp.run(['tail', '-c', '6000', '/home/runner/why.log'], capture_output=True, text=True, errors='replace').stdout
                now = ([l.split(' ', 1)[1] for l in tail.splitlines()[1:] if ' STATE ' in l] or [''])[-1]
                runs = 'STATE Ready' in now and 'Backlog active' in now and ' cut' not in now
                since = (since or time.monotonic()) if runs else None
                if since and ('status-at' in now or 'daemon' in now.split('|')[1].replace('commit-daemon-wired', '')) and time.monotonic() - since > (6 if k % 2 else .2):
                    p = trees[0] / SOURCE; p.write_text(p.read_text() + f'// edit {k}\n'); tell(trees[0], k, [p]); k += 1; since = None; time.sleep(40)
        threading.Thread(target=go, daemon=True).start()
    steady(65, 1, lambda k: SOURCE, trees[:1]); measure('open', 800, begin=meets)
elif os.environ['SCENE'] == 'waits':              # an edit while the edit's own run of long tests is open
    measure('single', 260, begin=lambda: steady(45, 5, lambda k: SOURCE, trees[:1]))
elif os.environ['SCENE'] == 'one':
    measure('single', 195, begin=lambda: steady(65, 3, lambda k: SOURCE, trees[:1])); settled()
    HOOKS.clear(); measure('one', 310, begin=lambda: steady(10, 30, both, trees[:1])); measure('one-after', 120)
else:
    measure('five', 160, begin=lambda: steady(10, 15, both, trees)); measure('five-after', 90)
say(run(trees[0], *sq, 'status', ok=False)[-700:])
for l in sorted((state / 'logs').glob('*.log')): say(l.name, l.read_text()[-2500:])
for t in trees: run(t, *sq, 'stop', ok=False)
if (state / 'logs').exists(): shutil.copytree(state / 'logs', out / 'logs', dirs_exist_ok=True)
raise SystemExit
if os.environ.get('LOOP'):                      # test files that keep their scratch under random names in the project
    names = [f'test/scheduler/{x}.test.ts' for x in 'scratch-inputs slow-tier slow-activity checkpoints held-heal observed-inputs backlog-tiers timed-out-tier'.split()]
    names += [f'test/runners/vitest/{x}.test.ts' for x in 'reresolution affected observe sources run'.split()] + [f'test/daemon/{x}.test.ts' for x in 'handover died open'.split()] + ['test/integration/optimizer-off.test.ts']
    names = [f for f in names if (os.environ.get('SKIP') or '-none-') not in f]
    if os.environ.get('OWN') and label == 'head':                         # the change of our own test, without the helper that other tests import
        for t in trees:
            f = t / 'test/runners/vitest/observe.test.ts'; text = f.read_text()
            for old, new in [('import { symlinkSync } from "node:fs";', 'import { cpSync, symlinkSync } from "node:fs";'), ('process.env.TMPDIR = dirname(fx.root);', 'process.env.TMPDIR = fx.root;'),
                    ('const inside = await openFixture("observed", {}, observing);', 'const inner = join(fx.root, "inside");\n    cpSync(join(dirname(dirname(fx.root)), "observed"), inner, { recursive: true });\n    const inside = { adapter: await observing(inner), runOptions: fx.runOptions };\n    onTestFinished(() => inside.adapter.close());')]:
                assert text.count(old) == 1, old
                text = text.replace(old, new)
            f.write_text(text)
    for t in trees:
        u0 = os.times(); run(t, 'git', '--no-optional-locks', 'status', '--porcelain'); u1 = os.times(); say('one git status in', t.name, round(u1[2] + u1[3] - u0[2] - u0[3], 2), 'CPU-s')
    def edits():
        for t in trees:
            for f in names: (t / f).write_text((t / f).read_text() + f'// {t.name}\n')
    measure('loop', seconds, perf=bool(os.environ.get('PERF')) and label != 'stable', begin=edits)
    for l in sorted((state / 'logs').glob('*.log')): say(l.name, l.read_text()[-2500:])
    say(run(trees[0], *sq, 'status', '--full', ok=False)[-1500:])
    for t in trees: run(t, *sq, 'stop', ok=False)
    if (state / 'logs').exists(): shutil.copytree(state / 'logs', out / 'logs', dirs_exist_ok=True)
    # What each run ended with, and what the queue keeps of it.
    ms = json.loads((out / 'loop.json').read_text())
    ids = sql("select id,worktree_id,test_files,started_at,ended_at,end_state from runs order by started_at")
    ended = []
    for r in ids:
        f = state / 'runs' / str(r[0]) / 'report.json'
        ended.append([r, f.read_text() if f.exists() else None])
    dump = dict(runs=ended, folders=[str(x.relative_to(state)) for x in list((state / 'runs').rglob('*'))[:400]] if (state / 'runs').exists() else [],
        results=sql("select c.test_path,c.full_name,r.key,r.outcome,r.worktree_id,r.run_id,r.recorded_at,substr(t.summary,1,400) from results r join checks c on c.id=r.check_id left join failure_texts t on t.id=r.failure_id where r.run_id in (select id from runs) and (r.outcome<>'pass' or c.test_path in (select value from json_each(?)))", json.dumps(names)),
        meta=[(k, v[:20000]) for k, v in sql("select key,value from meta where key like 'rerun%' or key like 'rest%' or key like 'refus%'") if k != 'error'])
    (out / 'ends.json').write_text(json.dumps(dump))
    say('runs in the store', len(ids), 'reports', sum(x[1] is not None for x in ended), 'results', len(dump['results']))
    reports()
    raise SystemExit
for t, f in zip(trees, ['src/core/fs/json.ts', 'src/core/keys/key-format.ts', 'src/core/status/format.ts']):
    p = t / f
    if not p.exists(): p = sorted((t / 'src/core/keys').glob('*.ts'))[int(t.name[1])]
    p.write_text(p.read_text() + '// note\n'); say('edited', t.name, p)
time.sleep(45)                                  # the edit's own cost is not the question
measure('backlog', seconds, perf=label != 'stable')
say(run(trees[0], *sq, 'status', '--full', ok=False)[-1500:])
for t in trees: run(t, *sq, 'stop', ok=False)
def marks(): return {k: [sum('/made-up:' in x for v in json.loads(t).values() for x in v if isinstance(x, str)), sum(len(v) for v in json.loads(t).values())] for k, t in sql("select key,value from meta where key like 'observed.%' and json_valid(value)") if k != 'error' and t.startswith('{')}
say('marks and names', marks())
for back in filter(None, os.environ.get('BACK', '').split(',')):    # an older version on the store that this one leaves
    if (state / 'logs').exists(): shutil.copytree(state / 'logs', out / f'logs-before-{back}', dirs_exist_ok=True); shutil.rmtree(state / 'logs')
    package = Path(f'/home/runner/{back}').resolve(); sq = [package / 'bin/squeal']; ms = int(time.time() * 1000)
    before = keys()
    say(back, run(trees[0], *sq, 'start', ok=False)[-300:])
    with contextlib.suppress(sp.TimeoutExpired): HOOK(trees[0], 'session-start', source='startup')
    for n in range(8):
        time.sleep(15); say(back, n, keys()[:1], sql('select count(*),sum(json_array_length(test_files)) from runs where ended_at>?', ms))
    say(back, 'before', before, 'marks', marks()); say(run(trees[0], *sq, 'status', '--full', ok=False)[-1500:])
    say(''.join(l.read_text()[-3000:] for l in (state / 'logs').glob('*.log')) if (state / 'logs').exists() else 'no log')
    run(trees[0], *sq, 'stop', ok=False); time.sleep(3)
if (state / 'logs').exists(): shutil.copytree(state / 'logs', out / 'logs', dirs_exist_ok=True)
reports()

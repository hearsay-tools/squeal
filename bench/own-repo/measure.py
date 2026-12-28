"""measure.py <S|B>: one side in its own HOME and clone: the first full run, rest, ten edits, the end"""
import json, os, re, shlex, sqlite3, subprocess as sp, sys, threading, time, uuid, shutil
from pathlib import Path as P
sys.path.insert(0, str(P(__file__).parent))
from pairs import PAIRS
side = sys.argv[1]; label = 'p1'; phases = ('starts' if os.environ.get('STARTS') else 'again,series,end' if os.environ.get('SERIES') else 'again,cases,end').split(','); PILOT = bool(os.environ.get('PILOT')); DEADLINE = float(os.environ.get('DEADLINE') or 0) or time.time() + 6 * 3600
W = P(f'/home/user/{side}/w'); OUT = P(f'/home/user/{side}/out'); OUT.mkdir(parents=True, exist_ok=True); G = W / '.git/squeal'
os.chdir(W); now = time.monotonic; NAME = os.environ.get('WHO') or {'S': 'stable', 'B': 'beta'}[side]
rec = open(OUT / 'steps.jsonl', 'a')
def out(step, **k):
    line = json.dumps(dict(side=NAME, label=label, step=step, at=round(time.time(), 1), **k)); rec.write(line + '\n'); rec.flush(); print(line[:1500], flush=True)
def cli(*a, t=120):
    try: return sp.run(['squeal', *a], capture_output=True, text=True, timeout=t)
    except sp.TimeoutExpired: return sp.CompletedProcess(a, 124, '', 'timeout')
def store(q, *a):
    f = G / 'store.sqlite'
    if not f.exists(): return []
    for n in range(8):
        try:
            c = sqlite3.connect(f.as_uri() + '?mode=ro', uri=True, timeout=3)
            try: return c.execute(q, a).fetchall()
            finally: c.close()
        except sqlite3.OperationalError as e:
            if n == 7: raise
            time.sleep(.3)
def cpu():
    x = list(map(int, open('/proc/stat').readline().split()[1:9])); return (sum(x) - x[3] - x[4] - x[7]) / 100
def steal(): return int(open('/proc/stat').readline().split()[8]) / 100
def mem():
    m = dict(re.findall(r'^(\w+):\s+(\d+)', open('/proc/meminfo').read(), re.M)); return (int(m['MemTotal']) - int(m['MemAvailable'])) // 1024
def ours():
    r = []
    for d in P('/proc').iterdir():
        if d.name.isdigit() and int(d.name) != os.getpid():
            try:
                c = (d / 'cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace'); mine = f'/home/user/{side}/'
                if mine not in c + os.readlink(d / 'cwd') + os.readlink(d / 'exe') and f'HOME={mine}home'.encode() not in (d / 'environ').read_bytes(): continue
                s = (d / 'stat').read_text().rsplit(')', 1)[1].split()
                rss = int(re.search(r'VmRSS:\s+(\d+)', (d / 'status').read_text())[1]) // 1024
                r.append((int(d.name), c[:160], (int(s[11]) + int(s[12]) + int(s[13]) + int(s[14])) / 100, rss))
            except (OSError, TypeError): pass
    return [x for x in r if 'measure.py' not in x[1]]
def status():
    try: return json.loads(cli('status', '--json').stdout)
    except ValueError: return {}
def runs(since=0): return store('select id,started_at,ended_at,end_state,test_files from runs where started_at>=? order by started_at', since)
def busy():
    """Test files that wait or run, by the version's own status: the beta keeps this in memory, not in the store."""
    c = status().get('testFileCounts'); return c['pending'] + c['unknown'] if c else -1
def left():
    """Files with no result at their present key."""
    w = store('select id from worktrees where root=?', str(W))[0][0]
    rows = store("select k.project,k.path,k.pending,(select count(*) from results r join checks c on c.id=r.check_id where c.project=k.project and c.test_path=k.path and r.key=k.key) from test_file_keys k where k.worktree_id=?", w)
    return len(rows), [(p, f, q) for p, f, q, n in rows if not n]
peak = dict(mem=0, stop=False)
def watch():
    with open(OUT / 'samples.jsonl', 'a') as f:
        while not peak['stop']:
            m = mem(); peak['mem'] = max(peak['mem'], m); f.write(json.dumps([round(time.time(), 1), m, round(cpu(), 1)]) + '\n'); f.flush(); time.sleep(1)
threading.Thread(target=watch, daemon=True).start()
def ran(r, t0):
    times = {}
    for x in r:
        for f in json.loads(x[4]): k = (f['project'], f['path']); times[k] = times.get(k, 0) + 1
    ends = [x[2] for x in r if x[2]]
    return dict(seconds_last_run=round(max(ends) / 1000 - t0) if ends else None, runs=len(r), open=sum(not x[2] for x in r), states={s: sum(x[3] == s for x in r) for s in {str(x[3]) for x in r}}, started=sum(times.values()), files_started=len(times), more_than_once=sum(v > 1 for v in times.values()))
def full():
    assert not G.exists(), 'a store is there'
    m0 = mem(); c0 = cpu(); s0 = s1 = steal(); t0 = time.time(); peak['mem'] = 0; p = cli('start'); up = time.time() - t0; every = first = None; quiet = None; last = {}; said = 0; c1 = c0; seen = 0
    while time.time() < DEADLINE - 600:
        time.sleep(10 if PILOT else 30); s = status(); at = time.time() - t0
        if not s: out('no-status', t=round(at)); continue
        c = s.get('testFileCounts') or {}; ph = s.get('testFilesByPhase') or {}; bad = len(s.get('knownFailures') or []); listed = s.get('testFilesListed')
        last = dict(listed=listed, counts=c, phases=ph, failures=bad)
        if bad and first is None: first = at
        done = listed and not c.get('unknown') and not c.get('pending')
        if done and every is None: every = at
        r = runs(); e = sum(bool(x[2]) for x in r)
        if e != seen: seen = e; c1 = cpu(); s1 = steal()
        idle = listed and at > 60 and not ph.get('running') and not ph.get('queued') and all(x[2] for x in r)
        quiet = (quiet or time.time()) if idle else None
        if time.time() - said > (60 if PILOT else 300): said = time.time(); out('progress', t=round(at), runs=len(r), cpu=round(cpu() - c0), mem=mem(), **last)
        if at > 120 and (s.get('daemon') or {}).get('state') not in ('alive', None): out('daemon-gone', t=round(at), daemon=s['daemon'], counts=c); break
        if quiet and time.time() - quiet > (90 if done else 330): break
    r = runs(); n, l = left()
    (OUT / 'runs.json').write_text(json.dumps([dict(id=x[0], start=x[1] / 1000 - t0, end=x[2] and x[2] / 1000 - t0, state=x[3], files=[f['path'] for f in json.loads(x[4])]) for x in r]))
    out('full', **ran(r, t0), complete=bool(quiet), start_took=round(up, 1), seconds_all_current=every and round(every), seconds_observed=round(time.time() - t0), first_failure=first and round(first), cpu=round(c1 - c0), stolen=round(s1 - s0),
        mem_before=m0, mem_peak=peak['mem'], files=n, without_result=l, last=last, start_rc=p.returncode, start_says=(p.stdout + p.stderr)[-400:])
    for _, f, _ in l[:12]:
        (OUT / 'why.txt').open('a').write(f'== {f}\n{cli("why", f).stdout[-3000:]}\n')
def dump(name='full'):
    """The stored verdicts, as the comparison reads them, and a copy of the store and the logs."""
    w = store('select id from worktrees where root=?', str(W))[0][0]
    rows = store('select c.project,c.test_path,c.kind,c.full_name,k.outcome,k.validity from known_states k join checks c on c.id=k.check_id where k.worktree_id=?', w)
    keyed = store("select distinct k.project,k.path,c.kind,c.full_name,r.outcome from test_file_keys k join checks c on c.project=k.project and c.test_path=k.path join results r on r.check_id=c.id and r.key=k.key where k.worktree_id=?", w)
    files = store('select project,path,pending,key from test_file_keys where worktree_id=?', w)
    (OUT / f'{name}.verdicts.json').write_text(json.dumps(dict(known=rows, keyed=keyed, files=files)))
    for how in ('json', 'txt'): (OUT / f'{name}.status.{how}').write_text(cli('status', '--full', *(['--json'] if how == 'json' else [])).stdout)
    if name == 'full':
        a = sqlite3.connect((G / 'store.sqlite').as_uri() + '?mode=ro', uri=True); b = sqlite3.connect(OUT / 'full.sqlite'); a.backup(b); b.close(); a.close(); sp.run(['gzip', '-f', str(OUT / 'full.sqlite')], check=True)
        (OUT / 'schema.txt').write_text('\n'.join(str(x[0]) for x in store('select sql from sqlite_master')))
    out('dump', name=name, known=len(rows), keyed=len(keyed), files=len(files), failing=sorted({r[1] for r in rows if r[4] == 'fail' and r[5] == 'current'}), stored=os.stat(G / 'store.sqlite').st_size >> 20)
def rest():
    span = 60 if PILOT else 600; t0 = time.time(); a = {x[0]: x for x in ours()}; c0 = cpu(); seen = []
    while time.time() - t0 < span:
        time.sleep(10); b = busy()
        if b: seen.append((round(time.time() - t0), b))
    b = {x[0]: x for x in ours()}; r = runs(int(t0 * 1000))
    out('rest', seconds=span, runs=[(round(x[1] / 1000 - t0), x[3], [f['path'] for f in json.loads(x[4])][:5], len(json.loads(x[4]))) for x in r], pending=seen[:20], machine_cpu=round(cpu() - c0, 1),
        squeal_cpu=[(x[1][:90], round(x[2] - (a[p][2] if p in a else 0), 1), x[3]) for p, x in b.items()])
# ---- hooks, as Claude Code calls them
H = P(os.environ['HOME']); session = str(uuid.uuid4()); plugin = next(iter(H.glob('.claude/plugins/cache/hearsay/squeal/*/hooks/hooks.json')), None); plugin = plugin and plugin.parent.parent
def event(kind, file, tool='Read', old='', new=''):
    change = dict(file_path=str(W / file), old_string=old, new_string=new); data = dict(cwd=str(W), session_id=session, hook_event_name=kind, transcript_path='/dev/null')
    if kind == 'SessionStart': data['source'] = 'startup'
    if kind == 'PreToolUse': data.update(tool_name='Edit', tool_input=change)
    if kind == 'PostToolBatch': data['tool_calls'] = [dict(tool_name=tool, tool_use_id=str(uuid.uuid4()), tool_input=change if tool == 'Edit' else dict(file_path=str(W / file)))]
    env = {**os.environ, 'CLAUDE_PLUGIN_ROOT': str(plugin), 'CLAUDE_PROJECT_DIR': str(W)}; p = None; t = now()
    # As Claude Code: a command with args starts without a shell, a command alone goes through one. The waiter (asyncRewake) wakes an idle session only.
    for where in (plugin / 'hooks/hooks.json', H / '.claude/settings.json'):
        for group in (json.loads(where.read_text()).get('hooks', {}).get(kind, []) if where.exists() else []):
            for h in group['hooks']:
                if h.get('asyncRewake') or p is not None: continue
                put = lambda a: a.replace('${CLAUDE_PLUGIN_ROOT}', str(plugin))
                p = sp.run([put(h['command']), *map(put, h['args'])] if 'args' in h else ['/bin/sh', '-c', h['command']], cwd=W, env=env, input=json.dumps(data), text=True, capture_output=True)
    assert p is not None or kind in ('PreToolUse',), f'no hook for {kind}'
    if p is None: return '', 0
    took = now() - t
    text = (p.stdout + '\n' + p.stderr).strip().replace('\\n', '\n')
    with open(OUT / 'hooks.txt', 'a') as f: f.write(f'--- {time.time():.1f} {kind} {tool} {file} rc {p.returncode} {took:.3f}\n{text}\n')
    hook_times.append(took); return text, took
hook_times = []
def result(path, title, since, want):
    w = store('select id from worktrees where root=?', str(W))[0][0]
    r = store("select r.outcome,r.recorded_at,r.run_id from results r join checks c on c.id=r.check_id where r.worktree_id=? and c.test_path=? and c.kind='test' and instr(c.full_name,?)>0 and r.recorded_at>=? order by r.recorded_at", w, path, title, since)
    if not r:
        r = store("select k.outcome,max(t.at),r.run_id from known_states k join checks c on c.id=k.check_id join test_file_keys n on n.worktree_id=k.worktree_id and n.project=c.project and n.path=c.test_path join results r on r.check_id=c.id and r.key=n.key and r.outcome=k.outcome join transitions t on t.worktree_id=k.worktree_id and t.check_id=c.id and t.to_outcome=k.outcome and t.at>=? where k.worktree_id=? and k.validity='current' and n.pending is null and c.test_path=? and c.kind='test' and instr(c.full_name,?)>0 group by c.id", since, w, path, title)
    return next((x for x in r if x[0] == want), None)
def edit(name, broken, settle=360, limit=900):
    f, good, bad, test, title, reach = PAIRS[name]; sign = '//'; p = W / f; x = p.read_text(); a, b = (good, bad) if broken else (bad, good); assert x.count(a) == 1, (f, a, x.count(a))
    y = x.replace(a, b) + ('' if broken else f'{sign} fix {label} {name}\n'); event('PreToolUse', f, old=a, new=b); c0 = cpu(); n0 = len(hook_times); before = status(); counts = before.get('testFileCounts', {}); open0 = counts.get('pending', -1); ph = before.get('testFilesByPhase', {})
    since = int(time.time() * 1000); t = now(); p.write_text(y); word = 'FAIL  ' if broken else 'PASS  '; want = 'fail' if broken else 'pass'; got = told = named = None
    texts = [event('PostToolBatch', f, 'Edit', a, b)[0]]
    while now() - t < limit:
        x = texts[-1]; hit = any(word in l and title in l and test in l for l in x.splitlines())
        if hit and told is None: told = now() - t
        if named is None and any(word in l and test in l for l in x.splitlines()): named = now() - t
        if got is None:
            r = result(test, title, since, want)
            if r: got = now() - t, (r[1] - since) / 1000
        if got and told: break
        if got and now() - t > got[0] + 120: break
        time.sleep(.5); texts.append(event('PostToolBatch', f)[0])
    done = None
    while settle and now() - t < settle + (told or 0):
        if busy(): done = None
        else:
            done = done or now() - t
            if now() - t - done > 5: break
        time.sleep(2)
    r = runs(since); n = [len(json.loads(q[4])) for q in r]; heads = sorted({l.strip()[:150] for q in texts for l in q.splitlines() if re.search(r'^\s*(FAIL|PASS)  ', l)})
    out('edit', name=name, reach=reach, file_named=named and round(named, 1), broken=broken, pending_before=open0, phases_before=ph, counts_before=counts, pending_after=busy(), result=got and round(got[0], 1), stamped=got and round(got[1], 1), told=told and round(told, 1), settled=done and round(done, 1), runs=n[:12], cpu=round(cpu() - c0), hooks=len(hook_times) - n0, hook_max=round(max(hook_times[n0:]), 2), hook_mid=round(sorted(hook_times[n0:])[(len(hook_times) - n0) // 2], 2), heads=heads[:6], heads_n=len(heads))
def edits():
    keep = {q[0]: (W / q[0]).read_text() for q in PAIRS.values()}
    x, took = event('SessionStart', 'src/core/store/paths.ts'); out('session', took=round(took, 2), text=x[:600]); time.sleep(5)
    for n in PAIRS:
        for broken in (True, False):
            if time.time() > DEADLINE - 1000: out('no-time', name=n, broken=broken); continue
            many = n.startswith('many'); edit(n, broken, settle=0 if many else 360)
    for f, x in keep.items(): (W / f).write_text(x)
    out('restored', git=sp.run(['git', 'status', '--short'], capture_output=True, text=True).stdout)
def end():
    dump('end'); n, l = left()
    d = ours(); size = sum(f.stat().st_size for f in G.rglob('*') if f.is_file()) >> 20
    t = now(); p = cli('stop'); out('end', files=n, without_result=l, store_mb=size, stop=round(now() - t, 1), stop_rc=p.returncode, daemon=[(x[1][:80], x[3]) for x in d if 'daemon' in x[1] or 'serve' in x[1]]); time.sleep(3); out('after_stop', left=[x[1][:90] for x in ours()])
    if (G / 'logs').exists(): shutil.copytree(G / 'logs', OUT / 'logs')
def again():
    """Start on the store that a full run left."""
    t0 = time.time(); p = cli('start'); listed = None
    while time.time() - t0 < 900:
        time.sleep(3); s = status(); c = s.get('testFileCounts') or {}; ph = s.get('testFilesByPhase') or {}
        if s.get('testFilesListed') and listed is None: listed = round(time.time() - t0)
        if listed and not c.get('pending') and not ph.get('running') and not ph.get('queued') and c.get('current', 0) > 2000 and all(x[2] for x in runs(int(t0 * 1000))): break
    out('again', took=round(time.time() - t0), listed=listed, counts=c, phases=ph, runs=[(x[3], len(json.loads(x[4]))) for x in runs(int(t0 * 1000))], says=(p.stdout + p.stderr)[-300:])
def cases():
    """CASES: name:b|f:pause before,..."""
    keep = {q[0]: (W / q[0]).read_text() for q in PAIRS.values()}; trace = P('/home/user/trace.log')
    x, took = event('SessionStart', 'src/core/store/paths.ts'); out('session', took=round(took, 2), text=x[:300])
    for c in os.environ['CASES'].split(','):
        n, how, pause = c.split(':'); time.sleep(float(pause))
        if how == 'b':
            end_at = now() + 300
            while now() < end_at:
                s = status(); c0 = s.get('testFileCounts') or {}; ph = s.get('testFilesByPhase') or {}
                if c0.get('current', 0) > 2000 and not c0.get('pending') and not ph.get('running') and not ph.get('queued'): break
                time.sleep(3)
        with trace.open('a') as f: f.write(f'{int(time.time() * 1000)} ==== {c}: file saved\n')
        edit(n, how == 'b', settle=0, limit=400)
        with trace.open('a') as f: f.write(f'{int(time.time() * 1000)} ==== {c}: told\n')
    for f, x in keep.items(): (W / f).write_text(x)
def series():
    """SERIES: name:b|f,... one edit each STEP seconds, whatever the last one still does. The work left before each, and at the end."""
    trace = P('/home/user/trace.log'); step = 170; begin = int(time.time() * 1000)
    x, took = event('SessionStart', 'src/core/store/paths.ts'); out('session', took=round(took, 2), text=x[:300])
    t0 = time.time() + 30; plan = os.environ['SERIES'].split(','); c0 = cpu()
    def due(n):
        c = status().get('testFileCounts') or {}; total, l = left(); out('due', n=n, at_s=round(time.time() - t0), cpu=round(cpu() - c0), counts=c, without_result=len(l), pending=sum(q is not None for _, _, q in l))
        with trace.open('a') as f: f.write(f'{int(time.time() * 1000)} ==== {NAME} due before {n}: {len(l)}\n')
    for n, c in enumerate(plan):
        time.sleep(max(0, t0 + n * step - 5 - time.time())); due(n); name, how = c.split(':'); time.sleep(max(0, t0 + n * step - time.time()))
        with trace.open('a') as f: f.write(f'{int(time.time() * 1000)} ==== {NAME} {c}: file saved\n')
        edit(name, how == 'b', settle=0, limit=step - 15)
        with trace.open('a') as f: f.write(f'{int(time.time() * 1000)} ==== {NAME} {c}: told\n')
    time.sleep(max(0, t0 + len(plan) * step - 5 - time.time())); due(len(plan))
    rows = []; done = {}; kept = {}
    for i, a, b, state, files in runs(begin):
        try: r = json.loads((G / 'runs' / i / 'report.json').read_text())['report']; fin = [f['path'] for f in r.get('completedFiles') or []]
        except (OSError, ValueError, KeyError, TypeError): fin = None
        saved = [q[0] for q in store('select distinct c.test_path from results r join checks c on c.id=r.check_id where r.run_id=?', i)]
        rows.append(dict(id=i, start=round(a / 1000 - t0, 1), end=b and round(b / 1000 - t0, 1), state=state, files=[f['path'] for f in json.loads(files)], finished=fin, saved=saved))
        for f in fin or []: done[f] = done.get(f, 0) + 1
        for f in saved: kept[f] = kept.get(f, 0) + 1
    (OUT / 'series.json').write_text(json.dumps(rows)); (OUT / 'left.json').write_text(json.dumps(left()[1]))
    out('series', runs=len(rows), planned=sum(len(r['files']) for r in rows), finished=sum(done.values()), files_finished=len(done), finished_again=sum(v - 1 for v in done.values()), saved=sum(kept.values()), files_saved=len(kept), cpu=round(cpu() - c0), no_report=sum(r['finished'] is None for r in rows))
def one_start(name, tree):
    """One daemon start in `tree`: what runs again until nothing waits, and why."""
    trace = P('/home/user/trace.log')
    with trace.open('a') as f: f.write(f'{int(time.time() * 1000)} ==== {NAME} {name}: start\n')
    os.chdir(tree); t0 = time.time(); c0 = cpu(); p = cli('start'); why = {}; calm = None; listed = None
    while time.time() - t0 < 1500:
        time.sleep(2); s = status(); c = s.get('testFileCounts') or {}; ph = s.get('testFilesByPhase') or {}; r = runs(int(t0 * 1000))
        if s.get('testFilesListed') and listed is None: listed = round(time.time() - t0)
        for q in r:
            for f in json.loads(q[4]):
                if f['path'] not in why and len(why) < 40: why[f['path']] = cli('why', f['path']).stdout[-1800:]
        idle = listed and not c.get('pending') and not ph.get('running') and not ph.get('queued') and c.get('current', 0) > 2000 and all(x[2] for x in r)
        calm = (calm or time.time()) if idle else None
        if calm and time.time() - calm > 45: break
    rows = []
    for i, a, b, state, files in runs(int(t0 * 1000)):
        saved = [q[0] for q in store('select distinct c.test_path from results r join checks c on c.id=r.check_id where r.run_id=?', i)]
        rows.append(dict(start=round(a / 1000 - t0), end=b and round(b / 1000 - t0), state=state, files=[f['path'] for f in json.loads(files)], saved=saved))
    (OUT / f'{name}.json').write_text(json.dumps(dict(runs=rows, why=why)))
    out('start', name=name, seconds=round(time.time() - t0), listed=listed, counts=c, phases=ph, cpu=round(cpu() - c0), runs=[(len(x['files']), len(x['saved'])) for x in rows], says=(p.stdout + p.stderr)[-200:])
    with trace.open('a') as f: f.write(f'{int(time.time() * 1000)} ==== {NAME} {name}: calm\n')
    q = cli('stop'); out('stop', rc=q.returncode); time.sleep(5)
def starts():
    for name in ('first', 'second', 'third'): one_start(name, W)
    w2 = W.parent / 'w2'
    if not w2.exists():
        sp.run(['git', 'worktree', 'add', '-q', '--detach', str(w2)], check=True, cwd=W)
        x = sp.run(['pnpm', 'install', '--frozen-lockfile', '--offline'], cwd=w2, capture_output=True, text=True); out('worktree', rc=x.returncode, says=x.stdout[-200:])
    for name in ('worktree', 'worktree-again'): one_start(name, w2)
bad = 0
for ph in phases:
    try: globals()[ph]()
    except Exception as e:
        import traceback; bad = 1; out('ERROR', phase=ph, error=traceback.format_exc()[-900:])
peak['stop'] = True; print('MEASURE-DONE', flush=True); sys.exit(bad)

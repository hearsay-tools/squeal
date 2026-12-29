"""One clean side. As in 19c50fb18e: real Claude hooks, Read every 500 ms, no idle waiter."""
import json, os, re, sqlite3, subprocess as sp, sys, time, uuid
from pathlib import Path as P
sys.path.insert(0, str(P(__file__).parent))
from pairs import PAIRS
import readable

side, mode, group, number, dest = sys.argv[1:]
W = P.cwd()
G = W / '.git/squeal'
B = W.parent / 'bundle'
plugin = B / 'plugins/claude-code'
cli = (['node', '--disable-warning=ExperimentalWarning', str(plugin / 'dist/cli/squeal.mjs')]
       if side == 'stable' else [str(B / 'bin/squeal')])
session = str(uuid.uuid4())
now = time.monotonic
ms = lambda: time.time_ns() // 1000000
start = ms()
rows = []

def out(step, **values):
    row = dict(side=side, mode=mode, group=group, round=int(number), step=step, at=ms(), **values)
    with (P(dest) / 'steps.jsonl').open('a') as f:
        print(json.dumps(row), file=f)
    print(step, json.dumps(values)[:640], flush=True)

def run(cmd, **opts):
    return sp.run(cmd, text=True, capture_output=True, timeout=100, **opts)

def store(query, *args):
    db = G / 'store.sqlite'
    if not db.exists(): return []
    c = sqlite3.connect(db.as_uri() + '?mode=ro', uri=True, timeout=3)
    try: return c.execute(query, args).fetchall()
    finally: c.close()

def status():
    p = run([*cli, 'status', '--json'])
    try: s = json.loads(p.stdout)
    except ValueError: return dict(rc=p.returncode)
    return dict(counts=s.get('testFileCounts') or {}, phases=s.get('testFilesByPhase') or {},
                revision=s.get('revision'), listed=s.get('testFilesListed'))

def event(kind, file, tool='Read', old='', new=''):
    change = dict(file_path=str(W / file), old_string=old, new_string=new)
    data = dict(cwd=str(W), session_id=session, hook_event_name=kind, transcript_path='/dev/null')
    if kind == 'SessionStart': data['source'] = 'startup'
    if kind == 'PreToolUse': data.update(tool_name='Edit', tool_input=change)
    if kind == 'PostToolBatch':
        data['tool_calls'] = [dict(tool_name=tool, tool_use_id=str(uuid.uuid4()),
            tool_input=change if tool == 'Edit' else dict(file_path=str(W / file)))]
    env = {**os.environ, 'CLAUDE_PROJECT_DIR': str(W)}
    if side == 'stable':
        env['CLAUDE_PLUGIN_ROOT'] = str(plugin)
        hook = json.loads((plugin / 'hooks/hooks.json').read_text())['hooks'][kind][0]['hooks'][0]
        cmd = [s.replace('${CLAUDE_PLUGIN_ROOT}', str(plugin)) for s in [hook['command'], *hook['args']]]
    else:
        cmd = [*cli, 'hook', 'claude-code', re.sub('([A-Z])', r'-\1', kind).lower()[1:]]
    p = run(cmd, env=env, input=json.dumps(data))
    end = now()
    return end, p.returncode, (p.stdout + '\n' + p.stderr).replace('\\n', '\n')

def active():
    return store('select started_at,json_array_length(test_files) from runs where started_at>=? and ended_at is null and json_array_length(test_files)>1', start)

def load(file, a, b, limit=120):
    # Rust inserts its runs only at completion. Require a live group, then
    # corroborate the overlap from timestamps after the group is written.
    until = now() + limit
    while True:
        event('PreToolUse', file, old=a, new=b)
        snap = status()
        c = snap.get('counts', {})
        waiting = c.get('pending', 0) + c.get('unknown', 0)
        live = snap.get('phases', {}).get('running', 0)
        if (live > 4 and c.get('pending', 0)) or now() >= until:
            return dict(**snap, waiting=waiting, open=live)
        time.sleep(4)

def hear(file, test, title, a, b, t, limit):
    hooks = []
    while now() - t < limit:
        before = now()
        end, rc, text = event('PostToolBatch', file, 'Read' if hooks else 'Edit', a, b)
        heads = [m[1] for l in text.splitlines() if test in l and title in l
                 and (m := re.search(r'\b(FAIL|PASS)  ', l))]
        hooks.append([round(before-t, 3), round(end-t, 3), rc, heads])
        # Never filter for the desired answer. Wrong answers must stop the clock too.
        if heads: return dict(told=round(end-t, 3), heard=heads, hooks=hooks)
        time.sleep(.5)
    return dict(told=None, heard=[], hooks=hooks)

def change(name, broken, idx):
    file, good, bad, test, title, reach = PAIRS[name]
    a, b = (good, bad) if broken else (bad, good)
    text = P(file).read_text()
    assert text.count(a) == 1, name
    # Keep both writes novel, even when a series repeats the same case.
    y = text.replace(a, b) + ('' if broken else f'// fix p1 {name} {idx}\n')
    return file, a, b, y

def edit(name, broken, idx):
    file, a, b, y = change(name, broken, idx)
    test, title, reach = PAIRS[name][3:]
    snap = load(file, a, b, 0 if mode in ('steady','short') else 120)
    # Twelve natural timing pairs and twelve pairs with late returns. Force the
    # 2-second race at the end of one cancelled run, not the next edit run.
    if int(number) > 12 and name == 'one' and not broken:
        P('/tmp/own-late').touch()
    stamp = ms(); t = now(); P(file).write_text(y)
    row = dict(name=name, broken=broken, index=idx, reach=reach, write=stamp, **snap)
    out('write', **row)
    reader = None if mode == 'short' else readable.start(cli, run, test, dest, idx, stamp)
    row.update(hear(file, test, title, a, b, t, 130))
    row['saved'] = store('''select r.recorded_at-?, r.outcome from results r join checks c on c.id=r.check_id
              where c.test_path=? and c.kind='test' and instr(c.full_name,?)>0 and r.recorded_at>=?
              order by r.recorded_at''', stamp, test, title, stamp)
    if reader: reader.join(40)
    rows.append(row)
    out('edit', **row)

def trace(row):
    test, title = PAIRS[row['name']][3:5]
    t = row['write']
    runs = store('''select started_at, ended_at, end_state, revision, json_array_length(test_files),
              instr(test_files,?)>0 from runs where started_at>=? and (ended_at is null or ended_at>=?)
              and started_at<=? order by started_at''', test, start, t, t + (row['told'] or 130)*1000)
    # Result timestamps explain delays. They never substitute for a delivered hook.
    marks = store('''select r.recorded_at-?, r.outcome from results r join checks c on c.id=r.check_id
              where c.test_path=? and c.kind='test' and instr(c.full_name,?)>0 and r.recorded_at between ? and ?
              order by r.recorded_at''', t, test, title, t, t + (row['told'] or 130)*1000)
    row['overlap'] = any(a < t and (not b or b > t) for a,b,_,_,n,_ in runs if n>4)
    out('trace', index=row['index'], overlap=row['overlap'], marks=marks,
        runs=[[a-t, b and b-t, state, rev, n, hit] for a,b,state,rev,n,hit in runs])

def verify(row):
    name = row['name']; test, title = PAIRS[name][3:5]
    file, _, _, y = change(name, row['broken'], row['index'])
    P(file).write_text(y)
    report = W.parent / 'plain.json'
    p = run(['pnpm', 'exec', 'vitest', 'run', test, '--reporter=json', '--outputFile='+str(report)])
    suites = json.loads(report.read_text())['testResults']; report.unlink()
    assert len(suites) == 1 and suites[0]['name'].endswith(test)
    checks = suites[0]['assertionResults']
    only, = [c['status'] for c in checks if title in c['fullName']]
    want = {'failed':'FAIL', 'passed':'PASS'}[only]
    assert (p.returncode, want) == ((1, 'FAIL') if row['broken'] else (0, 'PASS'))
    wrong = sum(answer != want for answer in row['heard'])
    out('plain', index=row['index'], expected=want, wrong=wrong, tests=len(checks),
        failures=sum(c['status']=='failed' for c in checks))
    live = row['waiting'] and row['open'] > 4 and row['overlap']
    return not wrong and row['told'] and (mode in ('steady','short') or live)

def ready():
    p = run([*cli, '--version'])
    assert {'stable':'0.1.812','line247':'0.2.0-beta.247','new':'0.2.0-beta.247'}[side] in p.stdout
    if mode == 'warm':
        assert store('select id from worktrees where root=?', str(W))
    out('start', rc=run([*cli, 'start']).returncode)
    time.sleep(3)
    deadline = now() + 260
    while now() < deadline:
        time.sleep(4); s = status(); c = s.get('counts', {})
        if s.get('listed') and (mode != 'warm' or c.get('current',0) > 2000 and not active()): break
    out('ready', **s)
    assert s.get('listed') and (mode != 'warm' or c.get('current',0) > 2000)
    out('session', rc=event('SessionStart', 'src/core/store/paths.ts')[1])
    if mode == 'warm':
        # Otherwise the first break would meet an idle daemon. No forced test run.
        p = P('src/core/lint/provider/pnpm.ts')
        p.write_text(p.read_text()+'// prime background checks\n')
        event('PostToolBatch', str(p), 'Edit', '', '// prime background checks')

def completions(begin):
    # Count distinct files in the window, not tests, launches or repetitions.
    # Report both Vitest completions and the files whose results survived.
    timed = store('''select id, started_at, ended_at, json_array_length(test_files), log_dir
                  from runs where ended_at>=? and ended_at<? order by ended_at''', begin, begin+1800000)
    targets = {p[3] for p in PAIRS.values()}
    done = set(); kept = set(); other = set(); missing = 0
    for rid, a, b, n, log in timed:
        saved = {p for p, in store('select distinct test_path from checks c join results r on c.id=r.check_id where r.run_id=?',rid)}
        completed = None
        for path in (G / 'runs' / rid / 'report.json', P(log) / 'report.json'):
            if not path.is_file(): continue
            report = json.loads(path.read_text()).get('report') or {}
            if 'completedFiles' in report:
                completed = {f['path'] for f in report['completedFiles']}
                break
        if n>4:
            if completed is None: missing += 1
            done.update((completed or set()) - targets)
            kept.update(saved - targets)
        other.update(saved - targets)
        out('batch', launch=a-begin, end=b-begin, files=n, saved=len(saved),
            finished=None if completed is None else len(completed))
    out('series', begin=begin, seconds=1800, missing_reports=missing,
        finished=len(done), saved=len(kept), all_non_target_saved=len(other))

def series():
    # A steady stream must not slip later when answers are slow or nothing runs.
    zero = now()+30
    plan = ['few-1','some-1','one','some-2','few-1','some-1']
    for name in (plan[:3] if mode == 'short' else plan):
        for broken in (True,False):
            time.sleep(max(0, zero+len(rows)*150-now()))
            edit(name,broken,len(rows))
    if mode == 'short':
        time.sleep(max(0, zero+900-now()))
        # Same next source file as the 30-minute series, just a comment to
        # end the last group. Exclude all work launched after this boundary.
        p = P(PAIRS['some-2'][0]); p.write_text(p.read_text()+'// end interval\n')
        out('boundary',begin=rows[0]['write'],end=ms())
        event('PostToolBatch',str(p),'Edit','','// end interval')
        time.sleep(37)
        return
    time.sleep(max(0, zero+1800+10-now()))
    completions(rows[0]['write'])

def pairs():
    names = {'left':['few-1','some-1'], 'right':['some-2','one']}[group]
    for name in names:
        for broken in (True, False):
            time.sleep(135 if mode == 'warm' else 30)
            edit(name, broken, len(rows))

def main():
    keep = {f:P(f).read_text() for f,*_ in PAIRS.values()}
    try:
        ready()
        import detail
        reports = detail.observe(store, G, side, P(dest))
        if mode == 'short': detail.sample_keys(store, P(dest), start)
        if mode in ('steady','short'): series()
        else: pairs()
        # A concurrent background group can still be open when the last hook returns.
        last = rows[-1]['write']
        for _ in range(24):
            if store('select 1 from runs where started_at between ? and ? and (ended_at is null or ended_at>?) and json_array_length(test_files)>4', start, last-1, last): break
            time.sleep(3)
        for row in rows: trace(row)
        detail.selected(store, start, reports, out)
    finally:
        readable.logs(dest,G,start)
        rc = run([*cli, 'stop']).returncode; out('stop', rc=rc); time.sleep(4)
    for file, text in keep.items(): P(file).write_text(text)
    valid = [verify(row) for row in rows]
    assert rc == 0 and all(valid)

try: main()
except Exception as error:
    import traceback
    out('error', kind=type(error).__name__, lines=[q.lineno for q in traceback.extract_tb(error.__traceback__)])
    sys.exit(1)

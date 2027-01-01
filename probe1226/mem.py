"""PROBE BRANCH ONLY (032-706). mem.py <out> <trees>x<files>x<tests> <rounds> <name>=<program>[,UNREAD=s][,REST=s]... : what the decoded results cost a daemon in memory,
and what a turn costs its agent. One store for all builds: each has its own daemon on the same worktrees. RssAnon of the whole daemon process."""
import uuid
src = open(__file__.replace('mem.py', 'rig.py')).read().split('\nout.mkdir(')[0]
import sys
size = sys.argv[2]; sys.argv[2] = 'node'
exec(compile(src, 'rig.py', 'exec'))
TREES, NFILES, NTESTS = (int(x) for x in size.split('x'))
roots = [one] + [B / f't{i:02}' for i in range(1, TREES)]; names = [f'test/set{i:02}.test.mjs' for i in range(NFILES)]
KIND = {'SessionStart': 'session-start', 'PostToolBatch': 'post-tool-batch', 'UserPromptSubmit': 'user-prompt-submit', 'Stop': 'stop'}
def daemon():
    p = [k for k, v in procs().items() if v[0] == 'daemon']
    return max(p, key=rss) if p else None
def rss(pid):
    with contextlib.suppress(OSError, AttributeError): return int(re.search(r'RssAnon:\s+(\d+)', Path(f'/proc/{pid}/status').read_text()).group(1)) / 1024
    return 0
def hook(pack, w, sid, event, **data):
    data |= {'cwd': str(w), 'hook_event_name': event}; data['session' + '_id'] = sid
    at = time.monotonic(); p = sp.run([pack / 'bin/squeal', 'hook', 'claude-code', KIND[event]], cwd=w, input=json.dumps(data), capture_output=True, text=True, timeout=20, env=dict(env, CLAUDE_PLUGIN_ROOT=str(pack), CLAUDE_PROJECT_DIR=str(w)))
    return round((time.monotonic() - at) * 1000), (p.stdout + p.stderr).strip()
def fixture():
    shutil.rmtree(B, ignore_errors=True)
    for d in (H / '.config/squeal', B / 'tmp', B / 'run', one / 'src', one / 'test'): d.mkdir(parents=True)
    (B / 'run').chmod(0o700)
    (one / '.gitignore').write_text('node_modules/\n'); (one / 'package.json').write_text(json.dumps(dict(name='memory', private=True, type='module')))
    (one / 'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='demo', include=['test/*.test.mjs'])], coverage=dict(enabled=False), lint=dict(enabled=False))))
    text = ''
    for i in range(120):
        m = f'library-of-shared-test-fixtures-for-the-weekly-orders-part-{i:03}.mjs'; text += f"import '../src/{m}';\n"; (one / 'src' / m).write_text(f'export function adjust{i}(q) {{ return q > 0 ? q * {i} : 0; }}\n')
    for k, n in enumerate(names): (one / n).write_text(text + f"import test from 'node:test';\nfor (let i = 0; i < {NTESTS}; i++) test('stock level in warehouse {k}, aisle ' + i, () => {{}});\n")
    run('git', 'init', '-q', '-b', 'main'); run('git', 'add', '.'); run('git', 'commit', '-qm', 'stock')
    for w in roots[1:]: run('git', 'worktree', 'add', '-q', '--detach', w)
    for w in roots: (w / 'node_modules').mkdir()
import threading
class Top(threading.Thread):
    """The highest RssAnon of the daemon, read every 20 ms: of its whole life, and from a moment on."""
    def __init__(t): super().__init__(daemon=True); t.whole = t.since = 0; t.ends = False; t.start()
    def run(t):
        pid = None
        while not t.ends:
            pid = pid or daemon()
            if pid: m = rss(pid); t.whole = max(t.whole, m); t.since = max(t.since, m)
            time.sleep(.02 if pid else .2)
SETTINGS = Path('/home/runner/keep-settings')
def median(v): v = sorted(v); return v[len(v) // 2]
def start(pack, **more):
    env.update(more)
    for w in roots: run(pack / 'bin/squeal', 'start', ok=False, cwd=w)
    for w in roots:
        end = time.monotonic() + 300; c = None
        while time.monotonic() < end:
            with contextlib.suppress(ValueError, KeyError):
                c = json.loads(run(pack / 'bin/squeal', 'status', '--json', ok=False, cwd=w))['testFileCounts']['current']
                if c == NFILES: break
            run(pack / 'bin/squeal', 'run', 'tests', *names, '--wait', '200000', ok=False, cwd=w)
        if c != NFILES: raise SystemExit(f'{w.name}: {c} of {NFILES} files are current')
def stop(pack):
    for w in roots: run(pack / 'bin/squeal', 'stop', ok=False, cwd=w)
    end = time.monotonic() + 30
    while time.monotonic() < end and daemon(): time.sleep(.2)
def bench(label, pack, more, rnd):
    shutil.rmtree(SETTINGS, ignore_errors=True); SETTINGS.mkdir()
    for k, v in more.items(): (SETTINGS / k).write_text(v)
    top = Top(); start(pack); calm(2); pid = daemon(); first = round(top.whole); top.since = 0; r = dict(build=label, round=rnd, size=size, calm=round(rss(pid)))
    s = [(w, str(uuid.uuid4())) for w in roots]; said = 0
    for w, i in s: hook(pack, w, i, 'SessionStart', source='startup')
    def each(event, gap=0, **data):
        nonlocal said; ms = []
        for w, i in s:
            t, text = hook(pack, w, i, event, **data); ms.append(t); said += bool(text); time.sleep(gap)
        return ms
    prompt = lambda: each('UserPromptSubmit', prompt='go on')
    tool = lambda: each('PostToolBatch', tool_calls=[dict(tool_name='Read', tool_use_id='x', tool_input=dict(file_path='package.json'))])
    halt = lambda: each('Stop', stop_hook_active=False)
    # Ordinary turns, in all worktrees at once: a prompt, three tool calls a few seconds apart, a Stop.
    p, t, h, high = [], [], [], 0
    for lap in range(4):
        a = prompt(); b = []
        for _ in range(3): b += tool(); time.sleep(1)
        high = max(high, rss(pid)); c = halt()
        if lap: p += a; t += b; h += c
        time.sleep(2)
    r |= dict(prompt=median(p), tool=median(t), stop=median(h), stop_most=max(h), working=round(high)); at = time.monotonic(); r['after'] = {}
    for wait in (2, 15, 35, 75):       # nobody works: a commit of one session's contact comes now and then, as from any other agent
        while time.monotonic() - at < wait: time.sleep(.2)
        hook(pack, *s[0], 'UserPromptSubmit', prompt='x'); hook(pack, *s[0], 'Stop', stop_hook_active=False); time.sleep(1); r['after'][wait] = round(rss(pid))
    prompt(); r['stop_without_a_tool'] = median(halt()); time.sleep(3)
    prompt(); tool(); time.sleep(25); v = halt(); r |= dict(stop_25s_after_the_last_tool=median(v), most=max(v))
    top.ends = True; r |= dict(highest_start=first, highest_work=round(top.since), highest=round(top.whole)); 
    if rnd == 0: time.sleep(90); r['after90_without_any_hook'] = round(rss(pid))
    seen = {k: (SETTINGS / f'seen-{k}').exists() for k in more}
    if not all(seen.values()): raise SystemExit(f'{label}: the daemon did not read {seen}')
    r['messages'] = said; say(json.dumps(r))
    with open(out / 'mem.ndjson', 'a') as f: f.write(json.dumps(r) + '\n')
    assert pid == daemon(), 'another daemon'; stop(pack)
out.mkdir(parents=True, exist_ok=True); fixture(); say('made', size)
cases = []
for name, program in builds:
    path, *opts = program.split(','); cases.append((name, Path(path), {f'PROBE_{k}': v for k, v in (o.split('=') for o in opts)}))
start(cases[0][1]); stop(cases[0][1]); say('loaded')
say(sql("select count(distinct worktree_id),count(*) from known_states"))
for r in range(rounds):
    for c in (cases if r % 2 == 0 else cases[::-1]): bench(*c, r)

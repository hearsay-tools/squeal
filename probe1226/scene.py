"""PROBE BRANCH ONLY (032-1376, 032-706). scene.py <out> <shape> <rounds> <name>=<program>... : what a hook of Claude Code costs the agent and the daemon.
Two scenes on the worktree of rig.py: ten commits with fifty tool calls beside running tests, then single hooks on a calm daemon, with and without news."""
import uuid
src = open(__file__.replace('scene.py', 'rig.py')).read().split('\nout.mkdir(')[0]
exec(compile(src, 'rig.py', 'exec'))
_run = run
def run(*a, **k): return _run('/usr/bin/git' if a[0] == 'git' else a[0], *a[1:], **k)
def slow_git(ms):
    """Each Git call of a daemon takes this much longer, as on a disk or a repository that is slower. No processor time."""
    (H / 'git').write_text(f'#!/bin/sh\n/bin/sleep {ms / 1000}\necho >> {B}/git-calls\nexec /usr/bin/git "$@"\n'); (H / 'git').chmod(0o755)
KIND = {'SessionStart': 'session-start', 'PreToolUse': 'pre-tool-use', 'PostToolBatch': 'post-tool-batch', 'UserPromptSubmit': 'user-prompt-submit', 'Stop': 'stop'}

class Session:
    def __init__(s, program):
        s.id, s.sq = str(uuid.uuid4()), program.split()
        s.pack = Path(s.sq[0]).parent.parent if len(s.sq) == 1 else Path(s.sq[-1]).parent.parent.parent
        s.env = dict(env, CLAUDE_PLUGIN_ROOT=str(s.pack), CLAUDE_PROJECT_DIR=str(one))
    def hook(s, event, **data):
        name = KIND[event]
        cmd = [s.sq[0], 'hook', 'claude-code', name] if len(s.sq) == 1 else ['node', '--disable-warning=ExperimentalWarning', str(s.pack / f'dist/{name}.mjs')]
        data |= {'cwd': str(one), 'hook_event_name': event}
        data['session' + '_id'] = s.id
        at = time.monotonic()
        try: p = sp.run(cmd, cwd=one, input=json.dumps(data), capture_output=True, text=True, timeout=8, env=s.env)
        except sp.TimeoutExpired: return 8000, 'CUT'
        return round((time.monotonic() - at) * 1000), (p.stdout + p.stderr).replace('\\n', '\n').strip()
    def tool(s, name='Read', path='package.json', **more):
        return s.hook('PostToolBatch', tool_calls=[dict(tool_name=name, tool_use_id=str(uuid.uuid4()), tool_input=dict(file_path=str(one / path), **more))])

def seen(): 
    r = sql("select json_extract(value,'$.seen') from meta where key like 'commit-reports:%'")
    return r[0][0] if r else None
def note(**r):
    with open(out / 'hooks.ndjson', 'a') as f: f.write(json.dumps(r) + '\n')
    return r

def commits(s, label, rnd):
    """An agent at work: an edit, a commit, then reads and edits beside the tests that run for them."""
    waits, late, text = [], [], []
    for c in range(10):
        if c % 2: (one / f'src/shared{c % GROUPS:02}.mjs').write_text(f'export const shared = {c % GROUPS}; // commit {rnd} {c}\n')
        else:
            f = one / f'test/f{c * 9 + 1:04}.test.mjs'; f.write_text(f.read_text() + f'// commit {rnd} {c}\n')
        run('git', 'add', '-A'); run('git', 'commit', '-qm', f'commit {c}'); head = run('git', 'rev-parse', 'HEAD'); at = time.monotonic(); got = None
        for k in range(5):
            if k == 2:
                f = one / f'test/f{c * 9 + 2:04}.test.mjs'; f.write_text(f.read_text() + f'// edit {rnd} {c}\n')
                ms, t = s.tool('Edit', f.relative_to(one), old_string='', new_string='//')
            else: ms, t = s.tool('Bash' if k == 0 else 'Read')
            waits.append(ms); text.append(t)
            end = time.monotonic() + GAP
            while time.monotonic() < end:
                if got is None and seen() == head: got = time.monotonic() - at
                time.sleep(.05)
        end = time.monotonic() + 40
        while got is None and time.monotonic() < end:
            if seen() == head: got = time.monotonic() - at
            time.sleep(.05)
        late.append(got and round(got, 2))
    if GIT_MS: say('slow git calls so far', len((B / 'git-calls').read_text().splitlines()) if (B / 'git-calls').exists() else 0)
    lines = [l for t in text for l in t.split('\n') if 'Commit ' in l]
    r = note(scene='commits', build=label, round=rnd, files=FILES, hooks=len(waits), ms=waits, waited=sum(w >= 480 for w in waits), seconds=round(sum(waits) / 1000, 1), report_after=late, commit_lines=len(lines), same_line_twice=len(lines) - len(set(lines)))
    say(json.dumps(r)); say('   ', lines[:3])
    calm()

def steady(s, label, rnd):
    """A commit on a calm worktree, then an edit at each beat for 30 s: when its report comes, and whether it comes before the edits end."""
    for beat in (0, 5, 2, 1):
        late = []
        for c in range(4):
            f = one / f'test/f{c * 9 + 1:04}.test.mjs'; f.write_text(f.read_text() + f'// steady {rnd} {beat} {c}\n'); s.tool('Edit', f.relative_to(one), old_string='', new_string='//')
            run(*s.sq, 'status', '--wait', '60000', f.relative_to(one), ok=False); calm(1)
            run('git', 'add', '-A'); run('git', 'commit', '-qm', f'steady {beat} {c}'); head = run('git', 'rev-parse', 'HEAD'); at = time.monotonic(); got = None; s.tool('Bash'); k = 0; due = at + .3
            while got is None and time.monotonic() - at < 60:
                if beat and time.monotonic() >= due and time.monotonic() - at < 30:
                    f = one / f'test/f{(c * 31 + k * 7) % 900 + 2:04}.test.mjs'; f.write_text(f.read_text() + f'// {beat} {c} {k}\n'); s.tool('Edit', f.relative_to(one), old_string='', new_string='//'); k += 1; due += beat
                if seen() == head: got = time.monotonic() - at
                time.sleep(.05)
            late.append(got and round(got, 2)); calm(1)
        say(json.dumps(note(scene='steady', build=label, round=rnd, files=FILES, beat=beat, report_after=late)))

def busy(s, label, rnd):
    """Edits at each beat from 6 s before a commit to 40 s after it: when its report comes, and whether that is only after the edits end."""
    for beat in (5, 2, 1, .5):
        late, hooks = [], []
        for c in range(4):
            began, k, at, got, head = time.monotonic(), 0, None, None, None
            while got is None and (at is None or time.monotonic() - at < 90):
                now = time.monotonic()
                if (at is None or now - at < 40) and now >= began + k * beat:
                    f = one / f'test/f{(c * 31 + k * 7) % 900 + 2:04}.test.mjs'; f.write_text(f.read_text() + f'// busy {rnd} {beat} {c} {k}\n'); hooks.append(s.tool('Edit', f.relative_to(one), old_string='', new_string='//')[0]); k += 1
                if at is None and time.monotonic() - began >= 6:
                    run('git', 'add', '-A'); run('git', 'commit', '-qm', f'busy {beat} {c}'); head = run('git', 'rev-parse', 'HEAD'); at = time.monotonic(); hooks.append(s.tool('Bash')[0])
                if head and seen() == head: got = time.monotonic() - at
                time.sleep(.05)
            late.append(got and round(got, 2)); calm(1)
        say(json.dumps(note(scene='busy', build=label, round=rnd, files=FILES, git=GIT_MS, beat=beat, report_after=late, hook=sorted(hooks)[len(hooks) // 2], waited=sum(h >= 480 for h in hooks))))

def singles(s, label, rnd):
    """One hook at a time on a calm daemon. news: a test was edited to fail, or to pass again, and its run has ended."""
    def cost(name, act, n, before=lambda i: None):
        ms, cpus, texts = [], [], []
        if PERF:
            pids = ','.join(str(p) for p, v in procs().items() if v[0] == 'daemon')
            rec = sp.Popen(['sudo', 'perf', 'record', '-q', '-F', '1999', '-g', '-o', f"/home/runner/perf-{label}-{name.replace(', ', '-').replace(' ', '_')}.data", '-p', pids]); time.sleep(1)
        for i in range(n):
            before(i); a = cpu()[0]; w, t = act(); time.sleep(.3); b = cpu()[0]; ms.append(w); cpus.append(round((b - a) * 1000)); texts.append(len(t))
        if PERF: sp.run(['sudo', 'pkill', '-INT', 'perf']); rec.wait()
        say(json.dumps(note(scene=name, build=label, round=rnd, files=FILES, ms=sorted(ms), cpu=sorted(cpus), text=texts)))
    def flip(i):
        f = one / f'test/f{i * 11 + 5:04}.test.mjs'; t = f.read_text(); bad = "it('bad', () => { throw new Error('bad'); });\n"
        f.write_text(t.replace(bad, '') if bad in t else t + bad); run(*s.sq, 'status', '--wait', '60000', f.relative_to(one), ok=False); calm(1)
    s.tool(); calm(1)
    cost('tool, no news', s.tool, 10)
    cost('tool, news', s.tool, 8, flip)
    cost('prompt, news', lambda: s.hook('UserPromptSubmit', prompt='go on'), 8, flip)
    cost('stop, news', lambda: s.hook('Stop', stop_hook_active=False), 8, flip)
    cost('stop, no news', lambda: s.hook('Stop', stop_hook_active=False), 5, lambda i: s.hook('UserPromptSubmit', prompt='go on'))

def one_build(label, program, rnd):
    sq = program.split(); run('git', 'reset', '-q', '--hard'); run('git', 'checkout', '-q', '-B', 'main', first); shutil.rmtree(state, ignore_errors=True)
    say('===', label, run(*sq, 'start', ok=False)[-120:])
    say(run(*sq, 'run', '--all', '--wait', '800000', ok=False)[-160:].replace('\n', ' | ')); calm()
    if sql('select count(*) from results') == [(0,)]: raise SystemExit('no test ran')
    s = Session(program); say('start', s.hook('SessionStart', source='startup')[0], 'prompt', s.hook('UserPromptSubmit', prompt='begin')[0]); calm()
    if 'commits' in SCENES: commits(s, label, rnd)
    if 'steady' in SCENES: steady(s, label, rnd)
    if 'busy' in SCENES: busy(s, label, rnd)
    if 'singles' in SCENES: singles(s, label, rnd)
    run(*sq, 'stop', ok=False); end = time.monotonic() + 20
    while time.monotonic() < end and any(v[0] == 'daemon' for v in procs().values()): time.sleep(.2)
    if (state / 'logs').exists():
        slow = [l.split('squeal daemon: ')[1] for p in (state / 'logs').glob('daemon-*.log') for l in p.read_text().splitlines() if 'slow hook' in l]
        say('slow hooks in the log', len(slow)); [print('     ', l) for l in slow[:25]]
        shutil.copytree(state / 'logs', out / f'logs-hooks-{label}-{rnd}', dirs_exist_ok=True)

SCENES = os.environ.get('SCENES', 'commits singles').split(); GAP = next((int(x[6:]) / 1000 for x in SCENES if x.startswith('every=')), 1.5)
GIT_MS = next((int(x[4:]) for x in SCENES if x.startswith('git=')), 0)
out.mkdir(parents=True, exist_ok=True); make(); GIT_MS and slow_git(GIT_MS); first = run('git', 'rev-parse', 'HEAD'); say('made', FILES, 'files')
for r in range(rounds):
    for label, program in (builds if r % 2 == 0 else builds[::-1]): one_build(label, program, r)

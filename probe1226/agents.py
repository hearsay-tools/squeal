"""PROBE BRANCH ONLY (032-706). agents.py <out> <trees>x<files>x<tests> <rounds> <name>=<program>... : three subagents that read, 20 tool calls each, in the first
worktree, beside the main agents of two worktrees, which call 20 tools each. Reads of results are counted by the build (count.py), the daemon's time by /proc/PID/stat."""
__file__ = __file__.replace('agents.py', 'mem.py')
exec(compile(open(__file__).read().split('\nout.mkdir(')[0], 'mem.py', 'exec'))
KIND |= {'PreToolUse': 'pre-tool-use', 'SubagentStart': 'session-start', 'SubagentStop': 'stop', 'SessionEnd': 'session-end'}
DECODES = Path('/home/runner/decodes')
def reads(): return [int(l.split()[0]) for l in DECODES.read_text().splitlines()] if DECODES.exists() else []
def seconds(pid): f = Path(f'/proc/{pid}/stat').read_text().rsplit(')', 1)[1].split(); return (int(f[11]) + int(f[12])) / 100, (int(f[13]) + int(f[14])) / 100
def bench(label, pack, kids, rnd):
    DECODES.unlink(missing_ok=True); start(pack); calm(2); pid = daemon(); took = collections.defaultdict(list)
    mains = [(w, str(uuid.uuid4())) for w in roots[:2]]
    for w, i in mains: hook(pack, w, i, 'SessionStart', source='startup')
    for w, i in mains:
        for e, d in (('UserPromptSubmit', dict(prompt='go')), ('PostToolBatch', dict(tool_calls=[dict(tool_name='Read', tool_use_id='x', tool_input=dict(file_path='package.json'))])), ('Stop', dict(stop_hook_active=False))): hook(pack, w, i, e, **d)
    calm(2); w0, s0 = mains[0]; names_ = [f'kid{rnd}{k}' for k in range(kids)]
    def call(who, w, i, k, **agent):
        name, arg = ('Bash', dict(command='ls')) if k % 2 else ('Read', dict(file_path='package.json'))
        a, _ = hook(pack, w, i, 'PreToolUse', tool_name=name, tool_use_id=f'u{k}', tool_input=arg, **agent)
        b, text = hook(pack, w, i, 'PostToolBatch', tool_calls=[dict(tool_name=name, tool_use_id=f'u{k}', tool_input=arg)], **agent)
        took[who, 'before'].append(a); took[who, 'after'].append(b)
    zero, n, at = seconds(pid), len(reads()), time.monotonic()
    for w, i in mains: hook(pack, w, i, 'UserPromptSubmit', prompt='go on')
    for k in names_: hook(pack, w0, s0, 'SubagentStart', agent_id=k, agent_type='Explore')
    def work(who, w, i, gap, **agent):
        for k in range(20): call(who, w, i, k, **agent); time.sleep(gap)
    ts = [threading.Thread(target=work, args=('main', w, i, .9)) for w, i in mains] + [threading.Thread(target=work, args=('kid', w0, s0, .8), kwargs=dict(agent_id=k, agent_type='Explore')) for k in names_]
    for t in ts: t.start()
    for t in ts: t.join()
    for k in names_: took['kid', 'stop'].append(hook(pack, w0, s0, 'SubagentStop', agent_id=k, agent_type='Explore', stop_hook_active=False)[0])
    for w, i in mains: took['main', 'stop'].append(hook(pack, w, i, 'Stop', stop_hook_active=False)[0])
    wall = time.monotonic() - at; calm(2); now = seconds(pid); got = reads()[n:]
    r = dict(build=label, round=rnd, size=size, kids=kids, wall=round(wall, 1), whole_reads=sum(g >= NFILES for g in got), reads=len(got), files_read=sum(got), daemon_s=round(now[0] - zero[0], 2), children_s=round(now[1] - zero[1], 2),
             rss_after=round(rss(pid)), ms={' '.join(k): dict(median=median(v), most=max(v)) for k, v in took.items()})
    say(json.dumps(r)); open(out / 'agents.ndjson', 'a').write(json.dumps(r) + '\n')
    assert pid == daemon(), 'another daemon'; stop(pack)
out.mkdir(parents=True, exist_ok=True); fixture(); say('made', size)
cases = [(n, Path(p)) for n, p in builds]
start(cases[0][1]); stop(cases[0][1]); say('loaded')
for r in range(rounds):
    for kids in (3, 0):
        for c in (cases if r % 2 == 0 else cases[::-1]): bench(*c, kids, r)

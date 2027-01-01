"""PROBE BRANCH ONLY (032-706). first.py <out> <trees>x<files>x<tests> <rounds> <name>=<program>... : the first hook after a silent Stop, when the agent goes on
without a prompt (another program sent it back to work) or with one. Each worktree has its own agent, measured one after the other."""
src = open(__file__.replace('first.py', 'mem.py')).read().split('\nout.mkdir(')[0]
__file__ = __file__.replace('first.py', 'mem.py')
exec(compile(src, 'mem.py', 'exec'))
CALL = dict(tool_calls=[dict(tool_name='Read', tool_use_id='x', tool_input=dict(file_path='package.json'))])
WHAT = dict(tool=('PostToolBatch', CALL), prompt=('UserPromptSubmit', dict(prompt='go on')), stop=('Stop', dict(stop_hook_active=False)), stop_active=('Stop', dict(stop_hook_active=True)))
def bench(label, pack, rnd):
    start(pack); calm(2); pid = daemon(); w, i = roots[0], str(uuid.uuid4()); hook(pack, w, i, 'SessionStart', source='startup')
    f = one / names[0]; green = f.read_text(); got = {}
    def do(what, **more): e, d = WHAT[what]; return hook(pack, w, i, e, **d, **more)
    def turn():
        for k in ('prompt', 'tool', 'tool', 'stop'):
            _, text = do(k)
            time.sleep(.5)
        return text
    for lap in range(6):
        for first in WHAT:
            quiet = turn(); before = rss(pid); ms, text = do(first)
            if lap: got.setdefault(first, []).append(ms); got.setdefault('second tool', []).append(do('tool')[0])
            if text or quiet: say('UNEXPECTED', label, first, text[:200], quiet[:200])
            do('stop'); time.sleep(1)
        # A result that changed after the Stop: the first hook has news, the next has none.
        turn(); f.write_text(green + ("test('added', () => { throw new Error('no') });\n" if lap % 2 == 0 else '')); run(pack / 'bin/squeal', 'run', 'tests', names[0], '--wait', '60000', ok=False, cwd=w); time.sleep(1)
        ms, text = do('tool'); again = do('tool')[1]
        if lap: got.setdefault('tool with news', []).append(ms); got.setdefault('told', []).append([bool(text), bool(again)])
        do('stop'); time.sleep(1)
    f.write_text(green)
    r = dict(build=label, round=rnd, size=size) | {k: (dict(median=median(v), most=max(v)) if k != 'told' else v) for k, v in got.items()}
    say(json.dumps(r))
    with open(out / 'first.ndjson', 'a') as o: o.write(json.dumps(r) + '\n')
    assert pid == daemon(), 'another daemon'; stop(pack)
out.mkdir(parents=True, exist_ok=True); fixture(); say('made', size)
cases = [(n, Path(p)) for n, p in builds]
start(cases[0][1]); stop(cases[0][1]); say('loaded')
for r in range(rounds):
    for c in (cases if r % 2 == 0 else cases[::-1]): bench(*c, r)

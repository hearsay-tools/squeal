"""Random interleavings around a resumed session, the same sequence on two or more binaries
side by side. Own clone, own home. usage: news.py <first seed> <count> <label>..."""
import json, os, pathlib, random, re, signal, sqlite3, subprocess, sys, tempfile, threading, time
P = pathlib.Path
BASE = P(os.environ['TMPDIR']).resolve(); BIN = BASE / 'bin'
HOST = P(os.environ.get('HOSTJS') or P.cwd() / 'plugins/claude-code/dist/cli/squeal.mjs').resolve()
FILES = 4

class World:
    def __init__(s, label, tmp):
        s.label, s.tmp = label, tmp
        s.sq = BIN / label
        s.a, s.b = tmp / 'a', tmp / 'b'
        home, scratch = tmp / 'home', tmp / 't'
        for d in (s.a, home, scratch): d.mkdir(parents=True)
        s.env = dict(PATH=os.environ['PATH'], HOME=str(home), TMPDIR=str(scratch), GIT_NO_REPLACE_OBJECTS='1',
                     GIT_CONFIG_NOSYSTEM='1', SQUEAL_RUNNER_HOST=str(HOST), CLAUDE_CODE_SESSION_ATTENDED='1')
        s.git('init', '-q')
        (s.a / 'package.json').write_text('{"type":"module","name":"sample","private":true}')
        (s.a / 'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='app', include=['test/**/*.test.js'])],
            complexity=dict(enabled=False), coverage=dict(enabled=False))))
        (s.a / '.gitignore').write_text('node_modules/\n')
        (s.a / 'src').mkdir(); (s.a / 'test').mkdir()
        for i in range(FILES):
            (s.a / f'src/m{i}.js').write_text("export const v = 'good';\n")
            (s.a / f'test/m{i}.test.js').write_text("import test from 'node:test';\nimport assert from 'node:assert/strict';\n"
                f"import {{v}} from '../src/m{i}.js';\ntest('item{i}', () => assert.equal(v.slice(0, 4), 'good'));\ntest('other{i}', () => assert.ok(v));\n")
        s.git('add', '.'); s.git('commit', '-qm', 'initial'); s.git('worktree', 'add', '-q', '--detach', str(s.b))
        s.store = s.a / '.git/squeal/store.sqlite'
        s.cmd('start'); s.cmd('run', '--all', '--wait', '60000')
        s.cmd('start', cwd=s.b); s.cmd('run', '--all', '--wait', '60000', cwd=s.b)
        s.n = 0
    def git(s, *args):
        subprocess.run(['git', '-c', 'user.name=p', '-c', 'user.email=p@example.org', *args], cwd=s.a, env=s.env, check=True, capture_output=True)
    def cmd(s, *args, cwd=None, sq=None):
        return subprocess.run([sq or s.sq, *args], cwd=cwd or s.a, env=s.env, capture_output=True, text=True, timeout=120)
    def hook(s, h, entry, event, root=None, cut=None, sq=None, **more):
        body = dict(session_id=s.sid, hook_event_name=event, cwd=str(root or s.a), permission_mode='default', **more)
        t = time.monotonic()
        p = subprocess.Popen([sq or s.sq, 'hook', h, entry], cwd=root or s.a, env=s.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try: out, err = p.communicate(json.dumps(body), timeout=cut or 10)
        except subprocess.TimeoutExpired:
            p.kill(); p.communicate(); return ''       # the harness never took it
        s.slowest = max(getattr(s, 'slowest', 0), time.monotonic() - t)
        if p.returncode or err: s.errors.append((entry, p.returncode, err[:200]))
        return out
    def up(s): s.cmd('start'); s.cmd('start', cwd=s.b)
    def daemon(s):
        for p in P('/proc').glob('[0-9]*/cmdline'):
            try: a = p.read_bytes().split(b'\0')
            except OSError: continue
            if b'--serve-live-inherited' in a and os.fsencode(s.a / '.git') in a: return int(p.parent.name)
    def settle(s, root=None):
        root = root or s.a
        for _ in range(4):
            r = s.cmd('status', '--wait', '30000', *[f'src/m{i}.js' for i in range(FILES)], '--json', cwd=root)
            try: v = json.loads(r.stdout)
            except ValueError: time.sleep(.1); s.cmd('start', cwd=root); continue
            if v['selection']['result'] in ('pass', 'fail'): return
            time.sleep(.2)
        s.errors.append(('unsettled', str(root)[-1], r.returncode, (r.stdout + r.stderr)[:300]))
    def put(s, i, good, root=None, text=None):
        s.n += 1
        (root or s.a).joinpath(f'src/m{i}.js').write_text(text or f"export const v = '{'good' if good else 'bad'}-{s.seed}-{s.n}';\n")

def both(*fs):
    out = [None] * len(fs)
    def go(i): out[i] = fs[i]()
    ts = [threading.Thread(target=go, args=(i,)) for i in range(len(fs))]
    [t.start() for t in ts]; [t.join() for t in ts]
    return out

class Lock:
    def __init__(s, path): s.path = path
    def __enter__(s):
        s.db = sqlite3.connect(s.path, isolation_level=None, timeout=10); s.db.execute('BEGIN IMMEDIATE')
    def __exit__(s, *_): s.db.execute('ROLLBACK'); s.db.close()

def text(out):
    if not out: return ''
    try: v = json.loads(out)
    except ValueError: return out
    return '\n'.join(x for x in [(v.get('hookSpecificOutput') or {}).get('additionalContext'), v.get('reason'), v.get('systemMessage'),
                                (v.get('hookSpecificOutput') or {}).get('permissionDecisionReason')] if x)
def news(t):
    """(file, new state), one for each told line of a changed check."""
    out = []
    lines = t.split('\n')
    for i, l in enumerate(lines):
        m = re.search(r'm(\d)\.test\.js', l)
        if not m: continue
        near = l + '\n' + (lines[i+1] if i+1 < len(lines) and not re.search(r'm\d\.test\.js', lines[i+1]) else '')
        k = re.search(r'(PASS|FAIL|UNKNOWN|new|NEW)\s*->\s*(PASS|FAIL)', near)
        if k: out.append((int(m[1]), k[2]))
        elif re.match(r'\s*(FAIL|PASS)\b', l): out.append((int(m[1]), 'known-' + l.split()[0]))
    return out
def norm(t):
    t = re.sub(r'/\S*/bin/(base2?|head|epoch|idle|other)\b', 'squeal', t)
    t = re.sub(r'\d+(\.\d+)?\s*(ms|s)\b', 'T', t); t = re.sub(r'revision \d+', 'revision N', t)
    t = re.sub(r'(good|bad)-\d+-\d+', r'\1-X', t); t = re.sub(r'\b[0-9a-f]{7,40}\b', 'H', t); t = re.sub(r'/\S*/(a|b)(?=/|\b)', r'<\1>', t)
    return t

OPS = [('listen', 10), ('end_resume', 7), ('resume', 8), ('clear', 3), ('compact', 5), ('twin_resume', 6), ('elsewhere', 4), ('sub', 6), ('fail', 9), ('fix', 9),
       ('fail_during', 6), ('fix_during', 6), ('taken', 5), ('stop_daemon', 3), ('kill', 3), ('other', 2), ('cut', 5), ('locked', 2), ('prompt', 6), ('turn_end', 7), ('pre_only', 7), ('twin_post', 5), ('in_turn', 9), ('beside', 7)]
def plan(seed):
    r = random.Random(seed); names, w = zip(*OPS)
    return dict(h='claude-code' if seed % 2 else 'codex', ops=[(r.choices(names, w)[0], r.randrange(FILES), r.random()) for _ in range(r.randint(9, 14))])

def run(w, seed):
    pl = plan(seed); h = pl['h']; cc = h == 'claude-code'
    w.seed, w.sid, w.n, w.errors = seed, f's{seed}', 0, []
    log = []; bad = set(); sub = None
    tool = dict(tool_name='Read' if cc else 'exec_command', tool_input=dict(file_path='x') if cc else dict(cmd='pwd'), tool_use_id='t')
    T0 = time.monotonic()
    def say(op, who, out):
        if os.environ.get('TRACE'): print('    ', round(time.monotonic() - T0, 2), w.label, op, who, news(text(out)), text(out)[:int(os.environ['TRACE'])].replace('\n', ' / '))
        log.append((op, who, text(out)))
    def pre(ag=None, **k):
        return w.hook(h, 'pre-tool-use', 'PreToolUse', **tool, **(dict(agent_id=ag, agent_type='worker') if ag else {}), **k)
    def post(ag=None, **k):
        ag = dict(agent_id=ag, agent_type='worker') if ag else {}
        if cc: return w.hook(h, 'post-tool-batch', 'PostToolBatch', tool_calls=[tool], **ag, **k)
        return w.hook(h, 'post-tool-use', 'PostToolUse', **tool, tool_response='ok', **ag, **k)
    def start(src, **k): return w.hook(h, 'session-start', 'SessionStart', source=src, **k)
    def end(why='other'): return w.hook(h, 'session-end', 'SessionEnd', reason=why)
    def listen(op, who='main', ag=None, **k): say(op, who, pre(ag, **k)); say(op, who, post(ag, **k))
    # the worktrees as they were
    w.up()
    for i in range(FILES): w.put(i, True, text="export const v = 'good';\n"); w.put(i, True, w.b, "export const v = 'good';\n")
    w.settle(); w.settle(w.b)
    say('startup', 'main', start('startup')); listen('first')
    for op, i, x in pl['ops']:
        pick = i if op in ('fail', 'fail_during', 'taken', 'in_turn', 'beside') else (sorted(bad)[i % len(bad)] if bad else None)
        def flip(f, good): log.append(('change', None, f'{f} {"PASS" if good else "FAIL"}'))
        def change():
            if pick is None: return
            good = pick in bad if op in ('in_turn', 'beside') else 'fix' in op; w.put(pick, good); (bad.discard if good else bad.add)(pick); flip(pick, good)
        if op == 'listen': listen(op)
        elif op == 'end_resume': say(op, 'main', end()); say(op, 'main', start('resume'))
        elif op in ('resume', 'compact'): say(op, 'main', start(op))
        elif op == 'clear': say(op, 'main', end('clear')); say(op, 'main', start('clear'))
        elif op == 'twin_resume': [say(op, 'main', o) for o in both(lambda: start('resume'), lambda: start('resume'))]
        elif op == 'elsewhere': say(op, 'b', start('resume', root=w.b)); listen(op, 'b', root=w.b)
        elif op == 'sub':
            if sub is None:
                sub = f'child{seed}'; ag = dict(agent_id=sub, agent_type='worker')
                say(op, sub, w.hook(h, 'session-start' if cc else 'subagent-start', 'SubagentStart', **ag))
                # only an agent that has edited hears results
                e = dict(tool_name='Edit' if cc else 'apply_patch', tool_input=dict(file_path=str(w.a / 'src/m0.js')) if cc else dict(command='*** Update File: src/m0.js'), tool_use_id='e')
                w.hook(h, 'pre-tool-use', 'PreToolUse', **e, **ag)
                say(op, sub, w.hook(h, 'post-tool-batch', 'PostToolBatch', tool_calls=[e], **ag) if cc else w.hook(h, 'post-tool-use', 'PostToolUse', **e, tool_response='ok', **ag))
            listen(op, sub, sub)
        elif op in ('fail', 'fix'):
            change(); w.settle()
            if x < .5: listen(op)
        elif op in ('fail_during', 'fix_during'):   # the result comes beside the resume
            change(); time.sleep(x * .4)
            outs = both(lambda: start('resume'), pre); [say(op, 'main', o) for o in outs]; w.settle()
        elif op == 'taken':
            t = f"export const v = 'bad-{seed}-taken{w.n}';\n"
            w.put(i, False, w.b, t); w.settle(w.b); w.put(i, False, text=t); bad.add(i); flip(i, False); say(op, 'main', pre()); w.settle(); say(op, 'main', start('resume'))
            w.put(i, True, w.b)
        elif op == 'stop_daemon': w.cmd('stop'); say(op, 'main', start('resume')); w.up(); w.settle()
        elif op == 'kill':
            p = w.daemon()
            if p: os.kill(p, signal.SIGKILL)
            time.sleep(.1); say(op, 'main', pre()); say(op, 'main', start('resume')); w.up(); w.settle()
        elif op == 'other':     # a newer version serves this clone for a while
            o = BIN / 'other'
            w.cmd('stop'); w.cmd('start', sq=o); say(op, 'main', start('resume', sq=o)); say(op, 'main', pre(sq=o)); say(op, 'main', post(sq=o))
            w.cmd('stop', sq=o); w.up(); say(op, 'main', start('resume')); w.settle()
        elif op == 'cut': pre(cut=.002 + x * .02); say(op, 'main', pre()); start('resume', cut=.002 + x * .02)
        elif op == 'locked':
            with Lock(w.store): say(op, 'main', pre()); say(op, 'main', start('resume') if x < .5 else post())
        elif op == 'prompt': say(op, 'main', w.hook(h, 'user-prompt-submit', 'UserPromptSubmit', prompt='go on'))
        elif op == 'turn_end': say(op, 'main', w.hook(h, 'stop', 'Stop', stop_hook_active=False)); say(op, 'main', pre())
        elif op == 'pre_only': say(op, 'main', pre()); change() if False else None; say(op, 'main', pre())
        elif op == 'in_turn':      # quiet calls, then a result between two of them
            listen(op); say(op, 'main', pre()); change(); w.settle(); listen(op); say(op, 'main', pre())
        elif op == 'beside':       # calls while the result is stored
            change()
            for _ in range(8): listen(op); time.sleep(.02 + x * .03)
            w.settle(); listen(op)
        elif op == 'twin_post': [say(op, 'main', o) for o in both(pre, post, post)]
    w.settle()
    who = [('main', None, {})] + ([(sub, sub, {})] if sub else []) + [('b', None, dict(root=w.b))]
    for name, ag, k in who:
        if name == 'b':
            if not any(l[1] == 'b' for l in log): continue
            w.settle(w.b)
        # A late answer to a cut-off or locked hook can leave its lease for its deadline.
        listen('flush', name, ag, **k); time.sleep(.05); listen('flush', name, ag, **k)
        t0 = [text(o) for o in (pre(ag, **k), post(ag, **k))]
        if any(news(t) for t in t0): w.errors.append(('news after the flush', name, t0))
    if any(o in ('fail', 'fix') for o, *_ in pl['ops']) and w.daemon() is None: w.errors.append(('no daemon', 0, ''))
    end()
    return dict(seed=seed, h=h, ops=[o[0] for o in pl['ops']], log=log, bad=sorted(bad), errors=w.errors)

def judge(r):
    """What this run says for itself: a state told twice, or a state never told."""
    faults = []
    for who in {l[1] for l in r['log'] if l[1]}:
        told = {}; since = {}
        for op, w, t in r['log']:
            if op == 'change': since.setdefault(int(t[0]), set()).add(t[2:])
            if w != who: continue
            if op in ('startup', 'clear', 'elsewhere') or (op in ('sub',) and 'registered' in t): 
                # a start message names what fails; then nothing before it counts
                if 'registered' in t or op == 'clear':
                    told = {}
                    for f, s in news(t): told[f] = s.replace('known-', '')
                    continue
            if 'Known failures: ' in t and 'registered' in t: told = {}   # it lists all that fail
            for f, s in news(t):
                k = s.startswith('known-'); s = s.replace('known-', '')
                other = {'PASS': 'FAIL', 'FAIL': 'PASS'}.get(s)
                if not k and told.get(f, 'PASS') == s and other not in since.get(f, ()) and who != 'b': faults.append(('twice', who, op, f, s))
                told[f] = s; since[f] = set()
        if True:
            now = {f for f, s in told.items() if s == 'FAIL'}
            want = [] if who == 'b' else r['bad']
            if now != set(want): faults.append(('lost', who, sorted(now), want))
    return faults
def seen(r):
    out = {}
    for op, who, t in (x for x in r['log'] if x[1]): out.setdefault(who, []).extend(news(t))
    return {k: sorted(v) for k, v in out.items()}

def main():
    first, count, labels = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3:]
    tally = dict(seeds=0, same_text=0, same_news=0, differ=0, faults={l: 0 for l in labels}, errors={l: 0 for l in labels}, news={l: 0 for l in labels})
    with tempfile.TemporaryDirectory(dir=BASE, prefix='n-') as tmp:
        ws = [World(l, P(tmp) / l) for l in labels]
        try:
            for seed in range(first, first + count):
                rs = both(*[lambda w=w: run(w, seed) for w in ws]); tally['seeds'] += 1
                if any(r is None for r in rs): print('CRASH', seed); tally['crash'] = tally.get('crash', 0) + 1; continue
                fs = [judge(r) for r in rs]
                for l, r, f in zip(labels, rs, fs):
                    tally['faults'][l] += bool(f); tally['errors'][l] += bool(r['errors']); tally['news'][l] += sum(map(len, seen(r).values()))
                texts = [[(o, w, norm(t)) for o, w, t in r['log'] if w] for r in rs]
                st, sn = all(t == texts[0] for t in texts), all(seen(r) == seen(rs[0]) for r in rs)
                tally['same_text'] += st; tally['same_news'] += sn; tally['differ'] += not sn
                racy = any(o in ('twin_resume', 'fail_during', 'fix_during', 'cut', 'locked', 'twin_post', 'kill', 'beside') for o in rs[0]['ops'])
                tally['steady'] = tally.get('steady', 0) + (not racy); tally['steady_differ'] = tally.get('steady_differ', 0) + (not racy and not sn)
                tally['arrows'] = [a + sum(1 for v in seen(r).values() for _, s in v if not s.startswith('known')) for a, r in zip(tally.get('arrows', [0] * len(rs)), rs)]
                print('SEED', seed, rs[0]['h'], ' '.join(rs[0]['ops']), 'text=' + ('same' if st else 'DIFF'), 'news=' + ('same' if sn else 'DIFF'))
                for l, r, f in zip(labels, rs, fs):
                    if f or r['errors']: print('  ', l, 'faults', f, 'errors', str(r['errors'])[:600])
                for l, r, f in zip(labels, rs, fs):
                    for x in f:
                        print('   TEXT', l, x[0], x[1], *[f'\n      [{o}] ' + norm(t)[:420].replace('\n', ' / ') for o, w, t in r['log'] if w == x[1] and t][-7:])
                if not sn or any(fs):
                    for l, r in zip(labels, rs): print('  ', l, [(o, w, news(t)) for o, w, t in r['log'] if w and news(t)])
                elif not st:
                    d = [(i, a, b) for i, (a, b) in enumerate(zip(texts[0], texts[-1])) if a != b][:2]; print('   text', str(d)[:900])
                sys.stdout.flush()
        finally:
            for w in ws: w.cmd('stop'); w.cmd('stop', cwd=w.b); print('slowest hook', w.label, round(getattr(w, 'slowest', 0), 3))
    print('TALLY', json.dumps(tally))
if __name__ == '__main__': main()

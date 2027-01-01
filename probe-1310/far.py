"""busy.py <stable|beta> <peers> <tries> [runner]   KIND=sleep|cpu FILES=<slow ones> MORE=<others>
Worktrees of one clone have long runs out. A new worktree starts a session, breaks the source of a
test 2 s later and repairs it 40 s after that. When does the session hear of the failure, and what
does status say meanwhile? With KIND=cpu the slow tests compute: never on a shared host. SECS after the repair: TAIL (20).
MODE, any of: install (the packages come during the first INSTALL seconds), remote (Vitest runs on a machine
behind a pretended ssh, which plans there), slow (the config takes 10 s to load), trace (where the time goes)."""
import json, os, re, shutil, sqlite3, subprocess as sp, sys, tempfile, threading, time
from pathlib import Path as P
side, peers, tries = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]); runner = sys.argv[4] if len(sys.argv) > 4 else 'vitest'
T = P(os.environ['TMPDIR']); SRC = P(os.environ['SRC']); ST = P(os.environ['STABLE']); BIN = os.environ.get('BETA', '')
NODE = P(shutil.which('node')).parent; FIX = float(os.environ.get('FIX', 40)); TAIL = float(os.environ.get('TAIL', 20)); FILES = int(os.environ.get('FILES', 40)); NAP = int(os.environ.get('NAP', 5000)); KIND = os.environ.get('KIND', 'sleep'); MORE = int(os.environ.get('MORE', 0)); MODE = os.environ.get('MODE', 'plain').split('+'); STEP = float(os.environ.get('STEP', .8)); INSTALL = float(os.environ.get('INSTALL', 25)); ARM = f'{side} {"+".join(MODE)} peers={peers} {KIND} files={FILES + MORE}'
def bed():
    h = P(tempfile.mkdtemp(dir=T, prefix='bz')); r = h / 'main'; r.mkdir()
    env = dict(HOME=str(h), TMPDIR=str(h), XDG_RUNTIME_DIR=str(h), PATH=f'{NODE}:/usr/bin:/bin', LANG='C.UTF-8', GIT_CONFIG_GLOBAL='/dev/null', GIT_NO_REPLACE_OBJECTS='1', CLAUDE_PLUGIN_ROOT=str(ST), CLAUDE_CODE_SESSION_ATTENDED='1')
    if 'cache' in MODE: env['NODE_COMPILE_CACHE'] = str(h / 'cc')
    return h, r, env
REAL = (SRC / 'node_modules/vitest').resolve(); MARK = 'layoutVersion: 5\n'
def dep(m): (m / 'dep').mkdir(); (m / 'dep/package.json').write_text('{"name":"dep","version":"1.0.0","main":"index.js"}'); (m / 'dep/index.js').write_text('')
def tree(at):
    m = at / 'node_modules'; m.mkdir(exist_ok=True); (m / 'vitest').symlink_to(REAL); dep(m); (m / '.pnpm').mkdir(); (m / '.pnpm/lock.yaml').write_text(MARK)
def installing(at):
    """As pnpm: the folder, a link to nothing, the packages one after the other, the lockfile last."""
    m = at / 'node_modules'; t = time.time(); until = lambda part: time.sleep(max(0, t + INSTALL * part - time.time()))
    until(.04); (m / '.pnpm').mkdir(parents=True); (m / 'vitest').symlink_to(m / '.pnpm/none')
    until(.4); (m / 'vitest').unlink(); (m / 'vitest').symlink_to(REAL)
    until(.8); dep(m); until(1); (m / '.pnpm/lock.yaml').write_text(MARK)
SSH = r"""#!/usr/bin/python3 -IS
import os, select, subprocess, sys, time
h = os.environ['HOME']; cmd = sys.argv[-1]; me = os.getpid(); log = open(h + '/wire.log', 'ab', 0); t0 = time.time()
def note(way, text): log.write(b'%.3f %d %s %d %s\n' % (time.time(), me, way, len(text), text[:int(os.environ.get('KEEP', '300'))].replace(b'\n', b' ')))
note(b'open', cmd.encode()); os.environ['HOME'] = h + '/there'; os.chdir(h + '/there')
[os.environ.pop(k, 0) for k in ('NODE_COMPILE_CACHE', 'SQUEAL_OWN_COMPILE_CACHE')]
p = subprocess.Popen(['/bin/sh', '-c', cmd], stdin=subprocess.PIPE, stdout=subprocess.PIPE, start_new_session=True); ways = {0: (p.stdin.fileno(), b'>'), p.stdout.fileno(): (1, b'<')}; part = {b'>': b'', b'<': b''}
def put(f, d):
    while d: d = d[os.write(f, d):]
while ways:
    for f in select.select(list(ways), [], [])[0]:
        to, way = ways[f]; d = os.read(f, 1 << 16)
        try: put(to, d)
        except OSError: d = b''
        if not d:
            del ways[f]
            if way == b'>': p.stdin.close()
            else: ways.clear(); break
            continue
        *lines, part[way] = (part[way] + d).split(b'\n')
        for l in lines: note(way, l)
code = p.wait(); note(b'exit', str(code).encode()); sys.exit(code if code >= 0 else 128 - code)
"""
PNPM = f'''#!/bin/sh
set -e
[ "$1" = install ] || {{ echo 12.15.0; exit 0; }}
mkdir -p node_modules/.pnpm node_modules/dep; [ -e node_modules/vitest ] || ln -s {REAL} node_modules/vitest
printf '%s' '{{"name":"dep","version":"1.0.0","main":"index.js"}}' > node_modules/dep/package.json; : > node_modules/dep/index.js
printf 'layoutVersion: 5\\n' > node_modules/.pnpm/lock.yaml
'''
def machine(h, r, env):
    (h / 'bin').mkdir(); (h / 'bin/ssh').write_text(SSH); (h / 'bin/ssh').chmod(0o700); env['PATH'] = f"{h}/bin:{env['PATH']}"
    (h / 'there').mkdir()
    if 'refused' not in MODE: (h / 'bin/pnpm').write_text(PNPM); (h / 'bin/pnpm').chmod(0o700)
    pool = dict(target='fake', start='on-demand', runners=['vitest'], lanes='all', planning='remote', diskCheck=dict(enabled=False))
    (h / '.config/squeal').mkdir(parents=True); (h / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(r): pool})))
class Watch(threading.Thread):
    """The processes of one worktree: when each started, its nice value, its CPU and how long it stood ready without one."""
    def __init__(s, at, t0): super().__init__(daemon=True); s.at, s.t0, s.seen, s.on = str(at), t0, {}, True; s.boot = time.time() - float(open('/proc/uptime').read().split()[0])
    def run(s):
        skip = set()
        while s.on:
            for p in [p for p in os.listdir('/proc') if p.isdigit() and p not in skip]:
                try:
                    if p not in s.seen:
                        c = open(f'/proc/{p}/cmdline').read().replace('\0', ' ')
                        if not ('node' in c or 'squeal' in c) or 'busy.py' in c or (os.readlink(f'/proc/{p}/cwd') != s.at and s.at not in c): skip.add(p); continue
                        s.seen[p] = [c]
                    f = open(f'/proc/{p}/stat').read().rsplit(')', 1)[1].split(); ran, stood = [0, 0], 0
                    for t in os.listdir(f'/proc/{p}/task'): a, b, _ = map(int, open(f'/proc/{p}/task/{t}/schedstat').read().split()); ran[0] += a; ran[1] += b
                    s.seen[p][1:] = [s.boot + int(f[19]) / 100 - s.t0, int(f[16]), ran[0] / 1e9, ran[1] / 1e9, time.time() - s.t0]
                except (OSError, ValueError, IndexError): pass
            time.sleep(.1)
    def lines(s): return [f'{v[1]:.2f}-{v[5]:.2f} nice {v[2]} cpu {v[3]:.2f} waited {v[4]:.2f} {re.sub(r"/[^ ]*/", "", v[0])[:110]}' for v in s.seen.values() if len(v) > 5 and v[1] < 6]
def history(r, at, t0):
    k = sqlite3.connect(f"file:{r}/.git/squeal/store.sqlite?mode=ro", uri=True); w = k.execute('select id from worktrees where root=?', [str(at)]).fetchone()
    if not w: return 'no row'
    q = lambda s: [tuple(round(v / 1000 - t0, 2) if isinstance(v, int) and v > 1e12 else v for v in row) for row in k.execute(s, w)]
    return dict(revisions=q('select number,created_at,trigger from revisions where worktree_id=? order by 1')[:4], runs=q('select revision,started_at,ended_at,end_state,length(test_files) from runs where worktree_id=? order by started_at')[:5], stored=q('select min(recorded_at),max(recorded_at),count(*) from results where worktree_id=?'), listed=q('select min(recorded_at),max(recorded_at) from worktree_environment_hashes where worktree_id=?'))
class Session:
    def __init__(s, at, env, name): s.at, s.env, s.name = at, env, name
    def cli(s, *a, wait=30):
        c = [BIN] if side == 'beta' else [str(ST / 'bin/squeal')]
        try: p = sp.run([*c, *a], cwd=s.at, env=s.env, text=True, capture_output=True, timeout=wait)
        except sp.TimeoutExpired: return -1, 'timeout'
        return p.returncode, p.stdout + p.stderr
    def hook(s, name, event, wait=8, **x):
        a = [BIN, 'hook', 'claude-code', name] if side == 'beta' else ['/bin/sh', str(ST / 'hooks/run'), 'node', '--disable-warning=ExperimentalWarning', str(ST / f'dist/{name}.mjs')]
        body = json.dumps(dict(session_id=s.name,
            cwd=str(s.at), hook_event_name=event, transcript_path=str(s.at.parent / f'{s.name}.jsonl'), **x))
        try: p = sp.run(a, cwd=s.at, env=dict(s.env, CLAUDE_PROJECT_DIR=str(s.at)), input=body, text=True, capture_output=True, timeout=wait)
        except sp.TimeoutExpired: return '(hook timeout)'
        try: d = json.loads(p.stdout); o = d.get('hookSpecificOutput', {}); return (o.get('additionalContext') or d.get('systemMessage') or d.get('reason') or '') + p.stderr
        except ValueError: return p.stdout + p.stderr
    def start(s): return s.hook('session-start', 'SessionStart', wait=30, source='startup')
    def tool(s, f=None):
        t, i = ('Edit', dict(file_path=str(f))) if f else ('Bash', dict(command='true'))
        return s.hook('post-tool-batch', 'PostToolBatch', tool_calls=[dict(tool_name=t, tool_input=i, tool_use_id='u')])
IMPORT = "import {it} from 'vitest';" if runner == 'vitest' else "import it from 'node:test';"
SLOW = 'await new Promise(r=>setTimeout(r,nap))' if KIND == 'sleep' else 'const end=Date.now()+nap;while(Date.now()<end);'
def clone():
    h, r, env = bed(); all_ = []
    (r / 't').mkdir(); (r / 'src').mkdir(); (r / '.gitignore').write_text('node_modules/\n'); (r / 'package.json').write_text('{"name":"bed","private":true,"type":"module","devDependencies":{"vitest":"*","dep":"*"}}'); (r / 'pnpm-lock.yaml').write_text("lockfileVersion: '9.0'\n")
    conf = dict(coverage=dict(enabled=False), complexity=dict(enabled=False), lint=dict(enabled=False))
    if runner != 'vitest': conf['nodeTest'] = [dict(name='app', include=['t/*.test.mjs'])]
    else: (r / 'vitest.config.mjs').write_text("import 'dep';" + ("await new Promise(r=>setTimeout(r,10000));" if 'slow' in MODE else '') + "export default {test:{include:['t/*.test.mjs'],testTimeout:60000%s}};" % next((f',maxWorkers:{m[1:]}' for m in MODE if m in ('w3','w4')), ''))
    (r / 'squeal.config.json').write_text(json.dumps(conf)); (r / 'src/slow.mjs').write_text('export const nap=0;\n'); (r / 'src/x.mjs').write_text('export const x=1;\n')
    for i in range(FILES): (r / f't/slow{i}.test.mjs').write_text(f"{IMPORT}import {{nap}} from '../src/slow.mjs';it('slow{i}',async()=>{{{SLOW}}});")
    for i in range(MORE): (r / f'src/m{i}.mjs').write_text(f'export const m={i};\n'); (r / f't/m{i}.test.mjs').write_text(f"{IMPORT}import {{m}} from '../src/m{i}.mjs';it('m{i}',()=>{{if(m!=={i})throw Error('m')}});")
    for n in (4, 200) if 'sizes' in MODE else ():
        (r / f'src/x{n}.mjs').write_text('export const v=0;\n')
        for i in range(n): (r / f't/of{n}-{i}.test.mjs').write_text(f"{IMPORT}import {{v}} from '../src/x{n}.mjs';it('of{n} {i}',()=>{{const end=performance.now()+WORK;while(performance.now()<end);if(v<0)throw Error()}});".replace('WORK', os.environ.get('WORK', '100')))
    (r / 't/x.test.mjs').write_text(f"{IMPORT}import {{x}} from '../src/x.mjs';it('x',()=>{{if(x!==1)throw Error('x is broken')}});")
    for a in (['init', '-qb', 'main'], ['add', '.'], ['-c', 'user.name=p', '-c', 'user.email=p@example.com', 'commit', '-qm', 'seed']): sp.run(['git', *a], cwd=r, env=env, check=True)
    if 'remote' in MODE: machine(h, r, env)
    tree(r); main = Session(r, env, 'main'); all_.append(main); main.start(); t = time.time()
    for _ in range(8):
        c, o = main.cli('run', '--all', wait=400)
        if c == 0: break
        time.sleep(2)
    print(f'CLONE {ARM}: run --all exit {c} after {time.time() - t:.0f}s', o.strip().splitlines()[-1][:200] if o.strip() else '', flush=True)
    for i in range(peers): all_.append(add(h, r, env, f'peer{i}')); all_[-1].start()
    time.sleep(6 if peers else 1); return h, r, env, all_
def add(h, r, env, name, fresh=False):
    w = h / name; sp.run(['git', 'worktree', 'add', '-q', '-b', name, str(w)], cwd=r, env=env, check=True); (threading.Thread(target=installing, args=[w], daemon=True).start() if fresh else tree(w)); return Session(w, env, name)
def stat(): v = [int(x) / os.sysconf('SC_CLK_TCK') for x in open('/proc/stat').readline().split()[1:9]]; return sum(v[:3]) + v[5] + v[6], v[7], sum(v)
def counts(o): return [int(n) for n in re.findall(r'(\d+) running', o)[:1]] + [int(n) for n in re.findall(r'(\d+) queued', o)[:1]]
def attempt(n, h, r, env, all_):
    for s in all_[1:]:
        f = s.at / 'src/slow.mjs'; f.write_text(f'export const nap={NAP + n};\n'); s.tool(f)
    t = time.time(); time.sleep(4 if peers else 0)
    while True:
        going = [counts(s.cli('status')[1]) for s in all_[1:]]
        if all(g and g[0] for g in going) or time.time() - t > 40: break
        time.sleep(2)
    cpu0 = stat(); t0 = time.time(); now = lambda: time.time() - t0; s = add(h, r, env, f'new{n}', 'install' in MODE); watch = Watch(s.at, t0); 'trace' in MODE and watch.start(); s.start(); started = now()
    time.sleep(max(0, 2 - now())); f = s.at / 'src/x.mjs'; f.write_text('export const x=2;\n'); broke = now()
    heard = named = None; other = []; states = []; said = s.tool(f); fixed = None; due = 0; listed = None
    while now() < broke + FIX + TAIL:
        if said and 'SQUEAL' in said:
            if ('x is broken' in said or 'x.test.mjs' in said and 'FAIL' in said) and heard is None: heard = now() - broke
            other.append((round(now() - broke, 1), said.replace(str(h), 'H').replace('\n', ' | ')[:230]))
        if now() - broke >= FIX and fixed is None: f.write_text('export const x=1;\n'); fixed = now() - broke; s.tool(f)
        if now() >= due:
            due = now() + 4; c, o = s.cli('status'); fails = re.search(r'[Kk]nown failures:? (\d+)', o); fails = fails and int(fails[1])
            if fails and named is None: named = now() - broke
            word = re.search(r'[^.\n]*(?:is |still )start[^.\n]*', o); states.append((round(now() - broke, 1), fails, *counts(o), *(['no packages'] if 'No dependencies are installed' in o else []), *([word[0].strip()[:90]] if word else [])))
        time.sleep(STEP); said = s.tool()
    cpu1 = stat(); busy, steal, total = (b - a for a, b in zip(cpu0, cpu1)); took = now()
    load = os.getloadavg()[0]; c, o = s.cli('status', '--wait', '8000', 't/x.test.mjs'); past = history(r, s.at, t0); s.cli('stop'); watch.on = False
    if 'remote' in MODE:
        mine = set()
        for l in open(h / 'wire.log', 'rb').read().decode(errors='replace').split('\n')[:-1]:
            at, pid, way, rest = l.split(' ', 3); at = float(at) - t0
            if way == 'open' and at > 0: mine.add(pid)
            if pid in mine and at < broke + float(os.environ.get('UNTIL', 6)): print(f'   wire {at - broke:.3f} {pid} {way} {rest}'.replace(str(h), 'H').replace('squeal-runner-host ', '').replace('\r', ' ')[:int(os.environ.get('CUT', 300))])
    r1 = lambda v: None if v is None else round(v, 1)
    print(f'TRY {n} {ARM} load {load:.1f} peers [running, queued] {going} start hook {started:.1f}s HEARD {r1(heard)} status names it {r1(named)} end exit {c}; whole machine, every child included: {busy:.0f} CPU s in {took:.0f} s, steal {100 * steal / max(total, 1):.1f}%', flush=True)
    print('   status [s, failures, running, queued]', states); print('   history from the start of the worktree, edit at', round(broke, 2), past); 'trace' in MODE and [print('   process', a) for a in watch.lines()]; [print('   said', a) for a in other[:6]]; sys.stdout.flush()
    return heard, named, busy, 100 * steal / max(total, 1)
bedding = clone()
try: got = [attempt(n, *bedding) for n in range(tries)]
finally:
    for s in bedding[3]: s.cli('stop')
    time.sleep(1); shutil.rmtree(bedding[0], ignore_errors=True)
ok = lambda i: f'{sum(g[i] is not None and g[i] < FIX for g in got)}/{tries} ' + str([g[i] and round(g[i], 1) for g in got])
print(f'TABLE {ARM}: a hook tells it {ok(0)}; status names it {ok(1)}; CPU s {[round(g[2]) for g in got]}; steal % {[round(g[3], 1) for g in got]}', flush=True)

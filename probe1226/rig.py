"""PROBE BRANCH ONLY (032-1226). rig.py <out> <shape> <rounds> <name>=<program>... : what a daemon reads from its runner, and what that costs.
The processor time is that of the whole daemon process (utime+stime), threads only split it."""
import collections, contextlib, json, os, re, shutil, sqlite3, subprocess as sp, sys, time
from pathlib import Path
out, shape, rounds, builds = Path(sys.argv[1]), sys.argv[2], int(sys.argv[3]), [a.split('=', 1) for a in sys.argv[4:]]
FILES, EDITS, PERF = int(os.environ.get('FILES', 1000)), int(os.environ.get('EDITS', 10)), os.environ.get('PERF')
# <base>[+few][+nocov][+two][+code][@files]; code: 6,000 more source files with 90,000 functions, then a new worktree and a branch that changes 400 files
label_shape = shape; shape, _, n = shape.partition('@'); FILES = int(n or FILES); shape, *OPTS = shape.split('+')
PASSES, GROUP = Path('/home/runner/work/_temp/passes.ndjson'), Path('/sys/fs/cgroup/rig/cpu.stat')
B, HOSTLOG = Path('/home/runner/r'), Path('/home/runner/work/_temp/host.ndjson')
REMOTE = shape.startswith('remote')
one, two, state = B / 'w1', B / 'w2', B / 'w1/.git/squeal'
node = os.path.dirname(shutil.which('node'))
H = B / 'home'
env = dict(HOME=str(H), PATH=f'{H}:{node}:/usr/bin:/bin', TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8', GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', RIG1226='1',
           **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
began = time.monotonic()
def say(*a): print(f'[{time.monotonic() - began:6.1f}]', *a, flush=True)
def run(*a, ok=True, wait=900, cwd=None):
    p = sp.run([str(x) for x in a], cwd=cwd or one, env=env, capture_output=True, text=True, timeout=wait)
    if ok and p.returncode: raise RuntimeError(f'{a[:4]}: {p.returncode} {p.stdout[-800:]} {p.stderr[-1500:]}')
    return (p.stdout + p.stderr).strip()

GROUPS = max(1, FILES // 50)          # fifty test files each
WIDE, NODE, READS = shape != 'normal', shape.startswith('node'), 10 if 'few' in OPTS else 1     # +few: one test in ten reads a file
SLOW = 'await new Promise((r) => setTimeout(r, 1000)); ' if 'slow' in OPTS else ''
MODULES = 500 if WIDE else 150 * GROUPS
def part(i): return f'packages/core/src/features/feature-number-{i // 10:03}/component-part-{i:04}.mjs'
def up(t): return f"'{'../' * 5}{t}'"
def more(i, v=0): return ''.join(f'export function handlerOfTheThing{i}x{k}(a, b) {{\n  if (a > {k + v} && b) return a + b;\n  for (const c of [a, b]) if (c === {k}) return c;\n  return a ? {k} : b;\n}}\n' for k in range(15))
def write():
    files = {'.gitignore': 'node_modules/\n', 'vitest.config.mjs': 'export default { test: { include: ["test/*.test.mjs"], maxWorkers: 4 } };\n',
             'package.json': json.dumps(dict(name='reports-fixture', private=True, type='module', devDependencies={'vitest': '5.0.3', 'vite': '8.4.0', '@vitest/coverage-v8': '5.0.3'})),
             'squeal.config.json': json.dumps(dict(coverage=dict(enabled=not WIDE and 'nocov' not in OPTS)) | (dict(nodeTest=[dict(name='app', include=['test/*.test.mjs'])]) if NODE else {}))}
    if NODE: files['package.json'] = json.dumps(dict(name='reports-fixture', private=True, type='module')); del files['vitest.config.mjs']
    for c in range(10): files[f'src/common{c}.mjs'] = f'export const common{c} = {c};\nexport function plus{c}(x) {{ return x > {c} ? x + {c} : x; }}\n'
    for i in range(MODULES):
        files[part(i)] = f"import {{ plus{i % 10} }} from {up(f'src/common{i % 10}.mjs')};\nexport const v{i} = {i};\nexport function f{i}(x) {{ if (x === {i}) return plus{i % 10}(x); return x ? {i} : 0; }}\n"
    own = (lambda g, n: range(MODULES)) if WIDE else (lambda g, n: [g * 150 + (n * 30 + k) % 150 for k in range(30)])
    for i in range(FILES):
        g, n = i // 50 % GROUPS, i % 5
        files[f'src/group{g:02}x{n}.mjs'] = f"import './shared{g:02}.mjs';\n" + ''.join(f"import {{ f{m} }} from '../{part(m)}';\n" if k == 0 else f"import '../{part(m)}';\n" for k, m in enumerate(own(g, n))) + f'export const index = {g};\nexport const call = (x) => f{own(g, n)[0]}(x);\n'
        files[f'src/shared{g:02}.mjs'] = f'export const shared = {g};\n'
        files[f'test/data/d{i:04}.json'] = json.dumps(dict(n=i)) + '\n'
        files[f'test/f{i:04}.test.mjs'] = f"import {{ readFileSync }} from 'node:fs';\nimport {{ expect, it }} from '{'../src/expect.mjs' if NODE else 'vitest'}';\nimport {{ index, call }} from '../src/group{g:02}x{n}.mjs';\nimport {{ shared }} from '../src/shared{g:02}.mjs';\n" \
            f"it('f{i:04} index', async () => {{ {SLOW}call(1); expect(index + shared).toBe({2 * g}); }});\n" + (i % READS == 0) * f"it('f{i:04} data', () => expect(JSON.parse(readFileSync('test/data/d{i:04}.json', 'utf8')).n).toBe({i}));\n"
    if 'code' in OPTS:
        for i in range(6000): files[f'packages/more/src/area-{i // 60:03}/some-longer-file-name-{i:04}.mjs'] = more(i)
    if NODE: files['src/expect.mjs'] = "import assert from 'node:assert';\nexport { test as it } from 'node:test';\nexport const expect = (a) => ({ toBe: (b) => assert.strictEqual(a, b) });\n"
    for p, t in files.items():
        (one / p).parent.mkdir(parents=True, exist_ok=True); (one / p).write_text(t)
def make():
    shutil.rmtree(B, ignore_errors=True)
    for d in (H / '.config/squeal', H / 'there', B / 'tmp', B / 'run', one): d.mkdir(parents=True)
    (B / 'run').chmod(0o700)
    (H / 'ssh').write_text('#!/bin/sh\nset -eu\nHOME="${0%/*}/there"\nexport HOME\ncd "$HOME"\nfor cmd; do :; done\nexec sh -c "$cmd"\n'); (H / 'ssh').chmod(0o755)
    write(); NODE or run('npm', 'install', '--no-audit', '--no-fund', '--ignore-scripts')
    run('git', 'init', '-q', '-b', 'main'); run('git', 'add', '.'); run('git', 'commit', '-qm', 'first')
    if 'two' in OPTS: run('git', 'worktree', 'add', '-q', '--detach', two); run('cp', '-al', one / 'node_modules', two / 'node_modules')
    if REMOTE:
        run('cp', '-al', one / 'node_modules', H / 'there/node_modules')
        (H / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(one): dict(target='fake', runners=['vitest'], lanes='all', start='eager', planning=shape.split('-')[1], environmentMode='remote-key', whenLost='not-run', diskCheck=dict(enabled=False))})))

def procs():
    """Every process of this rig: pid -> (role, utime+stime, cutime+cstime, rchar)."""
    r = {}
    for d in Path('/proc').iterdir():
        with contextlib.suppress(OSError, ValueError, IndexError):
            if d.name.isdigit() and (b'RIG1226=1' in (d / 'environ').read_bytes() or os.readlink(d / 'exe').startswith('/home/runner/work/_temp/p/')):
                c = (d / 'cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace')
                f = (d / 'stat').read_text().rsplit(')', 1)[1].split()
                role = 'host' if 'runner-host' in c else 'daemon' if re.search(r' (daemon|store|--serve-live(-inherited)?)( |$)|store-(writer|relay)', c) else 'other'
                io = int((d / 'io').read_text().split()[1]) if role == 'daemon' else 0
                r[int(d.name)] = (role, (int(f[11]) + int(f[12])) / 100, (int(f[13]) + int(f[14])) / 100, io)
    return r
def cpu():
    p = procs(); own = [v for v in p.values() if v[0] == 'daemon']
    live = sum(v[1] + v[2] for v in p.values() if v[0] != 'daemon')
    return sum(v[1] for v in own), sum(v[2] for v in own) + live, sum(v[3] for v in own), len(own)
def threads():
    r = {}
    for pid, v in procs().items():
        if v[0] == 'daemon':
            for t in Path(f'/proc/{pid}/task').iterdir():
                with contextlib.suppress(OSError, ValueError):
                    f = (t / 'stat').read_text(); n = f[f.index('(') + 1:f.rindex(')')]; f = f.rsplit(')', 1)[1].split()
                    r[pid, t.name] = (n, (int(f[11]) + int(f[12])) / 100)
    return r
def moved():
    """Bytes read and written by each thread of the daemon, by system calls."""
    r = {}
    for pid, v in procs().items():
        if v[0] == 'daemon':
            for t in Path(f'/proc/{pid}/task').iterdir():
                with contextlib.suppress(OSError, ValueError):
                    n = re.sub(r'[-_]?[0-9a-f]{8,}|-\d+$', '', (t / 'comm').read_text().strip()); f = (t / 'io').read_text().split()
                    r[pid, t.name] = (n, int(f[1]), int(f[3]))
    return r
def searched():
    r = {}
    for pid, v in procs().items():
        f = Path(f'/home/runner/work/_temp/lookups-{pid}')
        if v[0] == 'daemon' and f.exists():
            for l in f.read_text().splitlines():
                at, what, *n = l.rsplit(' ', 4); r[pid, at, what] = [int(x) for x in n]
    return r
def everything(): return int(GROUP.read_text().split()[1]) / 1e6 if GROUP.exists() else 0     # also of processes that have ended or are no children
def calm(seconds=3, limit=900):
    end, last, since = time.monotonic() + limit, None, time.monotonic()
    while time.monotonic() < end:
        now = cpu(); total = now[0] + now[1]
        if last is None or abs(total - last) > .05: last, since = total, time.monotonic()
        elif time.monotonic() - since > seconds: return True
        time.sleep(.2)
    return False
def sql(q, *a):
    with contextlib.suppress(sqlite3.OperationalError), contextlib.closing(sqlite3.connect(f'file:{state}/store.sqlite?mode=ro', uri=True, timeout=10)) as db: return db.execute(q, a).fetchall()
    return []
def runs(ms): return sql('select count(*),sum(json_array_length(test_files)),min(json_array_length(test_files)),max(json_array_length(test_files)) from runs where ended_at>=?', ms)
def host(after, until):
    """What the runner's answers held, by kind and part."""
    k = {}
    if not HOSTLOG.exists(): return k
    for line in HOSTLOG.read_text().splitlines():
        m = json.loads(line)
        if not after <= m['at'] < until: continue
        a = k.setdefault(m['kind'], dict(n=0, bytes=0, files=0, parts={})); a['n'] += 1; a['bytes'] += m['bytes']; a['files'] += m.get('files', 0)
        for p, v in m['parts'].items():
            t = a['parts'].setdefault(p, [0, 0, 0, 0])
            for i, f in enumerate(('n', 'bytes', 'again', 'ever')): t[i] += v[f]
    return k

class Phase:
    def __init__(s, name, build, label, rnd, per=1): s.name, s.build, s.label, s.rnd, s.per = name, build, label, rnd, per
    def __enter__(s):
        s.rec = None
        if PERF and s.name != 'start':
            pids = [str(p) for p, v in procs().items() if v[0] == 'daemon']
            s.rec = sp.Popen(['sudo', 'perf', 'record', '-q', '-F', '199', '-g', '-o', f"/home/runner/perf-{label_shape}-{s.label}-{s.name.replace(' ', '_')}.data", '-p', ','.join(pids)]); time.sleep(1)
        s.ms, s.at, s.zero, s.th, s.io, s.all, s.answers = time.time() * 1000, time.monotonic(), cpu(), threads(), moved(), everything(), []; s.searched = searched(); return s
    def __exit__(s, *e):
        ok = e[0] is None and calm()
        if s.rec: sp.run(['sudo', 'pkill', '-INT', 'perf']); s.rec.wait()
        if e[0]: return
        now, th, end, all, io = cpu(), threads(), time.time() * 1000, everything(), moved()
        bytes = collections.defaultdict(lambda: [0, 0])
        for k, (n, a, b) in io.items():
            z = s.io.get(k, (n, 0, 0)); bytes[n][0] += a - z[1]; bytes[n][1] += b - z[2]
        passes = [p for p in map(json.loads, PASSES.read_text().splitlines()) if s.ms <= p['at'] < end] if PASSES.exists() else []
        split = collections.Counter()
        for k, (n, v) in th.items(): split[re.sub(r'[-_]?[0-9a-f]{8,}|-\d+$', '', n)] += v - s.th.get(k, (n, 0))[1]
        d = [now[i] - s.zero[i] for i in range(3)]
        r = dict(build=s.label, shape=label_shape, all=round(all - s.all, 2), answers=s.answers, io_kb={n: [round(x / 1e3) for x in v] for n, v in bytes.items() if sum(v) > 2e4}, passes=len(passes), round=s.rnd, phase=s.name, per=s.per, seconds=round(time.monotonic() - s.at - 3, 1), daemon=round(d[0], 2), children=round(d[1], 2), read_mb=round(d[2] / 1e6, 1), calm=ok,
                 processes=now[3], runs=runs(s.ms), threads={n: round(v, 2) for n, v in split.most_common(7) if v > .01}, unseen=round(d[0] - sum(split.values()), 2), host=host(s.ms, end))
        with open(out / 'phases.ndjson', 'a') as f: f.write(json.dumps(r) + '\n')
        say(json.dumps({k: v for k, v in r.items() if k not in ('host', 'answers')}))
        step, sqls = collections.Counter(), collections.defaultdict(lambda: [0, 0, 0])
        for p in passes:
            for n, us in p['steps']: step[n] += us / 1e3 / s.per
            for w, q, *v in p['sql']:
                for i in range(3): sqls[w, q][i] += v[i] / s.per
        found = [(at, what, [a - b for a, b in zip(n, s.searched.get((pid, at, what), [0, 0, 0]))][:2], n[2]) for (pid, at, what), n in searched().items()]
        for at, what, (calls, steps), longest in sorted(found, key=lambda x: -x[2][1])[:14]:
            if steps > 1000 * s.per: say('      search', at, what, 'calls', round(calls / s.per), 'comparisons', round(steps / s.per), 'longest', longest)
        if passes:
            say('      passes per edit', len(passes) / s.per, 'superseded', sum(p['stale'] for p in passes) / s.per, 'ms of each step:', {n: round(v, 1) for n, v in sorted(step.items())})
            for (w, q), v in sorted(sqls.items(), key=lambda x: -x[1][1])[:16]: say('      sql', w, 'n', round(v[0], 1), 'ms', round(v[1] / 1e3, 1), 'rows', round(v[2], 1), q)
        for kind, v in sorted(r['host'].items(), key=lambda x: -x[1]['bytes']):
            if v['bytes'] > 20000 or kind in ('run', 'closure', 'event coverage'):
                say('     ', kind, 'n', v['n'], 'KB', round(v['bytes'] / 1e3, 1), 'files', v['files'], {p: [t[0]] + [round(x / 1e3, 1) for x in t[1:]] for p, t in sorted(v['parts'].items(), key=lambda x: -x[1][1])[:12] if t[1] > 100})

def whole(label, program, rnd):
    sq = program.split(); run('git', 'checkout', '-q', '--', '.'); shutil.rmtree(state, ignore_errors=True)
    with contextlib.suppress(OSError): HOSTLOG.unlink()
    with Phase('start', program, label, rnd):
        say(run(*sq, 'start', ok=False)[-200:])
        if 'two' in OPTS: run(*sq, 'start', ok=False, cwd=two)
        end = time.monotonic() + 400
        while time.monotonic() < end and sql('select count(key) from test_file_keys') != [(FILES * (1 + ('two' in OPTS)),)]: time.sleep(.3)
    say('processes', [(p, v[0], v[1], Path(f'/proc/{p}/cmdline').read_bytes().replace(b'\0', b' ').decode()[:150]) for p, v in procs().items()])
    if not any(v[0] == 'daemon' for v in procs().values()): raise SystemExit('no daemon seen')
    with Phase('run of all', program, label, rnd): say(run(*sq, 'run', '--all', '--wait', '800000', ok=False)[-160:].replace('\n', ' | '))
    if 'two' in OPTS:
        with Phase('run of all in the second', program, label, rnd): say(run(*sq, 'run', '--all', '--wait', '800000', ok=False, cwd=two)[-160:].replace('\n', ' | '))
    if not REMOTE and sql('select count(*) from results') == [(0,)]: raise SystemExit('no test ran')
    few, many = EDITS, min(5, GROUPS)
    with Phase('edit of a module of 50', program, label, rnd, many) as P:
        for g in range(many):
            (one / f'src/shared{g:02}.mjs').write_text(f'export const shared = {g}; // edit {rnd}\n')
            at = time.time(); run(*sq, 'status', '--wait', '100000', f'src/shared{g:02}.mjs', ok=False); P.answers.append([round(at * 1000), round((time.time() - at) * 1000)])
            calm(1.5)
    with Phase('edit of a test file', program, label, rnd, few) as P:
        for i in range(few):
            f = one / f'test/f{i * 7 + 3:04}.test.mjs'; f.write_text(f.read_text() + f'// edit {rnd}\n')
            at = time.time(); a = run(*sq, 'status', '--wait', '100000', f'test/{f.name}', ok=False); P.answers.append([round(at * 1000), round((time.time() - at) * 1000)])
            calm(1.5)
        say(a[-300:].replace('\n', ' | '))
    if 'code' in OPTS:
        src = lambda i: one / f'packages/more/src/area-{i // 60:03}/some-longer-file-name-{i:04}.mjs'
        with Phase('edit of a source file no test loads', program, label, rnd, few):
            for i in range(few): src(i * 70).write_text(more(i * 70, 1)); run(*sq, 'status', '--wait', '20000', src(i * 70).relative_to(one), ok=False); calm(1.5)
        run('git', 'checkout', '-q', '--', '.'); calm()
        run('git', 'worktree', 'remove', '--force', two, ok=False); run('git', 'branch', '-D', 'other', ok=False)
        with Phase('a new worktree', program, label, rnd):
            run('git', 'worktree', 'add', '-q', '-b', 'other', two); run('cp', '-al', one / 'node_modules', two / 'node_modules'); run(*sq, 'start', ok=False, cwd=two); calm(10)
        for i in range(1000, 1400): (two / src(i).relative_to(one)).write_text(more(i, 2))
        calm(10); run('git', 'commit', '-qam', 'many files', cwd=two); calm(10)
        with Phase('a checkout that changes 400 files', program, label, rnd): run('git', 'checkout', '-q', '--detach', 'main', cwd=two); calm(10)
    say(run(*sq, 'stop', ok=False)[-120:])
    end = time.monotonic() + 20
    while time.monotonic() < end and any(v[0] == 'daemon' for v in procs().values()): time.sleep(.2)
    if (state / 'logs').exists(): shutil.copytree(state / 'logs', out / f'logs-{label_shape}-{label}-{rnd}', dirs_exist_ok=True)

out.mkdir(parents=True, exist_ok=True); make(); say('made', label_shape, FILES, 'files', GROUPS, 'groups')
for r in range(rounds):
    for label, program in (builds if r % 2 == 0 else builds[::-1]): whole(label, program, r)

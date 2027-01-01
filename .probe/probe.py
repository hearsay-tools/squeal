"""Review probe of row 032-1340: what a worktree calls current beside a stand-in machine, and whether that is true where its tests run.
probe.py <matrix|rounds> <label> <squeal program> <node26 dir> <node22 dir> <work> [filter]"""
import concurrent.futures as cf, contextlib, itertools, json, os, random, re, shutil, signal, sqlite3, subprocess as sp, sys, threading, time
from pathlib import Path
KIND, LABEL, SQ, N26, N22, WORK = sys.argv[1:7]
FILTER = sys.argv[7] if len(sys.argv) > 7 else ''
NODES = {26: N26, 22: N22}
SLOTS = 4
FILES = [f'test/{k}_{i}.test.mjs' for k in ('plain', 'n26', 'n22', 'v1', 'v2') for i in (1, 2)]
say_lock = threading.Lock()
def say(*a):
    with say_lock: print(*a, flush=True)
SSH = '''#!/bin/sh
B="${0%/*}"
mode=$(cat "$B/mode" 2>/dev/null)
for cmd; do :; done
echo "$mode $(date +%s.%N | cut -c1-14) $(printf %s "$cmd" | cut -c1-60)" >> "$B/ssh.log"
case "$mode" in denied) echo "Permission denied (publickey)." >&2; exit 255;; hang) exec sleep 900;; esac
case "$mode $cmd" in slow*runner-host*) sleep 5;; esac
HOME="$B/there"; PATH="$HOME/bin:$(cat "$B/nodedir"):/usr/bin:/bin"; export HOME PATH
cd "$HOME" && exec sh -c "$cmd"
'''
NPM = '''#!/bin/sh
echo "npm $* in $PWD" >> "$HOME/npm.log"
rm -rf node_modules && cp -r "$HOME/pkgs/node_modules" .
'''
def body(name, runner):
    k = name.split('_')[0]
    head = ("import { test } from 'vitest';" if runner == 'vitest' else "import test from 'node:test';") + "\nimport assert from 'node:assert';\nimport { m } from '../src/m.mjs';\n"
    major = "Number(process.versions.node.split('.')[0])"
    return head + {
        'plain': "test('t', () => assert.ok(m));\n",
        'n26': f"test('t', () => assert.equal({major}, 26));\n",
        'n22': f"test('t', () => assert.equal({major}, 22));\n",
        'v1': "import { value } from 'demo';\ntest('t', () => assert.equal(value, 1));\n",
        'v2': "import { value } from 'demo';\ntest('t', () => assert.equal(value, 2));\n"}[k]
def truth(path, place):
    k = Path(path).name.split('_')[0]
    return dict(plain=True, n26=place['node'] == 26, n22=place['node'] == 22, v1=place['value'] == 1, v2=place['value'] == 2)[k]
def install(at, version, value):
    d = at / 'node_modules'
    shutil.rmtree(d, ignore_errors=True)
    (d / 'demo').mkdir(parents=True)
    (d / 'vitest').symlink_to(Path(WORK) / 'real/node_modules/vitest')
    (d / 'demo/package.json').write_text(json.dumps(dict(name='demo', version=f'{version}.0.0', type='module', main='index.js')))
    (d / 'demo/index.js').write_text(f'export const value = {value};\n')
    entry = dict(version=f'{version}.0.0', resolved=f'https://registry.example/demo-{version}.0.0.tgz', integrity='sha512-' + str(version) * 20)
    (d / '.package-lock.json').write_text(json.dumps(dict(name='p', lockfileVersion=3, requires=True, packages={'node_modules/demo': entry})))

class Slot:
    def __init__(self, n):
        self.base = Path(WORK) / str(n)
        self.snap = Path(WORK) / f'snap{n}'
        self.snap.mkdir(parents=True, exist_ok=True)
    def env(self, node=26):
        who = {f'GIT_{a}_{b}': v for a in ('AUTHOR', 'COMMITTER') for b, v in (('NAME', 'p'), ('EMAIL', 'p@example.org'))}
        b = self.base
        return dict(who, HOME=str(b / 'home'), PATH=f'{b}:{NODES[node]}:/usr/bin:/bin', TMPDIR=str(b / 'tmp'), XDG_RUNTIME_DIR=str(b / 'run'),
                    LANG='C.UTF-8', GIT_CONFIG_NOSYSTEM='1')
    def run(self, cwd, *args, node=26, ok=True, wait=120):
        p = sp.run([str(a) for a in args], cwd=cwd, env=self.env(node), capture_output=True, text=True, timeout=wait)
        if ok and p.returncode: raise RuntimeError(f'{args[:5]} rc {p.returncode}: {p.stdout[-800:]} {p.stderr[-800:]}')
        return p
    def sq(self, cwd, *args, **k): return self.run(cwd, SQ, *args, **{'ok': False, **k})
    def git(self, cwd, *args): return self.run(cwd, 'git', *args)
    def machine(self, mode='answers', node=26, version=1, value=1):
        b = self.base
        (b / 'mode').write_text(mode)
        (b / 'nodedir').write_text(NODES[node])
        (b / 'there/bin').mkdir(parents=True, exist_ok=True)
        (b / 'there/bin/npm').write_text(NPM); (b / 'there/bin/npm').chmod(0o755)
        install(b / 'there/pkgs', version, value)
        self.there = dict(mode=mode, node=node, version=version, value=value)
    def pools(self, repo, planning, env, start, lost):
        p = self.base / 'home/.config/squeal/pools.json'
        p.parent.mkdir(parents=True, exist_ok=True)
        lane = dict(target='fake', runners='all', lanes='all', start=start, planning=planning, environmentMode=env, whenLost=lost, diskCheck=dict(enabled=False))
        p.write_text(json.dumps(dict(repositories={str(repo): lane})))
    def fresh(self):
        self.end()
        shutil.rmtree(self.base, ignore_errors=True)
        b = self.base
        for d in ('home/.config/squeal', 'there', 'tmp', 'run'): (b / d).mkdir(parents=True)
        (b / 'run').chmod(0o700)
        (b / 'ssh').write_text(SSH); (b / 'ssh').chmod(0o755)
        self.machine()
    def make(self):
        self.fresh()
        r = self.base / 'w1'
        for d in ('src', 'test'): (r / d).mkdir(parents=True)
        lock = dict(name='p', lockfileVersion=3, requires=True, packages={'': dict(name='p', dependencies=dict(demo='1.0.0')),
            'node_modules/demo': dict(version='1.0.0', resolved='https://registry.example/demo-1.0.0.tgz', integrity='sha512-' + '1' * 20)})
        for path, text in {'.gitignore': 'node_modules/\n', 'src/m.mjs': 'export const m = 1;\n', 'package-lock.json': json.dumps(lock),
            'package.json': json.dumps(dict(name='p', private=True, type='module', engines=dict(node='>=22'), dependencies=dict(demo='1.0.0'))),
            'squeal.config.json': json.dumps(dict(coverage=dict(enabled=False), **({} if self.runner == 'vitest' else dict(nodeTest=[dict(name='app', include=['test/*.test.mjs'])])))),
            **({'vitest.config.mjs': 'export default { test: { include: ["test/*.test.mjs"], maxWorkers: 2 } };\n'} if self.runner == 'vitest' else {}),
            **{f: body(Path(f).name, self.runner) for f in FILES}}.items():
            (r / path).write_text(text)
        g = self.git
        g(r, 'init', '-q', '-b', 'main'); g(r, 'add', '.'); g(r, 'commit', '-qm', 'one')
        install(r, 1, 1)
        return r
    def files(self, tree, node=26):
        p = self.sq(tree, 'status', '--json', *FILES, node=node)
        try: v = json.loads(p.stdout)
        except ValueError: return None, p.stdout[-300:] + p.stderr[-300:]
        got = (v.get('selection') or {}).get('testFiles') or v.get('testFiles') or []
        return {f['path']: f for f in got}, v
    def current(self, tree, node=26):
        got, raw = self.files(tree, node)
        if got is None: return None
        return {p: 'pass' in json.dumps(f.get('verdict')).lower() and 'fail' not in json.dumps(f.get('verdict')).lower() for p, f in got.items() if f.get('state') == 'current'}
    def all_run(self, tree, node=26, want=10, most=60):
        end = time.time() + most
        said = ''
        while time.time() < end:
            time.sleep(1)
            p = self.sq(tree, 'run', '--all', '--force', '--wait', '40000', node=node)
            said = p.stdout[-700:] + p.stderr[-300:]
            cur = self.current(tree, node)
            if cur is not None and len(cur) >= want: return cur
        raise RuntimeError(f'source incomplete: {cur} {said}')
    def end(self):
        mark = str(self.base) + '/'
        for d in os.scandir('/proc'):
            if not d.name.isdigit() or int(d.name) == os.getpid(): continue
            with contextlib.suppress(OSError):
                e = Path(d.path, 'environ').read_bytes().decode(errors='replace')
                if f'HOME={mark}' in e: os.kill(int(d.name), signal.SIGKILL)
        time.sleep(.2)
    def cut_ssh(self):
        """The machine goes away: all that runs there ends."""
        for d in os.scandir('/proc'):
            if not d.name.isdigit(): continue
            with contextlib.suppress(OSError):
                e = Path(d.path, 'environ').read_bytes().decode(errors='replace')
                if f'HOME={self.base}/there' in e: os.kill(int(d.name), signal.SIGKILL)
    def source(self, kind, runner):
        self.runner = runner
        """w1 (or a CI clone) has results; w2 is a worktree that never had a daemon. Saved, to be put back before each cell."""
        r = self.make(); b = self.base
        here = dict(node=26, value=1)
        if kind == 'ci':
            donor = b / 'donor'
            self.git(b, 'clone', '-q', r, donor); install(donor, 1, 1); time.sleep(2.2)
            self.sq(donor, 'start', ok=True); cur = self.all_run(donor)
            self.sq(donor, 'export', '--out', b / 'x.json.gz', ok=True); self.sq(donor, 'stop')
            said = self.sq(r, 'import', b / 'x.json.gz', ok=True).stdout.strip()[:300]
        else:
            node = 26
            if kind == 'otherlock': install(r, 2, 2); here['value'] = 2
            if kind == 'othernode': node = here['node'] = 22
            if kind == 'machine': self.pools(r, 'local', 'match-local', 'eager', 'not-run')
            if kind == 'machine22': self.pools(r, 'remote', 'remote-key', 'eager', 'not-run'); self.machine(node=22); here['node'] = 22
            time.sleep(2.2)
            self.sq(r, 'start', ok=True, node=node); cur = self.all_run(r, node)
            said = [x.strip() for x in self.sq(r, 'status', '--full', node=node).stdout.splitlines() if 'emote' in x][:2]
            self.sq(r, 'stop', node=node)
        wrong = [f for f, p in cur.items() if p != truth(f, here)]
        say(f'SOURCE {runner} {kind} slot {b.name}: {len(cur)} current, wrong {wrong}, {said}')
        self.git(r, 'worktree', 'add', '-q', '-b', 'w2', b / 'w2'); install(b / 'w2', 1, 1)
        with contextlib.suppress(FileNotFoundError): (b / 'home/.config/squeal/pools.json').unlink()
        self.end()
        time.sleep(2.2)
        sp.run(['cp', '-a', b, self.snap / f'{runner}-{kind}'], check=True)
    def restore(self, kind, runner):
        if not (self.snap / f'{runner}-{kind}').exists(): self.source(kind, runner)
        self.runner = runner
        self.end()
        shutil.rmtree(self.base, ignore_errors=True)
        sp.run(['cp', '-a', self.snap / f'{runner}-{kind}', self.base], check=True)
        # Not the trees of the sources: the machine keeps them, as a real one does.
        return self.base / 'w1', self.base / 'w2'
    def remote_line(self, tree):
        out = self.sq(tree, 'status', '--full').stdout
        return ' | '.join(x.strip()[:150] for x in out.splitlines() if 'emote' in x)[:330]
    def admitted(self, env):
        t = self.there
        return t['mode'] in ('answers', 'slow') and t['version'] == 1 and (env == 'remote-key' and self.runner == 'vitest' or t['node'] == 26)
    def place(self, env, lost):
        if self.admitted(env): return 'there', self.there
        return ('here' if lost == 'local' else 'nowhere'), dict(node=26, value=1)
    def log(self): 
        with contextlib.suppress(OSError): return (self.base / 'ssh.log').read_text()[-600:]
short = lambda fs: ','.join(Path(f).name.split('.')[0] for f in sorted(fs))

MACHINES = dict(answers={}, slow=dict(mode='slow'), denied=dict(mode='denied'), hang=dict(mode='hang'), node22=dict(node=22),
                bytes=dict(value=2), lock=dict(version=2, value=2))
def cells():
    plans = list(itertools.product(('local', 'remote'), ('match-local', 'remote-key')))
    for runner, src in itertools.product(('vitest', 'node-test'), ('ci', 'second', 'machine', 'machine22', 'otherlock', 'othernode')):
        for (planning, env) in plans:
            if src == 'machine22' and (env == 'match-local' or runner == 'node-test'): continue
            if runner == 'node-test' and planning == 'remote': continue
            for m in MACHINES:
                trap = src.startswith('other')
                if trap and m in ('slow', 'hang'): continue
                losts = ('not-run', 'local') if m in ('denied', 'node22', 'lock') else ('not-run',)
                for lost in losts:
                    yield runner, src, planning, env, 'eager', m, lost
                if m in ('answers', 'denied', 'node22', 'bytes') and not trap: yield runner, src, planning, env, 'on-demand', m, 'not-run'
def cell(slot, c):
    runner, src, planning, env, start, m, lost = c
    w1, w2 = slot.restore(src, runner)
    slot.machine(**MACHINES[m]); slot.pools(w1, planning, env, start, lost)
    if m in ('lock', 'bytes'):
        pass
    t0 = time.time()
    slot.sq(w2, 'start')
    seen, last = [], None
    while time.time() - t0 < (11 if m in ('slow', 'hang') else 7):
        cur = slot.current(w2)
        n = None if cur is None else len(cur)
        if n != last: seen.append(f'{time.time() - t0:.1f}s:{n}'); last = n
        ever = cur
        time.sleep(.4)
    cur = slot.current(w2) or {}
    where, place = slot.place(env, lost)
    wrong = [f for f, p in cur.items() if p != truth(f, place)]
    line = slot.remote_line(w2)
    # A fresh run, on the place that Squeal itself takes.
    slot.sq(w2, 'run', '--all', '--force', '--wait', '15000')
    after = slot.current(w2) or {}
    flips = [f for f in cur if f in after and after[f] != cur[f]]
    gone = [f for f in cur if f not in after]
    after_wrong = [f for f, p in after.items() if p != truth(f, place)]
    row = dict(cell='/'.join(c), current=len(cur), wrong=short(wrong), place=where, seen=' '.join(seen), fresh=len(after), flips=short(flips), gone=len(gone), fresh_wrong=short(after_wrong), remote=line)
    slot.sq(w2, 'stop')
    return row
def rounds(slot, seed, count=36):
    rnd = random.Random(seed)
    planning, env = [('local', 'match-local'), ('local', 'remote-key'), ('local', 'remote-key'), ('remote', 'remote-key')][seed % 4]
    lost = ['not-run', 'local'][(seed // 4) % 2]
    w1, w2 = slot.restore(['second', 'ci', 'machine'][seed % 3], 'node-test' if seed % 8 == 4 else 'vitest')
    slot.machine(mode=rnd.choice(['answers', 'denied'])); slot.pools(w1, planning, env, 'eager', lost)
    slot.sq(w2, 'start'); time.sleep(4)
    rows = []
    for n in range(count):
        was = dict(slot.there)
        kind = rnd.choice(['away', 'back', 'node', 'lock', 'bytes', 'back', 'node'])
        now = {k: was[k] for k in ('mode', 'node', 'version', 'value')}
        if kind == 'away': now['mode'] = 'denied'
        elif kind == 'back': now.update(mode='answers')
        elif kind == 'node': now.update(mode='answers', node=48 - was['node'])
        elif kind == 'lock': now.update(mode='answers', **(dict(version=1, value=1) if was['version'] == 2 else dict(version=2, value=2)))
        elif kind == 'bytes': now.update(mode='answers', version=1, value=3 - was['value'])
        slot.machine(**now)
        for t in slot.base.glob('there/.squeal-remote/squeal/trees/*/root'):
            if (t / 'node_modules').exists(): install(t, now['version'], now['value'])
        cut = kind in ('away', 'node', 'lock') or rnd.random() < .5
        if cut: slot.cut_ssh()
        edit = n % 2 == 0
        if edit: (w2 / 'src/m.mjs').write_text(f'export const m = {rnd.choice([1, 1, n + 2])};\n')
        time.sleep(2.5)
        # Somebody asks, which is what makes a lost machine be tried again early.
        slot.sq(w2, 'status', '--wait', '5000', 'test/plain_1.test.mjs')
        time.sleep(2.5)
        cur = slot.current(w2) or {}
        where, place = slot.place(env, lost)
        wrong = [f for f, p in cur.items() if p != truth(f, place)]
        false_pass = [f for f in wrong if cur[f]]
        rows.append((len(cur), len(false_pass)))
        say(f'ROUND {LABEL} seed {seed} {slot.runner} {planning}/{env}/{lost} #{n} {kind}{"+cut" if cut else ""}{"+edit" if edit else ""} machine {now} place {where}: current {len(cur)} false-pass [{short(false_pass)}] false-fail [{short(set(wrong) - set(false_pass))}]' + (f' :: {slot.remote_line(w2)}' if wrong else ''))
    slot.sq(w2, 'run', '--all', '--force', '--wait', '20000')
    cur = slot.current(w2) or {}
    where, place = slot.place(env, lost)
    return dict(cell=f'rounds seed {seed} {planning}/{env}/{lost}', current=len(cur), place=where, wrong_after_force=short([f for f, p in cur.items() if p != truth(f, place)]), rounds=len(rows), rounds_with_false_pass=sum(1 for a, b in rows if b), currents=sum(a for a, b in rows))
def swap(slot, cut=True, **now):
    slot.machine(**now)
    for t in slot.base.glob('there/.squeal-remote/squeal/trees/*/root'):
        if (t / 'node_modules').exists(): install(t, now.get('version', 1), now.get('value', 1))
    if cut: slot.cut_ssh()
def rows_of(slot, name):
    out = []
    with contextlib.closing(sqlite3.connect(f'file:{slot.base}/w1/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=5)) as db:
        db.row_factory = sqlite3.Row
        out.append(['keys'] + [dict(r) for r in db.execute("select * from test_file_keys where test_file_id in (select id from test_files where path like ?)", (f'%{name}%',))] if 'test_file_id' in [c[1] for c in db.execute('pragma table_info(test_file_keys)')] else ['keys'] + [dict(r) for r in db.execute('select * from test_file_keys') if name in str(dict(r))])
        out.append(['results'] + [{k: str(v)[:60] for k, v in dict(r).items() if v is not None and k not in ('location_path', 'location_line', 'location_column')} for r in db.execute("select r.* from results r join checks c on c.id=r.check_id where c.test_path like ?", (f'%{name}%',))])
        out.append(['known'] + [{k: str(v)[:60] for k, v in dict(r).items() if v is not None and not k.startswith('location')} for r in db.execute("select k.* from known_states k join checks c on c.id=k.check_id where c.test_path like ?", (f'%{name}%',))])
        out.append(['runs'] + [dict(id=r['id'][:12], w=r['worktree_id'][:6], start=r['started_at'], end=r['end_state'], n=r['test_files'].count('test/'), has=name in r['test_files']) for r in db.execute('select * from runs order by started_at')])
    return out
def v2state(slot, tree):
    cur = slot.current(tree) or {}
    return ''.join({True: 'P', False: 'F', None: '-'}[cur.get(f'test/{f}.test.mjs')] for f in ('v2_1', 'v2_2', 'v1_1', 'plain_1'))
def scene(slot, c):
    name, planning, n = c
    w1, w2 = slot.restore('ci', 'vitest'); slot.pools(w1, planning, 'remote-key', 'eager', 'local'); slot.machine()
    slot.sq(w2, 'start'); log = []
    def until(want, most=40):
        t0 = time.time(); last = None
        while time.time() - t0 < most:
            last = v2state(slot, w2)
            if re.fullmatch(want, last): break
            time.sleep(.5)
        log.append(f'{last}@{time.time() - t0:.0f}s'); return last
    until('F.P?.*' if False else 'FFPP')
    edit = lambda k: (w2 / 'src/m.mjs').write_text(f'export const m = {k};\n')
    if name == 'edit': swap(slot, value=2); edit(50 + n)
    if name == 'same': swap(slot, mode='denied'); time.sleep(5); swap(slot, value=2); edit(1)
    slot.sq(w2, 'status', '--wait', '8000', 'test/plain_1.test.mjs')
    there = until('PP.P', 25)
    swap(slot, version=2, value=2)                  # another lockfile: refused, so the tests run here, where v2 fails
    slot.sq(w2, 'status', '--wait', '8000', 'test/plain_1.test.mjs'); time.sleep(12)
    here = v2state(slot, w2); line = slot.remote_line(w2)
    if n == 0: say(f'DUMP {LABEL} {name}/{planning}', json.dumps(rows_of(slot, 'v2_1'))[:6000])
    edit(90 + n); slot.sq(w2, 'status', '--wait', '8000', 'test/plain_1.test.mjs'); time.sleep(6)
    after = v2state(slot, w2)
    slot.sq(w2, 'run', '--all', '--force', '--wait', '20000')
    return dict(cell=f'scene {name}/{planning}/{n}', there=there, here=here, edited=after, forced=v2state(slot, w2), log=log, remote=line[:200])
def replay(slot, n):
    row = rounds(slot, 7, 12)
    row['cell'] = f'replay seed 7 x{n}'; row['v2_runs'] = ran_at(slot, 'v2_1'); say(f'DUMP {LABEL} replay{n}', json.dumps(rows_of(slot, 'v2_1'))[:5000] if n == 0 else '')
    return row
def ran_at(slot, name):
    """Where each run with this file took place, from the run's own report, and what it said of it."""
    out = []
    with contextlib.closing(sqlite3.connect(f'file:{slot.base}/w1/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=5)) as db:
        runs = db.execute('select id, log_dir, revision, test_files from runs order by started_at').fetchall()
        got = {r[0]: r[1] for r in db.execute("select r.run_id, r.outcome from results r join checks c on c.id=r.check_id where c.test_path like ? and c.full_name='t'", (f'%{name}%',))}
    for i, log, rev, files in runs:
        if name not in files: continue
        text = ''
        for f in (Path(log) / 'report.json', *Path(log).glob('*.json')):
            with contextlib.suppress(OSError): text = text or f.read_text()
        where = 'no report' if not text else 'machine' if re.search(r'"(?:remote|executedOn)":\s*"fake"', text) else 'here'
        out.append(f'rev{rev}:{where}:{got.get(i, "replaced")}')
    return out
def lane(slot, w2, want, most=75):
    t0 = time.time(); line = ''
    while time.time() - t0 < most:
        slot.sq(w2, 'status', '--wait', '1500', 'test/v2_1.test.mjs')
        line = next((x for x in slot.sq(w2, 'status', '--full').stdout.splitlines() if 'Remote:' in x), '')
        if want in line: return True
        time.sleep(1)
    return line[:160]
def placed(slot, c):
    how, planning, n = c
    w1, w2 = slot.restore('ci', 'vitest'); slot.pools(w1, planning, 'remote-key', 'eager', 'local'); slot.machine()
    slot.sq(w2, 'start'); time.sleep(4)
    edit = lambda k: (w2 / 'src/m.mjs').write_text(f'export const m = {k};\n')
    def ask(want='.*', most=20):
        t0 = time.time()
        while True:
            slot.sq(w2, 'status', '--wait', '8000', 'test/v2_1.test.mjs'); got = v2state(slot, w2)
            if re.fullmatch(want, got) or time.time() - t0 > most: return got
            time.sleep(1)
    edit(7); first = ask('FFPP')                    # runs on the machine, its packages are as here
    swap(slot, cut=False, value=2)                  # the same session, the same lockfile, other bytes of the package
    edit(1 if how == 'undo' else 50 + n); there = ask('PP.P')   # valid only if this is PP: v2 passes nowhere but there
    swap(slot, version=2, value=2)                  # now another lockfile: refused, so the tests run here, where v2 fails
    time.sleep(3); slot.sq(w2, 'status', '--wait', '8000', 'test/v2_1.test.mjs'); time.sleep(12)
    here = v2state(slot, w2); line = next((x for x in slot.sq(w2, 'status', '--full').stdout.splitlines() if 'Remote:' in x), '')[:70]
    logs = []
    with contextlib.closing(sqlite3.connect(f'file:{slot.base}/w1/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=5)) as db:
        for log, rev, files in db.execute('select log_dir, revision, test_files from runs order by started_at'):
            if 'v2_1' in files: logs.append(f'rev{rev}:' + ','.join(sorted(x.name for x in Path(log).glob('*'))[:6]))
    edit(90 + n); edited = ask('FFPP')              # FF proves that the tests do run here by now
    edit(1 if how == 'undo' else 50 + n); time.sleep(5); back = v2state(slot, w2)
    slot.sq(w2, 'run', '--all', '--force', '--wait', '20000')
    return dict(cell=f'placed {how}/{planning}/{n}', first=first, there=there, here=here, edited=edited, back=back, forced=v2state(slot, w2), line=line, logs=logs)
def main():
    slots = [Slot(n) for n in range(SLOTS)]
    free = list(slots); lock = threading.Lock()
    todo = [(cell, c) for c in cells() if re.search(FILTER, '/'.join(c))] if KIND == 'matrix' else [(rounds, s) for s in range(int(FILTER if FILTER.isdigit() else 8))]
    if KIND == 'scenes': todo = [(scene, c) for c in itertools.product(('edit', 'same'), ('remote', 'local'), range(8))] + [(replay, n) for n in range(8)]
    if KIND == 'placed': todo = [(placed, c) for c in itertools.product(('undo', 'new'), ('remote', 'local'), range(8))]
    todo.sort(key=lambda x: str(x[1]) if KIND != 'matrix' else 0)
    say(len(todo), 'to do'); out = []
    first = slots[0]
    def one(item):
        with lock: s = free.pop()
        try:
            try: row = item[0](s, item[1])
            except Exception as e: row = dict(cell=str(item[1]), error=f'{type(e).__name__}: {e}'[:900], ssh=s.log())
            say('ROW', LABEL, json.dumps(row)); out.append(row)
        finally:
            s.end()
            with lock: free.append(s)
    if KIND == 'matrix':
        first.restore('second', 'vitest'); first.pools(first.base / 'w1', 'local', 'match-local', 'eager', 'not-run')
        first.sq(first.base / 'w2', 'start'); time.sleep(5)
        got, raw = first.files(first.base / 'w2'); say('SAMPLE', json.dumps(raw)[:2500]); say(first.sq(first.base / 'w2', 'status', '--full').stdout[:2500]); say(first.log()); first.end()
    with cf.ThreadPoolExecutor(SLOTS) as ex: list(ex.map(one, todo))
    Path(WORK, 'rows.json').write_text(json.dumps(out))
main()

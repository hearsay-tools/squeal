"""Row 032-1245. run.py setup <kind> <package> | run.py measure <kind> <package> <track|plain|release> <out>"""
import collections, contextlib, gzip, json, os, random, re, shutil, sqlite3, subprocess as sp, sys, threading, time, uuid
from pathlib import Path

BASE, ASK = Path('/home/runner/p'), Path('/home/runner/squeal-probe')
COMMIT = '73af11115a1b99360b21102962241357a57fc5d6'
REPO = Path(os.environ.get('GITHUB_WORKSPACE', '.')).resolve()
now, sleep = time.monotonic, time.sleep
T0 = now()


def log(*a):
    print(f'[{now() - T0:7.1f}]', *a, flush=True)


class Run:
    def __init__(self, kind, package):
        self.kind, self.bin = kind, Path(package).resolve() / 'bin/squeal'
        self.trees = [BASE / f'w{i}' for i in range(1, 8)]
        self.files, self.goals = (2780, (1, 2, 3, 5, 7)) if kind in ('large', 'aged') else (2550, (1, 2, 3, 5))
        self.ids = {t: str(uuid.uuid4()) for t in self.trees}
        node = os.path.dirname(shutil.which('node'))
        who = {f'GIT_{a}_{b}': v for a in ('AUTHOR', 'COMMITTER') for b, v in (('NAME', 'probe'), ('EMAIL', 'probe@example.org'))}
        for d in ('home', 'tmp', 'run'):
            (BASE / d).mkdir(parents=True, exist_ok=True)
        (BASE / 'run').chmod(0o700)
        self.env = dict(who, HOME=str(BASE / 'home'), PATH=f'{node}:{os.path.dirname(shutil.which("pnpm") or node)}:/usr/bin:/bin', TMPDIR=str(BASE / 'tmp'),
                        XDG_RUNTIME_DIR=str(BASE / 'run'), LANG='C.UTF-8', GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', CI='true')
        self.state = self.trees[0] / '.git/squeal'
        self.phase, self.samples, self.stop = 'start', [], False

    def sh(self, cwd, *args, ok=True, wait=900, **more):
        p = sp.run([str(a) for a in args], cwd=cwd, env=self.env, capture_output=True, text=True, timeout=wait, **more)
        if ok and p.returncode:
            raise RuntimeError(f'{args[:5]} exited {p.returncode}: {p.stdout[-800:]} {p.stderr[-1200:]}')
        return (p.stdout + p.stderr).strip()

    def sq(self, cwd, *args, **more):
        return self.sh(cwd, self.bin, *args, **more)

    def sql(self, query, *args, store='store'):
        try:
            with contextlib.closing(sqlite3.connect(f'file:{self.state}/{store}.sqlite?mode=ro', uri=True, timeout=20)) as db:
                return db.execute(query, args).fetchall()
        except sqlite3.OperationalError as e:
            return [(str(e),)]

    # ---- projects
    def setup(self):
        w = self.trees[0]
        if self.kind == 'real':
            bare = BASE / 'remote.git'
            self.sh(BASE, 'git', 'clone', '-q', '--bare', REPO, bare)
            self.sh(bare, 'git', 'fetch', '-q', '--no-tags', REPO, f'+refs/probe/base:refs/heads/main', f'+refs/squeal/{COMMIT}:refs/squeal/{COMMIT}')
            self.sh(bare, 'git', 'symbolic-ref', 'HEAD', 'refs/heads/main')
            self.sh(BASE, 'git', 'clone', '-q', '-b', 'main', bare, w)
            c = json.loads((w / 'squeal.config.json').read_text())
            c['shared'] = dict(ref='refs/squeal')
            (w / 'squeal.config.json').write_text(json.dumps(c, indent=2) + '\n')
            self.sh(w, 'git', 'commit', '-qam', 'shared results')
        else:
            self.env['SHAPE'] = 'large' if self.kind in ('large', 'aged') else ''
            self.sh(BASE, 'node', REPO / 'bench/gen-project.mjs', w, self.files, '--cases', 17, *([] if self.kind == 'thin' else ['--shape', 'used-plain']))
            # `aged` keeps the defaults: coverage and complexity on.
            (w / 'squeal.config.json').write_text(json.dumps({} if self.kind == 'aged' else dict(coverage=dict(enabled=False))) + '\n')
            self.sh(w, 'npm', 'install', '--no-audit', '--no-fund', '--ignore-scripts')
            self.sh(w, 'git', 'init', '-q', '-b', 'main')
            self.sh(w, 'git', 'add', '.')
            self.sh(w, 'git', 'commit', '-qm', 'first')
        for t in self.trees[1:]:
            self.sh(w, 'git', 'worktree', 'add', '-q', '-b', t.name, t)
            names = self.sh(t, 'git', 'ls-files', 'test').split('\n')
            names = [n for n in names if n.endswith('.test.ts')]
            for f in random.Random(t.name).sample(names, 10):
                (t / f).write_text((t / f).read_text() + f'// {t.name}\n')
            self.sh(t, 'git', 'commit', '-qam', t.name)
        for t in self.trees:
            if self.kind == 'real':
                self.sh(t, 'pnpm', 'install', '--frozen-lockfile', '--ignore-scripts', '--prefer-offline')
            elif t != w:
                self.sh(BASE, 'cp', '-al', w / 'node_modules', t / 'node_modules')
        log('trees ready', self.sh(w, 'git', 'worktree', 'list'))
        if self.kind == 'real':
            return
        sleep(3)
        self.sq(w, 'start')
        end = now() + 1500
        while now() < end:
            sleep(5)
            n = self.sql('select count(key) from test_file_keys')[0][0]
            if n != self.files:
                log('listed', n)
                continue
            said = self.sq(w, 'run', '--all', '--wait', '1200000', ok=False, wait=1300)
            log(said[-600:])
            if 'completed' in said:
                break
        log(self.sq(w, 'status', '--full', ok=False)[:1500])
        log('shape', self.sql("select substr(key,1,instr(key,'.')-1),count(*),sum(length(value)),max(length(value)) from meta where key glob 'observed*.*' group by 1"),
            self.sql('select count(*),sum(length(closure_paths)),max(length(closure_paths)) from test_files'))
        if self.kind == 'aged':
            for _ in range(60):
                sleep(10)
                n = self.sql("select count(*) from sqlite_master", store='code')
                left = self.sq(w, 'status', '--full', ok=False)
                if 'overage' not in left or 'coverage: up to date' in left:
                    break
            log(left[:2500])
        log(self.sq(w, 'stop', ok=False))
        sleep(5)
        if self.kind == 'aged':
            for store in ('store', 'code'):
                with contextlib.closing(sqlite3.connect(self.state / f'{store}.sqlite')) as db:
                    db.execute('pragma wal_checkpoint(truncate)')
            log(self.sh(w, 'node', '--disable-warning=ExperimentalWarning', REPO / 'bench/used-store.mjs', self.state, w, '--scale', 'full', '--no-odd-names', wait=3000)[-1500:])
            log({p.name: p.stat().st_size >> 20 for p in self.state.glob('*.sqlite*')})

    # ---- the daemon from outside
    def pid(self):
        for d in os.scandir('/proc'):
            if d.name.isdigit():
                with contextlib.suppress(OSError):
                    line = Path(d.path, 'cmdline').read_bytes().split(b'\0')
                    if any(x.startswith(b'--serve-live') for x in line) and b'squeal' in line[0]:
                        return int(d.name)

    def status(self, pid):
        with open(f'/proc/{pid}/status') as f:
            return {k: int(v.split()[0]) for k, v in (x.split(':', 1) for x in f) if k in ('RssAnon', 'RssFile', 'VmHWM', 'Threads')}

    def cpu(self, pid):
        with open(f'/proc/{pid}/stat') as f:
            x = f.read().rsplit(')', 1)[1].split()
        return (int(x[11]) + int(x[12])) / 100

    def sampler(self):
        while not self.stop:
            with contextlib.suppress(OSError, TypeError, ValueError, IndexError):
                p = self.pid() if not self.samples or self.samples[-1][2] is None else self.samples[-1][2]
                s = self.status(p)
                self.samples.append((round(now() - T0, 2), self.phase, p, s['RssAnon'], s['Threads'], self.cpu(p)))
            sleep(.1)

    def rss(self):
        return self.samples[-1][3] / 1024 if self.samples else 0

    def quiet(self, most):
        """The daemon used under a tenth of a processor for 6 s and has no child."""
        end, last, since = now() + most, None, now()
        while now() < end:
            c = self.samples[-1][5]
            kids = sp.run(['pgrep', '-P', str(self.samples[-1][2])], capture_output=True, text=True).stdout.split()
            if last is None or c - last[1] > .1 * (now() - last[0]) + .05 or kids:
                since = now()
            last = (now(), c)
            if now() - since > 6:
                return True
            sleep(1)
        return False

    def hook(self, tree, event, **data):
        name = {'SessionStart': 'session-start', 'PostToolBatch': 'post-tool-batch'}[event]
        data |= dict(cwd=str(tree), session_id=self.ids[tree], hook_event_name=event)
        try:
            p = sp.run([str(self.bin), 'hook', 'claude-code', name], cwd=tree, input=json.dumps(data), capture_output=True, text=True, timeout=8,
                       env=dict(self.env, CLAUDE_PLUGIN_ROOT=str(self.bin.parents[1]), CLAUDE_PROJECT_DIR=str(tree)))
            text = (p.stdout + p.stderr).strip()
        except sp.TimeoutExpired:
            text = 'cut'
        if text:
            log(tree.name, event, text[:300].replace('\n', ' '))

    def anon(self, pid):
        """Anonymous MB by kind of mapping: a thread's stack (its stack pointer is in it), the C heap, all others by size."""
        sps = set()
        for t in os.listdir(f'/proc/{pid}/task'):
            r = sp.run(['sudo', 'cat', f'/proc/{pid}/task/{t}/syscall'], capture_output=True, text=True).stdout.split()
            if len(r) >= 2:
                with contextlib.suppress(ValueError):
                    sps.add(int(r[-2], 16))
        text = sp.run(['sudo', 'cat', f'/proc/{pid}/smaps'], capture_output=True, text=True).stdout
        out, at = collections.Counter(), None
        for line in text.split('\n'):
            m = re.match(r'([0-9a-f]+)-([0-9a-f]+) (\S+) \S+ \S+ \S+\s*(.*)', line)
            if m:
                a, b, name = int(m[1], 16), int(m[2], 16), m[4]
                kind = 'thread stacks' if any(a <= s < b for s in sps) else name if name.startswith('[') else 'binary' if name else \
                    'mappings over 1 MB' if b - a >= 1 << 20 else 'mappings under 1 MB'
            elif line.startswith('Anonymous:'):
                out[kind] += int(line.split()[1])
        return {k: round(v / 1024, 1) for k, v in out.items()} | dict(threads=len(sps))

    def mark(self, label):
        pid = self.samples[-1][2]
        got = dict(label=label, at=round(now() - T0, 1), rssAnon=round(self.rss(), 1), peak=round(max((s[3] for s in self.samples if s[1] == self.phase), default=0) / 1024, 1))
        got['kinds'] = self.anon(pid)
        if self.mode != 'release':
            (ASK / 'ask.new').write_text(label)
            (ASK / 'ask.new').rename(ASK / 'ask')
            end = now() + 400
            while not (ASK / f'{label}.done').exists() and now() < end:
                sleep(.2)
            with contextlib.suppress(OSError, ValueError):
                got['probe'] = {k: round(v / 1048576, 1) for k, v in json.loads((ASK / f'{label}.json').read_text()).items()}
            for p in ASK.glob(f'{label}.*'):
                shutil.copy(p, self.out)
            for p in ('maps', 'said'):
                if (ASK / p).exists():
                    shutil.copy(ASK / p, self.out)
        log('MARK', json.dumps(got))
        self.marks.append(got)
        (self.out / 'marks.json').write_text(json.dumps(self.marks, indent=1))

    def edits(self):
        """Files that one to four test files use, five of them."""
        if self.kind != 'real':
            return [f'src/m{i}.ts' for i in (24, 49, 74, 99, 124)]
        b = json.loads(gzip.decompress(sp.run(['git', 'show', f'refs/squeal/{COMMIT}:squeal-results.json.gz'], cwd=BASE / 'remote.git', capture_output=True).stdout))
        n = collections.Counter()
        for f in b['testFiles']:
            for p in (f['closure'] or {}).get('paths', []):
                p = p if isinstance(p, str) else p.get('path', '') if isinstance(p, dict) else ''
                n[p] += 1
        some = sorted(p for p, k in n.items() if 1 <= k <= 4 and p.startswith('src/') and p.endswith('.ts') and (self.trees[0] / p).exists())
        return random.Random(1).sample(some, 5) if len(some) >= 5 else ['src/core/fs/json.ts']

    def measure(self, mode, out, debug=None):
        self.mode, self.out, self.marks = mode, Path(out), []
        self.out.mkdir(parents=True)
        shutil.rmtree(ASK, ignore_errors=True)
        if mode != 'release':
            ASK.mkdir()
            if mode == 'track':
                (ASK / 'track').touch()
        if self.kind == 'aged':                 # as a store in daily use: its hourly prune was just now
            with contextlib.closing(sqlite3.connect(self.state / 'store.sqlite')) as db:
                db.execute("insert or replace into meta(key,value) values('prune:last-at',?)", (str(int(time.time() * 1000)),))
                db.commit()
        if os.environ.get('REMOTE') == '1':
            sys.path.insert(0, str(REPO / 'bench/beta-check/load'))
            import project
            home = BASE / 'home'
            (home / 'there').mkdir(exist_ok=True)
            (home / 'ssh').write_text(project.SSH)
            (home / 'ssh').chmod(0o755)
            self.env['PATH'] = f"{home}:{self.env['PATH']}"
            self.sh(BASE, 'cp', '-al', self.trees[0] / 'node_modules', home / 'there/node_modules')
            (home / '.config/squeal').mkdir(parents=True, exist_ok=True)
            (home / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(self.trees[0]): dict(
                target='fake', runners=['vitest'], lanes='all', start='eager', planning='remote', environmentMode='remote-key',
                whenLost='not-run', diskCheck=dict(enabled=False))})))
        files = self.edits()
        log('edits', files)
        threading.Thread(target=self.sampler, daemon=True).start()
        n = 0
        for goal in self.goals:
            if mode != 'release' and n:
                (ASK / 'ask').write_text('again')
            self.phase = f'list{goal}'
            started = now()
            while n < goal:
                t = self.trees[n]
                n += 1
                log(t.name, self.sq(t, 'start', ok=False)[-300:])
                self.hook(t, 'SessionStart', source='startup')
            sleep(5)
            log('pid', self.samples[-1][2] if self.samples else None, 'caught up', self.quiet(420), round(now() - started), 's')
            log(self.sql('select worktree_id,count(*),count(key) from test_file_keys group by 1'), self.sql('select worktree_id,validity,outcome,count(*) from known_states group by 1,2,3')[:20])
            log(self.sq(self.trees[n - 1], 'status', '--full', ok=False)[:900])
            self.mark(f'{goal}-listed')
            self.phase = f'work{goal}'
            for i in range(12):
                t, f = self.trees[i % n], files[i % len(files)]
                (t / f).write_text((t / f).read_text() + f'// {i}\n')
                self.hook(t, 'PostToolBatch', tool_calls=[dict(tool_name='Write', tool_use_id=str(uuid.uuid4()), tool_input=dict(file_path=str(t / f)))])
                sleep(4)
                if i == 9:
                    self.mark(f'{goal}-work')
            log('work over', self.quiet(240))
            self.phase = f'rest{goal}'
            for i in range(6):
                sleep(30)
                log('rest', (i + 1) * 30, 's', round(self.rss()), 'MB')
            self.mark(f'{goal}-rest')
        if self.kind != 'real':
            # An edit that every test file uses: thousands of results arrive, for minutes, beside the resting worktrees.
            if mode != 'release':
                (ASK / 'ask').write_text('again')
            self.phase, t = f'arrive{n}', self.trees[0]
            f = t / 'src/core.ts'
            f.write_text(f.read_text() + '// all\n')
            self.hook(t, 'PostToolBatch', tool_calls=[dict(tool_name='Write', tool_use_id=str(uuid.uuid4()), tool_input=dict(file_path=str(f)))])
            for i in range(3):
                sleep(80)
                log(self.sql("select validity,outcome,count(*) from known_states where worktree_id=(select id from worktrees where root=?) group by 1,2", str(t)))
                self.mark(f'{n}-arrive{i + 1}')
                self.hook(t, 'PostToolBatch', tool_calls=[dict(tool_name='Read', tool_use_id=str(uuid.uuid4()), tool_input=dict(file_path=str(f)))])
            log('all arrived', self.quiet(900))
            self.phase = f'after{n}'
            sleep(180)
            self.mark(f'{n}-after')
        self.stop = True
        sleep(.3)
        with open(self.out / 'samples.csv', 'w') as f:
            f.writelines(','.join(map(str, s)) + '\n' for s in self.samples)
        sizes = {p.name: p.stat().st_size >> 20 for p in self.state.glob('*.sqlite*')}
        log('store MB', sizes)
        log('shape', self.sql("select substr(key,1,instr(key,'.')-1),count(*),sum(length(value)),max(length(value)) from meta where key glob 'observed*.*' group by 1"),
            self.sql('select count(*),sum(length(closure_paths)),max(length(closure_paths)) from test_files'))
        (self.out / 'stats.txt').write_text(self.sq(self.trees[0], 'ps', '--json', ok=False))
        if mode != 'release':
            for p in ASK.iterdir():
                shutil.copy(p, self.out)


def symbols(binary, out):
    """Names for the return addresses of every stack; inlined callers too, innermost first."""
    maps = (out / 'maps').read_text().split('\n')
    base = min(int(x.split('-')[0], 16) for x in maps if x.rstrip().endswith('/bin/squeal') or 'squeal' in x.split('/')[-1] and '/' in x)
    seen = set()
    for p in out.glob('*.stacks'):
        for line in p.read_text().split('\n'):
            if line:
                seen.update(line.rsplit('\t', 1)[1].split())
    seen = sorted(seen)
    ask = '\n'.join(hex(int(a, 16) - base - 1) for a in seen) + '\n'
    tool = shutil.which('llvm-symbolizer') or sorted(Path('/usr/bin').glob('llvm-symbolizer*'))[-1]
    said = sp.run([str(tool), f'--obj={binary}', '--functions=linkage', '--demangle', '--output-style=JSON'], input=ask, capture_output=True, text=True).stdout
    names = {}
    rows = [json.loads(x) for x in said.split('\n') if x.strip()]
    for a, r in zip(seen, rows):
        names[a] = [f"{s.get('FunctionName', '?')} {'/'.join(s.get('FileName', '').split('/')[-3:])}:{s.get('Line', 0)}" for s in r.get('Symbol', [])]
    (out / 'names.json').write_text(json.dumps(names))
    log('addresses', len(seen), 'named', len(names), 'base', hex(base))


if __name__ == '__main__':
    what, kind, package = sys.argv[1:4]
    r = Run(kind, package)
    if what == 'setup':
        r.setup()
    else:
        try:
            r.measure(*sys.argv[4:7])
        finally:                                # what is there counts, also after a fault
            with open(r.out / 'samples.csv', 'w') as f:
                f.writelines(','.join(map(str, s)) + '\n' for s in r.samples)
            if r.mode == 'track' and (r.out / 'maps').exists():
                symbols(sys.argv[6], r.out)

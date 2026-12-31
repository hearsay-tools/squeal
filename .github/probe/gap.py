"""PROBE ONLY (032-1256): what every command and hook says while the listing after a new file is held.
gap.py gap <package folder> <new work folder> <result.json>
gap.py back <package folder> <new work folder> <result.json> <older package folder>"""
import contextlib, json, os, shutil, signal, sqlite3, subprocess as sp, sys, threading, time
from pathlib import Path
now, sleep = time.monotonic, time.sleep
FILES = 40


class Hold(threading.Thread):
    """Stops the process that lists the tests of one worktree, whenever it starts. The daemon itself goes on."""
    def __init__(self, tree):
        super().__init__(daemon=True)
        self.tree, self.on, self.held = str(tree), True, set()

    def hosts(self):
        for d in os.scandir('/proc'):
            if d.name.isdigit():
                with contextlib.suppress(OSError):
                    if b'runner-host' in Path(d.path, 'cmdline').read_bytes() and os.readlink(d.path + '/cwd') == self.tree:
                        yield int(d.name)

    def run(self):
        while self.on:
            for pid in self.hosts():
                if pid not in self.held:
                    with contextlib.suppress(OSError):
                        os.kill(pid, signal.SIGSTOP)
                        self.held.add(pid)
            sleep(.004)

    def end(self):
        self.on = False
        self.join()
        for pid in self.held:
            with contextlib.suppress(OSError):
                os.kill(pid, signal.SIGCONT)


class World:
    def __init__(self, package, work):
        self.package, self.base, self.tree, self.peer = package, work, work / 'w1', work / 'w2'
        self.older = False                      # an older daemon runs, which does not know the one row
        self.sid, self.said = '11111111-1111-4111-8111-111111111111', []
        for d in ('home', 'tmp', 'run', 'w1/src', 'w1/test', 'w1/shadow'):
            (work / d).mkdir(parents=True)
        (work / 'run').chmod(0o700)
        node = os.path.dirname(shutil.which('node'))
        who = {f'GIT_{a}_{b}': v for a in ('AUTHOR', 'COMMITTER') for b, v in (('NAME', 'gap'), ('EMAIL', 'gap@example.org'))}
        self.env = dict(who, HOME=str(work / 'home'), PATH=f'{node}:/usr/bin:/bin', TMPDIR=str(work / 'tmp'), XDG_RUNTIME_DIR=str(work / 'run'),
                        LANG='C.UTF-8', GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1')
        self.write()

    def write(self):
        t = self.tree
        put = lambda p, s: (t / p).write_text(s)
        put('.gitignore', 'node_modules/\n')
        put('package.json', json.dumps(dict(name='gap', private=True, type='module', devDependencies=dict(vitest='5.0.3', vite='8.4.0'))))
        put('vitest.config.mjs', 'export default { test: { include: ["test/*.test.mjs"], maxWorkers: 2 } };\n')
        put('squeal.config.json', json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'), coverage=dict(enabled=False), lint=dict(enabled=False))))
        put('shadow/near.js', 'export default 2;\n')
        for i in range(8):
            put(f'src/m{i}.mjs', f'export const value = {i};\n')
        for i in range(FILES):
            want = 99 if i == 5 else i % 8
            put(f'test/f{i:02}.test.mjs', f"import {{ expect, it }} from 'vitest';\nimport {{ value }} from '../src/m{i % 8}.mjs';\nit('f{i:02} reads', () => expect(value).toBe({want}));\nit('f{i:02} second', () => {{}});\nit.skip('f{i:02} skipped', () => {{}});\n")
        put('test/near.test.mjs', "import { expect, it } from 'vitest';\nimport near from '../shadow/near';\nit('near', () => expect(near).toBe(2));\n")
        self.run('npm', 'install', '--no-audit', '--no-fund', '--ignore-scripts')
        self.git('init', '-q', '-b', 'main'); self.git('add', '.'); self.git('commit', '-qm', 'first')
        put('src/m7.mjs', 'export const value = 7; // second\n')
        self.git('commit', '-qam', 'second')

    def run(self, *args, ok=True, wait=120, cwd=None, text=None):
        p = sp.run([str(a) for a in args], cwd=cwd or self.tree, env=self.env, capture_output=True, text=True, timeout=wait, input=text)
        if ok and p.returncode:
            raise RuntimeError(f'{args[:4]} exited {p.returncode}: {p.stdout[-600:]} {p.stderr[-900:]}')
        return p.returncode, p.stdout, p.stderr

    def git(self, *args, **k):
        return self.run('git', *args, **k)

    def words(self, package):
        return [package / 'bin/squeal'] if (package / 'bundle.json').exists() else ['node', '--disable-warning=ExperimentalWarning', package / 'dist/cli/squeal.mjs']

    def sq(self, *args, package=None, **k):
        return self.run(*self.words(package or self.package), *args, ok=False, **k)

    def say(self, name, *args, **k):
        t = now()
        try:
            got = self.sq(*args, **k)
        except sp.TimeoutExpired:
            got = ('timeout', '', '')
        self.said.append(dict(name=name, what=' '.join(map(str, args)), code=got[0], out=got[1], err=got[2], took=round(now() - t, 2)))

    def hook(self, name, harness, event, cwd=None, sid=None, **data):
        cwd = cwd or self.tree
        sid, camel = sid or self.sid, ''.join(x.capitalize() for x in event.split('-'))
        call = dict(cwd='.', conversationId=sid, hookEventName=camel) if harness == 'antigravity' else \
            dict(cwd=str(cwd), session_id=sid, hook_event_name=camel, transcript_path=str(self.base / f'{sid}.jsonl'), permission_mode='default')
        call |= data
        self.say(name, 'hook', harness, event, cwd=cwd, text=json.dumps(call), wait=8)

    def sql(self, query, *args):
        try:
            with contextlib.closing(sqlite3.connect(f'file:{self.tree}/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=5)) as db:
                return db.execute(query, args).fetchall()
        except sqlite3.OperationalError:
            return []

    def wt(self, tree):
        got = self.sql('select id from worktrees where root=?', str(tree)) or self.sql('select id from worktrees where path=?', str(tree))
        return got[0][0]

    def rested(self, tree):
        with contextlib.suppress(IndexError):
            wt = self.wt(tree)
            n = self.sql('select count(key),count(*),sum(pending is not null) from test_file_keys where worktree_id=?', wt)
            bad = self.sql("select count(*) from known_states where worktree_id=? and validity<>'current'", wt)
            return not self.gap(tree) and n[0][0] == n[0][1] >= FILES and not n[0][2] and not bad[0][0]
        return False

    def gap(self, tree):
        """Nothing of the worktree is proven: in its rows, or in the one row."""
        wt = self.wt(tree)
        mark = not self.older and self.sql("select count(*) from meta where key='dev.withdrawn.'||?", wt)[0][0]
        return bool(mark or not self.sql('select count(key) from test_file_keys where worktree_id=?', wt)[0][0])

    def until(self, what, seconds=120):
        end = now() + seconds
        while now() < end:
            if what():
                return True
            sleep(.02)
        return False

    def rest(self, tree, why):
        end, since = now() + 120, None
        while now() < end:
            since = (since or now()) if self.rested(tree) else None
            if since and now() - since > 1.5:
                return
            sleep(.05)
        raise RuntimeError(f'no rest: {why}: ' + self.sq('status', '--full', cwd=tree)[1][-1500:])

    def all(self, when):
        """Reads first, then what asks for a run."""
        t, one = self.tree, 'test/f01.test.mjs'
        for args in ('status', 'status --full', 'status --notes', 'status --json', f'status {one}', 'status test/f05.test.mjs', 'status src/m1.mjs', 'status test',
                     f'status {one} --json', f'status {one} --check second', 'status --wait 700', f'status --wait 700 {one}', f'status --wait 700 --json {one} test/f05.test.mjs',
                     'status --at HEAD~1', f'status --at HEAD~1 {one}', 'status --at HEAD~1 --full src/m7.mjs', 'why f01 reads', 'why f05 reads', 'why --json f05 reads',
                     'failures', 'failures --per-check', 'failures --all-worktrees --json', 'checks', 'checks --json', 'impact src/m1.mjs', 'impact', 'reach src/m1.mjs', 'ps --repo', 'ps --repo --json',
                     'setup --plan', 'code', 'ci proof --against HEAD~1', f'proof {one} --base HEAD~1 --timeout 20'):
            head, *rest = args.split(' ')
            rest = [' '.join(rest[len(rest) - 2:])] if head == 'why' and len(rest) == 2 else rest[:-2] + [' '.join(rest[-2:])] if head == 'why' else rest
            self.say(f'{when}: {args}', head, *rest, wait=60)
        out = self.base / f'{when}.json.gz'
        self.say(f'{when}: export', 'export', '--out', out)
        self.say(f'{when}: import', 'import', out, '--dry-run')
        for args in ('status', f'status {one}', 'status test/f05.test.mjs', 'failures --all-worktrees', 'why f01 reads'):
            head, *rest = args.split(' ')
            self.say(f'{when}: other worktree: {args}', head, *([' '.join(rest)] if head == 'why' else rest), cwd=self.peer)
        f, src = str(t / one), str(t / 'src/m1.mjs')
        edit = dict(file_path=src, old_string='value = 1', new_string='value = 1')
        for h in ('claude-code', 'codex'):
            who = dict(sid=self.sid if h == 'claude-code' else self.sid.replace('1', '2'))
            self.hook(f'{when}: {h} session-start', h, 'session-start', sid=f'{len(self.said):08}-1111-4111-8111-111111111111', source='startup')
            self.hook(f'{when}: {h} prompt', h, 'user-prompt-submit', prompt='go on', **who)
            self.hook(f'{when}: {h} pre edit', h, 'pre-tool-use', tool_name='Edit', tool_use_id='a', tool_input=edit, **who)
            self.hook(f'{when}: {h} pre test', h, 'pre-tool-use', tool_name='Bash', tool_use_id='b', tool_input=dict(command=f'npx vitest run {one}'), **who)
            self.hook(f'{when}: {h} pre suite', h, 'pre-tool-use', tool_name='Bash', tool_use_id='c', tool_input=dict(command='npx vitest run'), **who)
            if h == 'claude-code':
                self.hook(f'{when}: {h} batch', h, 'post-tool-batch', tool_calls=[dict(tool_name='Read', tool_use_id='d', tool_input=dict(file_path=f))], **who)
            else:
                self.hook(f'{when}: {h} post', h, 'post-tool-use', tool_name='Bash', tool_use_id='d', tool_input=dict(command='true'), tool_response='', **who)
            self.hook(f'{when}: {h} stop', h, 'stop', stop_hook_active=False, **who)
        self.hook(f'{when}: antigravity invocation', 'antigravity', 'pre-invocation', sid=self.sid.replace('1', '3'))
        self.hook(f'{when}: other worktree prompt', 'claude-code', 'user-prompt-submit', cwd=self.peer, sid=self.sid.replace('1', '4'), prompt='go on')
        # These ask for runs, which cannot start before the listing.
        for args in ('retry test/f05.test.mjs', 'retry --cancel test/f05.test.mjs', f'run --all --wait 500', 'hold -- true'):
            self.say(f'{when}: {args}', *args.split(' '), wait=60)
        self.hook(f'{when}: session-end', 'claude-code', 'session-end', reason='other', sid=self.sid.replace('1', '5'))

    def begin(self):
        self.sq('start')
        self.rest(self.tree, 'first')
        self.git('worktree', 'add', '-q', '--detach', self.peer)
        self.run('cp', '-al', self.tree / 'node_modules', self.peer / 'node_modules')
        self.sq('start', cwd=self.peer)
        self.rest(self.peer, 'the other worktree')
        for h, s in (('claude-code', self.sid), ('codex', self.sid.replace('1', '2')), ('antigravity', self.sid.replace('1', '3'))):
            self.hook(f'begin: {h}', h, 'session-start', source='startup', sid=s)
        self.hook('begin: other', 'claude-code', 'session-start', source='startup', sid=self.sid.replace('1', '4'), cwd=self.peer)

    def held(self, name, do, then):
        hold = Hold(self.tree); hold.start(); sleep(.05)
        do()
        try:
            seen = self.until(lambda: self.gap(self.tree), 20)
            then()
            still = self.gap(self.tree)
        finally:
            hold.end()
        print(name, 'gap seen', seen, 'and still there after the commands', still, 'hosts held', len(hold.held), flush=True)
        self.said.append(dict(name=f'{name}: the gap', out=str([seen, still])))
        return seen and still


def gap(w):
    w.begin()
    w.all('rest')
    w.rest(w.tree, 'after the commands at rest')
    ok = []
    for name, do in (('new file', lambda: (w.tree / 'note.txt').write_text('x\n')),
                     ('shadow', lambda: (w.tree / 'shadow/near.mjs').write_text('export default 3;\n')),
                     ('new test', lambda: (w.tree / 'test/new.test.mjs').write_text("import { it } from 'vitest';\nit('new', () => {});\n"))):
        ok.append(w.held(name, do, lambda: w.all(name)))
        w.rest(w.tree, name)
        w.say(f'{name}: after: status', 'status')
        w.say(f'{name}: after: near', 'status', 'test/near.test.mjs')
        w.hook(f'{name}: after: prompt', 'claude-code', 'user-prompt-submit', prompt='go on')
    return ok


def kill(w):
    pids = []
    for d in os.scandir('/proc'):
        if d.name.isdigit():
            with contextlib.suppress(OSError):
                line = Path(d.path, 'cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace')
                if str(w.base) in line + os.readlink(d.path + '/cwd') and int(d.name) != os.getpid():
                    pids.append((int(d.name), line[:160]))
    for pid, _ in pids:
        with contextlib.suppress(OSError):
            os.kill(pid, signal.SIGKILL)
    sleep(.5)
    return pids


def back(w, older):
    """A new file takes another answer to near.test.mjs. The daemon ends in the gap, an older version goes on, and then this one again."""
    out = []
    wrong, right = w.tree / 'shadow/near.mjs', lambda: w.rested(w.tree)
    w.begin()
    w.sq('stop', cwd=w.peer)
    for how in ('stop', 'kill', 'dead'):
        said = []
        def end():
            print(how, w.sq('stop')[1].strip()[:200] if how == 'stop' else kill(w), flush=True)
        if how == 'dead':                       # the control: no gap, the file comes when nobody looks
            w.sq('start'); w.rest(w.tree, how); kill(w)
            wrong.write_text('export default 3;\n')
        else:
            w.held(how, lambda: wrong.write_text('export default 3;\n'), end)
        left = w.sql("select key from meta where key like 'dev.withdrawn.%'"), w.sql('select count(key) from test_file_keys where worktree_id=?', w.wt(w.tree))
        ask = lambda who, package: said.append((round(now() - t, 2), who, w.sq('status', 'test/near.test.mjs', package=package)[1][:260]))
        t = now()
        ask('older, no daemon', older)
        a = now()
        w.older = True
        asks = []
        def meanwhile():
            while now() - a < 8:
                b = now(); code, text, _ = w.sq('status', 'test/near.test.mjs', package=older)
                asks.append((round(b - a, 2), round(now() - a, 2), {0: 'PASS', 1: 'fail', 3: 'no verdict'}.get(code, code), ' ~ '.join(text.split('\n')[1:5])[:220]))
        thread = threading.Thread(target=meanwhile); thread.start()
        w.sq('start', package=older)
        thread.join()
        first = None
        while now() - a < 60:
            ask('older', older)
            text = said[-1][2]
            if 'FAIL' in text or ' fail' in text.lower():
                first = round(now() - a, 2)
                break
        w.until(right, 60)
        ask('older, at rest', older)
        w.sq('stop', package=older)
        w.older = False
        t = now()
        ask('this one again, no daemon', w.package)
        w.sq('start')
        for _ in range(5):
            ask('this one again', w.package)
        w.rest(w.tree, 'this one again')
        ask('this one again, at rest', w.package)
        wrong.unlink()
        w.until(lambda: not right(), 5)
        w.rest(w.tree, 'removed')
        out.append(dict(how=how, left=left, until_the_older_knows=first, asks=[x for i, x in enumerate(asks) if not i or asks[i - 1][2] != x[2]], said=said))
        print(json.dumps(out[-1], indent=1), flush=True)
    return out


mode, package, work, result = sys.argv[1], *(Path(x).resolve() for x in sys.argv[2:5])
w = World(package, work)
error = got = None
try:
    got = gap(w) if mode == 'gap' else back(w, Path(sys.argv[5]).resolve())
except Exception as e:
    import traceback
    error = traceback.format_exc()
    print(error)
finally:
    Path(result).write_text(json.dumps(dict(got=got, error=error, said=w.said, base=str(work), package=str(package)), indent=1))
    kill(w)
sys.exit(1 if error or (mode == 'gap' and not all(got)) else 0)

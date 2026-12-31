"""What a session hears of a function that goes over the complexity limit while
no daemon runs (1222), or during the first count (1269). argv: side command [case...]"""
import contextlib, json, os, signal, sqlite3, subprocess as sp, sys, tempfile, time
from pathlib import Path as P

side, plugin, wanted = sys.argv[1], sys.argv[2], sys.argv[3:]
tmp = P(os.environ['TMPDIR']) / side
tmp.mkdir(mode=0o700, parents=True, exist_ok=True)
LOW = 'export function subject(x){return x;}\n'
HIGH = 'export function subject(x){if(x) return 1; if(!x) return 2; return 3;}\n'


def over(name):
    return 'export function %s(x){if(x) return 1; if(!x) return 2; return 3;}\n' % name


class Repo:
    def __init__(self, files=4, functions=1):
        home = P(tempfile.mkdtemp(dir=tmp))
        self.root = home / 'r'
        (self.root / 'src').mkdir(parents=True)
        (self.root / 'node_modules').mkdir()
        self.env = dict(HOME=str(home), TMPDIR=str(home), XDG_RUNTIME_DIR=str(home), PATH=os.environ['PATH'],
                        CLAUDE_CODE_SESSION_ATTENDED='1', GIT_NO_REPLACE_OBJECTS='1')
        self.write('.gitignore', 'node_modules/\n')
        self.write('package.json', '{"type":"module"}')
        self.write('x.test.mjs', "import test from 'node:test';test('works',()=>{});\n")
        self.write('squeal.config.json', json.dumps({
            'nodeTest': [{'name': 'app', 'include': ['**/*.test.mjs']}], 'baseline': {'onStart': 'lookup-only'},
            'coverage': {'enabled': False}, 'complexity': {'enabled': True, 'threshold': 2, 'include': ['src/**/*.js']}}))
        self.write('src/edit.js', LOW)
        for i in range(files):
            self.write(f'src/f{i}.js', ''.join(f'export function a{i}_{j}(x){{return x+{j};}}\n' for j in range(functions)))
        self.write('src/old.js', over('OLD'))
        self.do('git', 'init', '-qb', 'main')
        self.commit('init')
        self.at = {}

    def write(self, path, text):
        (self.root / path).write_text(text)

    def do(self, *args, cwd=None, **more):
        out = sp.run(args, cwd=cwd or self.root, env=self.env, text=True, capture_output=True, timeout=120, **more)
        if out.returncode:
            print('  EXIT', out.returncode, args[-3:], (out.stdout + out.stderr)[-400:])
        return out.stdout

    def commit(self, name, cwd=None):
        self.do('git', 'add', '-A', cwd=cwd)
        self.do('git', '-c', 'user.name=T', '-c', 'user.email=t@example.org', 'commit', '-qm', name, cwd=cwd)

    def cli(self, *args):
        return self.do(*([plugin] if side == 'rust' else [plugin + '/bin/squeal']), *args)

    def hook(self, name='post-tool-batch', event='PostToolBatch', who='s'):
        body = dict(cwd=str(self.root), hook_event_name=event, source='startup')
        body['session_id'] = who
        body['tool_calls'] = [{'tool_name': 'Edit'}]
        cmd = [plugin, 'hook', 'claude-code', name]
        if side == 'stable':
            cmd = ['node', '--disable-warning=ExperimentalWarning', f'{plugin}/dist/{name}.mjs']
        out = self.do(*cmd, input=json.dumps(body))
        try:
            text = json.loads(out)['hookSpecificOutput']['additionalContext'] if out.strip() else ''
        except (ValueError, KeyError):
            text = out
        lines = [x.strip() for x in text.splitlines()]
        print('   ', name, '|', ' / '.join(x for x in lines if 'omplexity' in x or 'code lists' in x) or '-')
        return text

    def sql(self, name, query):
        db = self.root / '.git/squeal' / name
        if not db.exists():
            return []
        try:
            with contextlib.closing(sqlite3.connect(db.as_uri() + '?mode=ro', uri=True, timeout=2)) as c:
                return c.execute(query).fetchall()
        except sqlite3.OperationalError:
            return []

    def until(self, what, ready):
        end = time.monotonic() + 40
        while time.monotonic() < end:
            if ready():
                return
            time.sleep(.01)
        print('  NOT REACHED', what, self.facts())

    def counted(self, path, value):
        self.until(f'{path}={value}', lambda: (value,) in self.sql('code.sqlite', "SELECT s.value FROM states s JOIN checks c ON c.id=s.check_id WHERE c.path='%s' AND s.measure='complexity' AND s.worktree_id NOT LIKE '%% recount'" % path))
        time.sleep(.4)

    def facts(self):
        return dict(
            revisions=self.sql('store.sqlite', "SELECT number,trigger,substr(changes,1,90) FROM revisions ORDER BY number"),
            registered=self.sql('store.sqlite', "SELECT key,value FROM meta WHERE key LIKE '%egistered%'"),
            transitions=self.sql('code.sqlite', "SELECT c.qualified_name,t.kind,t.revision FROM transitions t JOIN checks c ON c.id=t.check_id"),
            views=self.sql('code.sqlite', "SELECT c.qualified_name,v.told FROM views v JOIN checks c ON c.id=v.check_id"),
            passes=self.sql('code.sqlite', "SELECT substr(key,1,8),substr(value,1,70) FROM meta WHERE key LIKE 'pass:%' OR key LIKE 'recount:%'"))

    def daemons(self):
        root, found = os.fsencode(self.root), []
        for f in P('/proc').glob('[0-9]*/cmdline'):
            try:
                cmd = f.read_bytes().split(b'\0')
            except OSError:
                continue
            if (b'--serve-live-inherited' in cmd and root + b'/.git' in b' '.join(cmd)) or (b'daemon' in cmd and root in cmd):
                found.append(int(f.parent.name))
        return found

    def end(self, how):
        ids = self.daemons()
        for pid in ids:
            os.kill(pid, how)
        self.until('daemon ended', lambda: not self.daemons())
        if len(ids) != 1:
            print('  DAEMONS', ids)


def offline(kind, how, first, pause=0):
    r = Repo()
    r.hook('session-start', 'SessionStart', who='before')
    r.counted('src/edit.js', 1)
    r.end(how)
    if kind == 'edit':
        r.write('src/edit.js', HIGH)
    else:
        peer = r.root.parent / 'peer'
        r.do('git', 'clone', '-q', '.', str(peer))
        (peer / 'src/edit.js').write_text(HIGH)
        r.commit('brought', cwd=peer)
        r.do('git', 'pull', '-q', '--ff-only', str(peer), 'main')
    time.sleep(pause)
    if first == 'daemon':
        r.cli('start')
        r.counted('src/edit.js', 3)
    said = r.hook('session-start', 'SessionStart')
    r.counted('src/edit.js', 3)
    said += ''.join(r.hook() for _ in range(3))
    print('  FACTS', r.facts())
    r.write('src/edit.js', LOW)
    r.counted('src/edit.js', 1)
    later = r.hook() + r.hook()
    print('RESULT', side, kind, how.name, 'first:' + first, 'pause', pause, 'FAIL', said.count('FAIL complexity'), 'PASS after the repair', later.count('PASS complexity'))
    r.cli('stop')


def first_count(when):
    r = Repo(900, 40)
    start = time.monotonic()
    r.hook('session-start', 'SessionStart')
    if when == 'during':
        r.until('count began', lambda: r.sql('code.sqlite', "SELECT 1 FROM states LIMIT 1") or r.sql('code.sqlite', "SELECT 1 FROM counts LIMIT 1"))
    elif when == 'after':
        r.counted('src/edit.js', 1)
        r.hook()
    done = bool(r.sql('code.sqlite', "SELECT 1 FROM meta WHERE key LIKE 'pass:%'"))
    print('   added at %.2f s, first count done: %s' % (time.monotonic() - start, done))
    r.write('src/new.js', over('INTRODUCED'))
    r.counted('src/new.js', 3)
    r.counted('src/edit.js', 1)
    print('   counted at %.2f s' % (time.monotonic() - start))
    said = ''.join(r.hook() for _ in range(2)) + r.hook('user-prompt-submit', 'UserPromptSubmit') + r.hook()
    print('  FACTS', {k: v[-5:] for k, v in r.facts().items()})
    r.write('src/new.js', LOW.replace('subject', 'INTRODUCED'))
    r.counted('src/new.js', 1)
    later = r.hook() + r.hook()
    print('RESULT', side, 'first count', when, 'done', done, 'named', said.count('FAIL complexity: INTRODUCED'), 'old named', said.count('OLD ('), 'PASS after the repair', later.count('PASS complexity'))
    r.cli('stop')


CASES = {
    'edit-kill': lambda: offline('edit', signal.SIGKILL, 'hook'), 'pull-kill': lambda: offline('pull', signal.SIGKILL, 'hook'),
    'kill-5': lambda: offline('edit', signal.SIGKILL, 'hook', 5), 'kill-45': lambda: offline('edit', signal.SIGKILL, 'hook', 45),
    'pull-term': lambda: offline('pull', signal.SIGTERM, 'hook'),
    'edit-term': lambda: offline('edit', signal.SIGTERM, 'hook'), 'edit-daemon': lambda: offline('edit', signal.SIGTERM, 'daemon'),
    'first-during': lambda: first_count('during'), 'first-early': lambda: first_count('early'), 'first-after': lambda: first_count('after'),
}
for name in wanted or CASES:
    for turn in range(2):
        print('CASE', side, name, turn, flush=True)
        try:
            CASES[name]()
        except Exception as e:
            print('  BROKE', repr(e)[:300])

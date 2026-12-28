"""Independent, black-box review of row 1097. Runs only on GitHub runners."""
import concurrent.futures, json, os, pathlib, shutil, signal, sqlite3, subprocess, sys, tempfile, time, traceback
HERE = pathlib.Path(__file__).resolve().parent
OUT = pathlib.Path('review-output').resolve()
OUT.mkdir(exist_ok=True)
BINARIES = pathlib.Path(sys.argv[2]).resolve()

def wait_for(fn, seconds):
    until = time.monotonic() + seconds
    while True:
        value = fn()
        if value:
            return value
        if time.monotonic() >= until:
            return None
        time.sleep(.05)

class Fixture:
    def __init__(self, build, name, policy='wait', phase='', stack=None, remote=True):
        self.began = time.monotonic()
        self.name = name + '-' + build
        self.home = pathlib.Path(tempfile.mkdtemp(prefix='rev1097-', dir='/tmp'))
        self.root = self.home / 'repo'
        self.root.mkdir()
        self.binary = BINARIES / ('binary-' + build) / 'squeal'
        self.env = {'HOME': str(self.home), 'TMPDIR': str(self.home), 'XDG_RUNTIME_DIR': str(self.home),
                    'PATH': str(self.home) + ':' + os.environ['PATH'], 'GIT_NO_REPLACE_OBJECTS': '1'}
        self.config = {'nodeTest': [{'name': 'app', 'include': ['**/*.test.mjs']}], 'coverage': {'enabled': False},
                       'baseline': {'onStart': 'lookup-only'}, 'stop': {'waitMs': 0}}
        self.write_config()
        self.test = self.root / 'x.test.mjs'
        self.test.write_text("import test from 'node:test'; import fs from 'node:fs'; import os from 'node:os';\n"
                             "test('probe',async()=>{fs.appendFileSync(os.homedir()+'/executions','x\\n'); await new Promise(r=>setTimeout(r,400));});\n")
        (self.root / 'node_modules').mkdir()
        for args in (['init', '-q'], ['add', '.'], ['-c', 'user.name=Review', '-c', 'user.email=review@example.invalid', 'commit', '-qm', 'fixture']):
            subprocess.run(['git'] + args, cwd=self.root, env=self.env, check=True, capture_output=True)
        self.pool_file = self.home / '.config/squeal/pools.json'
        self.pool_file.parent.mkdir(parents=True)
        pool = {'target': 'fake', 'maxLeases': 1, 'runners': ['node-test'], 'lanes': 'all', 'planning': 'remote',
                'whenLost': 'not-run', 'diskCheck': {'enabled': False}}
        names = stack or ['box']
        if remote:
            self.pool_file.write_text(json.dumps({'pools': {n: pool for n in names}, 'repositories': {
                str(self.root): {'start': 'on-demand', 'whenFull': policy, 'stack': names}}}))
        shutil.copyfile(HERE / 'fake_ssh.py', self.home / 'ssh')
        (self.home / 'ssh').chmod(0o700)
        if phase:
            (self.home / 'phase').write_text(phase)
        self.calls = []
        self.call('start', timeout=20)
    def write_config(self):
        (self.root / 'squeal.config.json').write_text(json.dumps(self.config))
    def call(self, *args, timeout=25):
        began = time.monotonic()
        try:
            p = subprocess.run([str(self.binary), *args], cwd=self.root, env=self.env, capture_output=True, text=True, timeout=timeout)
            result = {'args': list(args), 'exit': p.returncode, 'ms': round((time.monotonic()-began)*1000), 'stdout': p.stdout, 'stderr': p.stderr}
        except subprocess.TimeoutExpired as e:
            result = {'args': list(args), 'exit': None, 'ms': round((time.monotonic()-began)*1000), 'stdout': str(e.stdout), 'stderr': str(e.stderr), 'unfinished': True}
        self.calls.append(result)
        return result
    def spawn(self, *args):
        return subprocess.Popen([str(self.binary), *args], cwd=self.root, env=self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    def finish(self, p, timeout=25):
        try:
            stdout, stderr = p.communicate(timeout=timeout)
            r = {'exit': p.returncode, 'stdout': stdout, 'stderr': stderr}
        except subprocess.TimeoutExpired:
            p.kill()
            stdout, stderr = p.communicate()
            r = {'exit': None, 'stdout': stdout, 'stderr': stderr, 'unfinished': True}
        self.calls.append(r)
        return r
    def open(self):
        (self.home / 'go').touch()
    def count(self, table='runs'):
        try:
            with sqlite3.connect(f'file:{self.root}/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=.2) as db:
                return db.execute('select count(*) from ' + table).fetchone()[0]
        except sqlite3.Error:
            return 0
    def wakes(self):
        p = self.home / 'ssh.jsonl'
        return len(p.read_text().splitlines()) if p.exists() else 0
    def executions(self):
        paths = [self.home / 'executions', self.home / 'there/executions']
        return sum(len(p.read_text().splitlines()) for p in paths if p.exists())
    def snapshot(self):
        r = self.call('status', '--json', timeout=5)
        try:
            return json.loads(r['stdout'])
        except Exception:
            return {'invalid': r}
    def wait_current(self, timeout=12):
        until = time.monotonic() + timeout
        final = None
        while time.monotonic() < until:
            final = self.snapshot()
            # Unnamed snapshots never request validation. Require an actually current file.
            if final.get('completeness', {}).get('current', -1) == 1:
                return round((time.monotonic()-self.began)*1000), final
            time.sleep(.15)
        return None, final
    def save(self):
        dest = OUT / self.name
        dest.mkdir(exist_ok=True)
        (dest / 'calls.json').write_text(json.dumps(self.calls, indent=2))
        for pattern in ('*.jsonl', 'there/executions', 'executions', 'repo/.git/squeal/logs/*'):
            for p in self.home.glob(pattern):
                if p.is_file():
                    shutil.copyfile(p, dest / p.name)
    def close(self):
        self.open()
        (self.home / 'hold-list').unlink(missing_ok=True)
        self.call('stop', timeout=15)
        self.save()
        # Only the uniquely owned fixture is removed; no live store or wildcard deletion.
        shutil.rmtree(self.home)

def emit(row):
    print(json.dumps(row, sort_keys=True), flush=True)
    with (OUT / 'rounds.jsonl').open('a') as f:
        f.write(json.dumps(row, sort_keys=True) + '\n')

def smoke():
    for build in ('base', 'head'):
        f = Fixture(build, 'smoke')
        try:
            f.open()
            first = f.call('run', '--all', '--wait', '20000')
            emit({'case': 'smoke', 'build': build, 'client': first, 'runs': f.count(), 'executions': f.executions(), 'snapshot': f.snapshot()})
            for filename in ('ssh.jsonl', 'wire-in.jsonl', 'wire-out.jsonl'):
                p = f.home / filename
                print(filename, p.read_text() if p.exists() else 'absent', flush=True)
        finally:
            f.close()

if __name__ == '__main__':
    assert os.environ.get('GITHUB_ACTIONS') == 'true', 'This probe must not run on the review host'
    if sys.argv[1] == 'smoke':
        smoke()

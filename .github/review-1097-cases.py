"""Independent, black-box review of row 1097. Runs only on GitHub runners."""
import concurrent.futures, json, os, pathlib, shutil, signal, sqlite3, subprocess, sys, tempfile, time, traceback
HERE = pathlib.Path(__file__).resolve().parent / 'review-1097'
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
                    'PATH': str(self.home) + ':' + os.environ['PATH'], 'GIT_NO_REPLACE_OBJECTS': '1',
                    'SQUEAL_RUNNER_HOST': str(HERE.parent.parent / 'plugins/claude-code/dist/cli/squeal.mjs')}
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
            if final.get('testFileCounts', {}).get('current', -1) == 1:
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
            assert first['exit'] == 0 and f.count() == 1 and f.executions() == 1, 'smoke fixture failed'
            for filename in ('ssh.jsonl', 'wire-in.jsonl', 'wire-out.jsonl'):
                p = f.home / filename
                print(filename, p.read_text() if p.exists() else 'absent', flush=True)
        finally:
            f.close()


def a_round(phase, policy, round_no):
    compared = {'case': 'A', 'phase': phase, 'whenFull': policy, 'round': round_no, 'values': {}}
    for build in ('base', 'head'):
        f = Fixture(build, f'A-{phase}-{policy}-{round_no}', policy, '' if phase == 'before-listing' else phase)
        try:
            if phase == 'before-listing':
                (f.home / 'refuse').touch()
            f.open()
            asked = f.call('run', '--all', '--wait', '20000')
            hit = (phase == 'before-listing' and (f.home / 'ssh-entered').exists()) or (f.home / ('hit-' + phase)).exists()
            before = f.snapshot()
            # Let the failed walk settle before the fake machine returns.
            time.sleep(.3)
            (f.home / 'refuse').unlink(missing_ok=True)
            current_ms, snap = f.wait_current(75 if policy == 'wait' and phase in ('before-listing', 'at-bind') else 15)
            time.sleep(.7)
            compared['values'][build] = {'client': asked, 'lossHit': hit, 'runs': f.count(), 'executions': f.executions(),
                                          'poolCalls': f.wakes(), 'allCurrentMs': current_ms, 'before': before, 'after': snap,
                                          'unfinished': not hit or asked['exit'] is None}
        except Exception as e:
            compared['values'][build] = {'unfinished': True, 'error': repr(e), 'trace': traceback.format_exc()}
        finally:
            f.close()
    emit(compared)
    return compared

def retained(f, force=False):
    args = ['run', '--all'] + (['--force'] if force else []) + ['--wait', '1500']
    r = f.call(*args, timeout=8)
    assert (f.home / 'ssh-entered').exists(), 'request did not enter fake SSH'
    assert r['exit'] == 3, r
    return r

def b_round(case, round_no=1):
    compared = {'case': 'B', 'name': case, 'round': round_no, 'values': {}}
    for build in ('base', 'head'):
        f = Fixture(build, f'B-{case}-{round_no}', 'not-run' if case == 'empty-walk' else 'wait', remote=case != 'local')
        try:
            second = None
            hook = None
            if case == 'local':
                f.open()
                first = f.call('run', '--all', '--wait', '20000')
            else:
                if case == 'settings':
                    # Start with current results, then a fresh dormant daemon.
                    f.open()
                    warm = f.call('run', '--all', '--wait', '20000')
                    assert warm['exit'] == 0, warm
                    f.call('stop', timeout=20)
                    (f.home / 'go').unlink()
                    f.call('start', timeout=20)
                first = retained(f, case in ('race-force', 'settings', 'completed'))
                before = f.snapshot()
                calls_before = f.wakes()
                runs_before = f.count()
                if case in ('race', 'race-force'):
                    client = f.spawn('run', '--all', '--force', '--wait', '20000')
                    f.open()
                    second = f.finish(client)
                elif case == 'empty-walk':
                    (f.home / 'refuse').touch()
                    f.open()
                    wait_for(lambda: 'not run until' in f.call('status', timeout=5)['stdout'], 4)
                    (f.home / 'refuse').unlink(missing_ok=True)
                elif case in ('stop', 'restart'):
                    stopper = f.spawn('stop')
                    time.sleep(.5)
                    f.open()
                    second = f.finish(stopper, 20)
                    if case == 'restart':
                        second = f.call('start', timeout=20)
                elif case == 'settings':
                    f.config['stop']['waitMs'] = 1
                    f.write_config()
                    time.sleep(.8)
                    f.open()
                elif case == 'remote-off':
                    f.config['remote'] = {'allowed': False}
                    f.write_config()
                    time.sleep(.8)
                    f.open()
                elif case == 'edit':
                    # A changed test must run automatically despite a retained request.
                    f.test.write_text(f.test.read_text() + '\n// changed while request is retained\n')
                    p = subprocess.run([str(f.binary), 'hook', 'codex', 'post-tool-use'], cwd=f.root, env=f.env,
                                       input=json.dumps({'cwd': str(f.root), 'session_id': 'review', 'hook_event_name': 'PostToolUse'}),
                                       capture_output=True, text=True, timeout=5)
                    hook = {'exit': p.returncode, 'stdout': p.stdout, 'stderr': p.stderr}
                    f.open()
                else:
                    f.open()
            if case in ('stop', 'restart', 'empty-walk'):
                time.sleep(3)
                current_ms, snap = None, f.snapshot()
            else:
                current_ms, snap = f.wait_current(15)
            at_completion = f.count()
            executions_at_completion = f.executions()
            time.sleep(2)
            compared['values'][build] = {'client': first, 'second': second, 'hook': hook,
                'runs': f.count(), 'runsAtCurrent': at_completion, 'executions': f.executions(),
                'executionsAtCurrent': executions_at_completion, 'poolCalls': f.wakes(),
                'allCurrentMs': current_ms, 'after': snap, 'unfinished': first['exit'] is None}
        except Exception as e:
            compared['values'][build] = {'unfinished': True, 'error': repr(e), 'trace': traceback.format_exc()}
        finally:
            f.close()
    emit(compared)
    return compared

def mutation_test(build, name):
    f = Fixture(build, 'C-' + name)
    try:
        if name == 'hint-only-with-idle-second-pool':
            f.open()
            r = f.call('run', '--all', '--wait', '20000')
            status = f.call('status', timeout=5)
            ok = r['exit'] == 0 and 'this daemon stays with' not in status['stdout']
            detail = {'client': r, 'status': status}
        else:
            r = retained(f, force=name == 'completed-request-is-dropped')
            f.open()
            current_ms, snap = f.wait_current(10)
            time.sleep(2)
            ok = current_ms is not None and f.executions() == 1
            detail = {'client': r, 'allCurrentMs': current_ms, 'after': snap}
        row = {'case': 'C', 'name': name, 'build': build, 'test': 'pass' if ok else 'fail',
               'runs': f.count(), 'executions': f.executions(), 'poolCalls': f.wakes(), **detail}
        emit(row)
        return ok
    finally:
        f.close()

if __name__ == '__main__':
    assert os.environ.get('GITHUB_ACTIONS') == 'true', 'This probe must not run on the review host'
    mode = sys.argv[1]
    if mode == 'smoke':
        smoke()
    elif mode == 'A':
        phase, policy = sys.argv[3:5]
        with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
            rows = list(pool.map(lambda n: a_round(phase, policy, n), range(1,11)))
        unfinished = [r for r in rows if any(v.get('unfinished') for v in r['values'].values())]
        emit({'case': 'A-summary', 'phase': phase, 'whenFull': policy, 'pairedRounds': len(rows), 'unfinished': unfinished})
        if unfinished:
            sys.exit(2)
    elif mode == 'B':
        name = sys.argv[3]
        rounds = 10 if name.startswith('race') or name == 'empty-walk' else 1
        with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
            rows = list(pool.map(lambda n: b_round(name,n), range(1,rounds+1)))
        unfinished = [r for r in rows if any(v.get('unfinished') for v in r['values'].values())]
        emit({'case': 'B-summary', 'name': name, 'pairedRounds': len(rows), 'unfinished': unfinished})
        if unfinished:
            sys.exit(2)
    elif mode == 'C':
        mutant, name = sys.argv[3:5]
        control = mutation_test('head', name)
        changed = mutation_test(mutant, name)
        emit({'case':'C-summary', 'name':name, 'controlPasses':control, 'mutantRed':not changed})
        if not control or changed:
            sys.exit(1)

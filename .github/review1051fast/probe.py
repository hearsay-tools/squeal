"""Shipping-binary first-look review. Raw commands precede all comparisons.

Fixture construction follows 605e12c1b6:.github/rev1045r2/probe.py.
Only the independent plain run sets PROBE_PLAIN. Imports read before any work.
"""
import collections
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import shlex
import shutil
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
import traceback

W = Path.cwd()
RUNNER = os.environ['PROBE_RUNNER']
PHASE = os.environ.get('PROBE_PHASE', 'pilot')
GROUP = os.environ.get('PROBE_GROUP', 'all')
OUT = W / 'evidence' / (PHASE + '-' + GROUP + '-' + RUNNER)
OUT.mkdir(parents=True, exist_ok=True)
ROWS = []
SIDES = ['base', 'head']
VARIANT = 'symlink'
ANSI = re.compile(r'\x1b\[[0-9;]*m')


def call(args, cwd, env, stdin=None, timeout=90):
    began = time.monotonic()
    try:
        p = subprocess.run(list(map(str, args)), cwd=cwd, env=env, input=stdin,
                           capture_output=True, text=True, timeout=timeout)
        code, out, err = p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired:
        code, out, err = 124, '', 'probe command deadline'
    return dict(args=list(map(str, args)), code=code, out=out, err=err,
                seconds=time.monotonic() - began)


def save(row):
    row.update(runner=RUNNER, phase=PHASE, module_layout=VARIANT)
    ROWS.append(row)
    (OUT / f'{len(ROWS):05d}.json').write_text(json.dumps(row, indent=2))
    print(json.dumps({k: v for k, v in row.items() if k not in
                     ['calls', 'plain', 'snapshot', 'oracle', 'error_trace']}), flush=True)


def parsed(r):
    try:
        return json.loads(r['out'])
    except ValueError:
        return {}


def stale_pass(r):
    text = ANSI.sub('', r['out'] + r['err'])
    if 'Known failures: 0;' in text and re.search(r'all 30 test files current', text):
        return True
    if r['args'][1:2] == ['status'] and r['code'] == 0 and ('--wait' in r['args'] or any(a.startswith('tests/') for a in r['args'][2:])):
        return True
    d = parsed(r)
    if d.get('testFileCounts', {}).get('current', 0) == 30 and d.get('knownFailureCounts', {}).get('current', 0) == 0:
        return True
    files = d.get('selection', {}).get('testFiles', [])
    return any(f.get('path') in [f'tests/t{i:02d}.test.mjs' for i in range(5)]
               and f.get('state') == 'current' and f.get('verdict') == 'pass' for f in files)


class Fixture:
    def __init__(self, side, regular=False):
        self.side = side
        self.dir = Path(tempfile.mkdtemp(prefix='r1051fast-' + side + '-'))
        self.root = self.dir / 'repo'
        self.root.mkdir()
        self.home = self.dir / 'home'
        self.home.mkdir(mode=0o700)
        self.bin = W / 'releases' / side / 'squeal'
        self.host = W / 'releases' / side / 'host/cli/squeal.mjs'
        if side == 'stable':
            self.bin = self.dir / 'stable-squeal'
            self.host = W / 'stable/plugins/claude-code/dist/cli/squeal.mjs'
            self.bin.write_text('#!/bin/sh\nexec node ' + shlex.quote(str(self.host)) + ' "$@"\n')
            self.bin.chmod(0o755)
        self.log = self.dir / 'executions.jsonl'
        self.log.write_text('')
        self.env = dict(os.environ, HOME=str(self.home), XDG_RUNTIME_DIR=str(self.home),
                        XDG_CONFIG_HOME=str(self.home / '.config'),
                        XDG_CACHE_HOME=str(self.home / '.cache'),
                        XDG_STATE_HOME=str(self.home / '.state'),
                        SQUEAL_RUNNER_HOST=str(self.host), GIT_NO_REPLACE_OBJECTS='1',
                        GIT_AUTHOR_NAME='Review', GIT_AUTHOR_EMAIL='review@example.invalid',
                        GIT_COMMITTER_NAME='Review', GIT_COMMITTER_EMAIL='review@example.invalid')
        for key in ['GH_TOKEN', 'GITHUB_TOKEN', 'ACTIONS_RUNTIME_TOKEN',
                    'ACTIONS_ID_TOKEN_REQUEST_TOKEN']:
            self.env.pop(key, None)
        for n in ['package.json', 'pnpm-lock.yaml']:
            (self.root / n).write_bytes((W / n).read_bytes())
        if regular:
            shutil.copytree(W / 'node_modules', self.root / 'node_modules', symlinks=True)
        else:
            (self.root / 'node_modules').symlink_to(W / 'node_modules', target_is_directory=True)
        (self.root / 'tests').mkdir()
        (self.root / 'src').mkdir()
        self.put('.gitignore', 'node_modules\n')
        config = dict(baseline={'onStart': 'lookup-only'}, coverage={'enabled': False},
                      lint={'enabled': False}, complexity={'enabled': False},
                      interrupt={'onRegression': False},
                      daemon={'unusedExitMinutes': 60, 'idleExitMinutes': 60},
                      runner={'timeoutMs': 30000})
        if RUNNER == 'nodeTest':
            config['nodeTest'] = [{'name': 'app', 'include': ['tests/*.test.mjs']}]
            config['vitest'] = {'exclude': ['**/*']}
        self.put('squeal.config.json', json.dumps(config))
        self.put('vitest.config.mjs', "export default{test:{include:['tests/*.test.mjs'],maxWorkers:2,fileParallelism:true,watch:false}};\n")
        for i in range(30):
            imports = ("import test from'node:test';import assert from'node:assert/strict';"
                       if RUNNER == 'nodeTest' else "import{test,expect}from'vitest';")
            assertion = 'assert.equal(value,0);' if RUNNER == 'nodeTest' else 'expect(value).toBe(0);'
            # The imported value is captured at file initialization, before the test callback.
            body = (imports + "import fs from'node:fs';" +
                    f"import{{value,token}}from'../src/s{i:02d}.mjs';" +
                    f"const actual={{file:'tests/t{i:02d}.test.mjs',value,token}};" +
                    "console.log('PROBE_ACTUAL='+JSON.stringify(actual));" +
                    f"if(!process.env.PROBE_PLAIN)fs.appendFileSync({json.dumps(str(self.log))},JSON.stringify(actual)+'\\n');" +
                    f"test('file {i}',()=>{{{assertion}}});\n")
            self.put(f'tests/t{i:02d}.test.mjs', body)
        self.edit(False, 'initial')
        for i in range(int(os.environ.get('PROBE_FILLER', '0'))):
            self.put(f'filler/{i // 100:03d}/f{i:05d}.txt', 'ordinary tracked input\n')
        self.git('init', '-qb', 'good')
        self.git('add', '-A')
        self.git('commit', '-qm', 'good fixture')
        self.git('switch', '-qc', 'broken')
        self.edit(True, 'git-broken')
        self.git('add', 'src')
        self.git('commit', '-qm', 'five broken imports')
        self.git('switch', '-q', 'good')
        self.peer = None
        self.active = self.root
        self.calls = []
        save(dict(type='fixture', side=side, source_sha=(W / 'releases' / side / 'source-sha.txt').read_text().strip() if side != 'stable' else 'squeal--v0.1.812',
                  binary_sha256=hashlib.sha256(self.bin.read_bytes()).hexdigest(),
                  filler=int(os.environ.get('PROBE_FILLER', '0')), calls=[self.cli('--version')]))

    def put(self, path, text):
        p = self.root / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

    def git(self, *args, root=None):
        r = call(['git', *args], root or self.root, self.env)
        if r['code']:
            raise RuntimeError(r)
        return r

    def cli(self, *args, root=None, env=None, timeout=90, stdin=None):
        r = call([self.bin, *args], root or self.active, env or self.env, stdin, timeout)
        self.calls.append(r)
        return r

    def edit(self, broken, token, root=None):
        root = root or self.root
        for i in range(30):
            value = int(broken and i < 5)
            (root / f'src/s{i:02d}.mjs').write_text(f'export const value={value};export const token={json.dumps(token)};\n')

    def snapshot(self):
        wid = hashlib.sha256(str(self.active.resolve()).encode()).hexdigest()[:16]
        db = sqlite3.connect('file:' + str(self.root / '.git/squeal/store.sqlite') + '?mode=ro', uri=True, timeout=3)
        db.row_factory = sqlite3.Row
        with db:
            return dict(registered_at=db.execute('SELECT registered_at FROM worktrees WHERE id=?', [wid]).fetchone()[0], runs=db.execute('SELECT count(*) FROM runs WHERE worktree_id=?', [wid]).fetchone()[0],
                        marker=[dict(r) for r in db.execute('SELECT key,value FROM meta WHERE key=?', [f'dev.ledger.{wid}.unlooked'])],
                        states=[dict(r) for r in db.execute("SELECT outcome,validity,count(*) n FROM known_states WHERE worktree_id=? GROUP BY outcome,validity", [wid])])

    def counts(self):
        return len(self.log.read_text().splitlines())

    def seed(self):
        began = len(self.calls)
        start = self.cli('start')
        full = self.cli('run', '--all', '--force', '--wait', '120000', timeout=150)
        self.last_full_returned = time.monotonic()
        status = self.cli('status', '--wait', '60000', '.', timeout=75)
        if start['code'] or full['code'] or status['code']:
            raise RuntimeError(dict(start=start, full=full, status=status))
        save(dict(type='seed', side=self.side, calls=self.calls[began:], snapshot=self.snapshot()))

    def stop(self):
        r = self.cli('stop')
        if r['code']:
            raise RuntimeError(r)

    def kill(self):
        expected = str(self.root / '.git').encode()
        found = []
        for p in Path('/proc').iterdir():
            if not p.name.isdigit():
                continue
            try:
                args = (p / 'cmdline').read_bytes().split(b'\0')
                if expected in args and any(a in args for a in [b'--serve-live', b'--serve-live-inherited']):
                    found.append(int(p.name))
            except (OSError, PermissionError):
                pass
        if len(found) != 1:
            raise RuntimeError(dict(error='daemon identity not unique', pids=found))
        os.kill(found[0], signal.SIGKILL)
        end = time.monotonic() + 10
        while (Path('/proc') / str(found[0]) / 'exe').exists() and time.monotonic() < end:
            time.sleep(.005)
        if (Path('/proc') / str(found[0]) / 'exe').exists():
            raise RuntimeError('killed daemon has not ended')
        return found[0]

    def plain(self):
        root = self.active
        before = {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
                  for d in ['src', 'tests'] for p in (root / d).iterdir()}
        args = (['node', '--test', '--test-reporter=tap', '--test-concurrency=2'] + sorted(str(p.relative_to(root)) for p in (root / 'tests').iterdir())
                if RUNNER == 'nodeTest' else ['node', 'node_modules/vitest/vitest.mjs', 'run', '--config', 'vitest.config.mjs'])
        r = call(args, root, dict(self.env, PROBE_PLAIN='1'), timeout=60)
        actual = []
        for line in ANSI.sub('', r['out'] + r['err']).splitlines():
            if 'PROBE_ACTUAL=' in line:
                actual.append(json.JSONDecoder().raw_decode(line.split('PROBE_ACTUAL=', 1)[1])[0])
        after = {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
                 for d in ['src', 'tests'] for p in (root / d).iterdir()}
        failed = sorted(a['file'] for a in actual if a['value'] != 0)
        return dict(command=r, actual=actual, failed=failed, hashes=before,
                    valid=len(actual) == 30 and len(set(a['file'] for a in actual)) == 30
                    and before == after and r['code'] == (1 if failed else 0))

    def slow_env(self, delay):
        folder = self.dir / 'slow-git'
        folder.mkdir(exist_ok=True)
        once = folder / 'once'
        once.write_text(str(delay))
        log = folder / 'calls'
        script = folder / 'git'
        wid = hashlib.sha256(str(self.active.resolve()).encode()).hexdigest()[:16]
        settings = dict(once=str(once), log=str(log), db=str(self.root / '.git/squeal/store.sqlite'),
                        wid=wid, registered_at=self.snapshot()['registered_at'])
        body = """#!/usr/bin/python3
import json, os, pathlib, sqlite3, sys, time
settings = SETTINGS
parent = pathlib.Path('/proc/' + str(os.getppid()) + '/cmdline').read_bytes()
if 'ls-files' in sys.argv and b'--serve-live' in parent:
    db = sqlite3.connect('file:' + settings['db'] + '?mode=ro', uri=True, timeout=.1)
    at = db.execute('SELECT registered_at FROM worktrees WHERE id=?', [settings['wid']]).fetchone()
    marker = db.execute('SELECT value FROM meta WHERE key=?', ['dev.ledger.'+settings['wid']+'.unlooked']).fetchone()
    db.close()
    once = pathlib.Path(settings['once'])
    if at and at[0] != settings['registered_at'] and once.exists():
        delay = float(once.read_text())
        once.unlink()
        with open(settings['log'], 'a') as log:
            log.write(json.dumps(dict(delay=delay, registered_at=at[0], old_at=settings['registered_at'], marker=marker, args=sys.argv[1:]))+'\\n')
        time.sleep(delay)
os.execv('/usr/bin/git', ['git'] + sys.argv[1:])
"""
        script.write_text(body.replace('SETTINGS', repr(settings)))
        script.chmod(0o755)
        return dict(self.env, PATH=str(folder) + ':' + self.env['PATH'])

    def round(self, mode, n):
        began = len(self.calls)
        token = f'{PHASE}-{mode}-{n}'
        try:
            if mode == 'linked' and self.peer is None:
                self.active = self.root
                self.git('reset', '--hard', 'good')
                self.seed()
                self.peer = self.dir / 'peer'
                self.git('worktree', 'add', '--detach', str(self.peer), 'good')
                (self.peer / 'node_modules').symlink_to(W / 'node_modules', target_is_directory=True)
            self.active = self.peer if mode == 'linked' else self.root
            self.edit(False, token + '-good', self.active)
            self.seed()
            if mode == 'kill':
                killed = self.kill()
            else:
                self.stop()
                killed = None
            if mode == 'switch':
                self.git('reset', '--hard', 'good')
                self.git('switch', '-q', 'broken')
            else:
                self.edit(True, token + '-bad', self.active)
            delay = 0 if mode == 'ordinary' else [.5, 1, 3][n % 3]
            startup_env = self.slow_env(delay) if delay else self.env
            with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
                opening = pool.submit(self.cli, 'start', env=startup_env)
                beside = self.cli('status')
                start = opening.result()
            statuses = [self.cli('status') for _ in range(3)]
            # Capture before the plain runner can write anything.
            snapshot = self.snapshot()
            executed = self.counts()
            plain = self.plain()
            time.sleep(max(0, delay + .3 - start['seconds'] - sum(r['seconds'] for r in statuses) - plain['command']['seconds']))
            settled = self.cli('status', '--json')
            wrong = stale_pass(start) or stale_pass(beside) or any(stale_pass(r) for r in statuses)
            save(dict(type='edit', side=self.side, mode=mode, round=n, killed=killed,
                      calls=self.calls[began:], start=start, beside=beside, statuses=statuses, snapshot=snapshot, delay=delay, slow_git_calls=(self.dir / 'slow-git/calls').read_text() if delay and (self.dir / 'slow-git/calls').exists() else '', settled=settled, settled_wrong=stale_pass(settled),
                      executions_before_plain=executed, plain=plain,
                      oracle_ok=plain['valid'] and plain['failed'] == [f'tests/t{i:02d}.test.mjs' for i in range(5)],
                      wrong_current_pass=wrong))
        except Exception as e:
            save(dict(type='error', side=self.side, mode=mode, round=n, error=str(e),
                      error_trace=traceback.format_exc(), calls=self.calls[began:]))
        finally:
            if mode == 'switch':
                self.stop()
                self.git('switch', '-q', 'good')
            if mode == 'linked':
                self.stop()

    def clean_setup(self):
        self.active = self.root
        self.edit(False, PHASE + '-clean')
        self.git('add', 'src')
        self.git('commit', '-qm', 'unchanged setup')
        self.seed()
        time.sleep(1)
        self.cli('status', '--wait', '60000', '.')
        self.before_clean = self.snapshot()['runs']
        self.before_count = self.counts()

    def clean_round(self, n):
        began = len(self.calls)
        try:
            since_last_full = time.monotonic() - self.last_full_returned
            self.stop()
            restart_began = time.monotonic()
            with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
                opening = pool.submit(self.cli, 'start')
                beside = self.cli('status')
                start = opening.result()
            status = self.cli('status')
            snap = self.snapshot()
            count = self.counts()
            immediate_json = self.cli('status', '--json')
            time.sleep(1)
            later = self.cli('status', '--json')
            recovery = [later]
            until = time.monotonic() + 10
            while parsed(recovery[-1]).get('testFileCounts', {}).get('current') != 30 and time.monotonic() < until:
                time.sleep(.1)
                recovery.append(self.cli('status', '--json'))
            recovered = parsed(recovery[-1]).get('testFileCounts', {}).get('current') == 30
            recovery_seconds = time.monotonic() - restart_began
            end_snapshot = self.snapshot()
            end_count = self.counts()
            ok = start['code'] == status['code'] == 0 and all('all 30 test files current' in r['out'] for r in [start, status]) and snap['runs'] == self.before_clean and count == self.before_count
            save(dict(type='unchanged', side=self.side, round=n, start=start, beside=beside, status=status,
                      calls=self.calls[began:], snapshot=snap, executions=count, immediate_json=immediate_json, later=later, recovery=recovery, recovered=recovered, recovery_seconds=recovery_seconds, since_last_full=since_last_full, end_snapshot=end_snapshot, end_executions=end_count,
                      expected_executions=self.before_count, expected_runs=self.before_clean, match=ok))
        except Exception as e:
            save(dict(type='error', side=self.side, mode='unchanged', round=n,
                      error=str(e), calls=self.calls[began:]))

    def close(self):
        if self.peer:
            self.cli('stop', root=self.peer)
        self.cli('stop', root=self.root)


def summary(fixtures, sizes):
    edits = [r for r in ROWS if r['type'] == 'edit']
    clean = [r for r in ROWS if r['type'] == 'unchanged']
    errors = [r for r in ROWS if r['type'] == 'error']
    expected = 2 * sum(sizes.values()) + sizes['unchanged']
    observations = edits + clean
    counts = collections.Counter((r['side'], r.get('mode', 'unchanged')) for r in observations)
    complete = len(observations) == expected and all(counts[(side, mode)] == n for mode, n in sizes.items() for side in SIDES) and counts[('stable', 'unchanged')] == sizes['unchanged']
    head_wrong = [r for r in edits if r['side'] == 'head' and r['wrong_current_pass']]
    base_wrong = [r for r in edits if r['side'] == 'base' and r['wrong_current_pass']]
    bad_oracles = [r for r in edits if not r['oracle_ok']]
    bad_settled = [r for r in edits if r.get('settled_wrong')]
    bad_clean = [r for r in clean if not r['match']]
    bad_recovery = [r for r in clean if not r['recovered'] or r['end_executions'] != r['expected_executions'] or r['end_snapshot']['runs'] != r['expected_runs']]
    times = {}
    for side in SIDES + ['stable']:
        times[side] = {}
        for command in ['start', 'status']:
            data = sorted(r[command]['seconds'] for r in clean if r['side'] == side)
            times[side][command] = dict(n=len(data), median=statistics.median(data) if data else None,
                                       p95=data[min(len(data) - 1, int(len(data) * .95))] if data else None)
    ok = complete and not errors and not head_wrong and not bad_oracles and not bad_recovery and not bad_settled and (bool(base_wrong) or not edits)
    layouts = {}
    for side in SIDES + ['stable']:
        for layout in ['symlink', 'real']:
            group = [r for r in clean if r['side'] == side and r['module_layout'] == layout]
            layouts[side + '-' + layout] = dict(n=len(group), immediate_unknown=sum(not r['match'] for r in group), recovery_failures=sum(not r['recovered'] for r in group), recovery_seconds=[r['recovery_seconds'] for r in group], reasons=[parsed(r['immediate_json']).get('outstanding') for r in group])
    data = dict(type='comparison', complete=complete, expected=expected, observed=len(observations),
                counts={str(k): v for k, v in counts.items()}, errors=len(errors),
                head_wrong_current=len(head_wrong), base_wrong_current=len(base_wrong),
                bad_oracles=len(bad_oracles), settled_wrong=len(bad_settled), unchanged_mismatches=len(bad_clean), unchanged_recovery_failures=len(bad_recovery),
                unchanged_times=times, layouts=layouts, match=ok)
    save(data)
    (OUT / 'summary.json').write_text(json.dumps(data, indent=2))
    return ok


def main():
    global VARIANT
    fixtures = []
    ok = False
    sizes = dict(stop=3, ordinary=2, kill=2, switch=2, linked=2, unchanged=2) if PHASE == 'pilot' else dict(stop=100, ordinary=30, kill=30, switch=30, linked=30, unchanged=200)
    if PHASE != 'pilot' and GROUP != 'all':
        keep = dict(stopped=['stop'], other=['ordinary', 'kill', 'switch', 'linked'], unchanged=['unchanged'])[GROUP]
        sizes = {k: v if k in keep else 0 for k, v in sizes.items()}
    try:
        fixtures = [Fixture(side) for side in SIDES] if any(sizes[m] for m in ['stop', 'ordinary', 'kill', 'switch', 'linked']) else []
        for mode in ['stop', 'ordinary', 'kill', 'switch', 'linked']:
            for n in range(sizes[mode]):
                for f in fixtures:
                    f.round(mode, n)
        for f in fixtures:
            f.close()
        for variant in ['symlink', 'real'] if sizes['unchanged'] else []:
            VARIANT = variant
            fixtures = [Fixture(side, regular=variant == 'real') for side in SIDES + ['stable']]
            for f in fixtures:
                f.clean_setup()
            for n in range(sizes['unchanged'] // 2):
                for f in fixtures:
                    f.clean_round(n)
            for f in fixtures:
                f.close()
        ok = summary(fixtures, sizes)
    except Exception as e:
        save(dict(type='error', error=str(e), error_trace=traceback.format_exc()))
        summary(fixtures, sizes)
    finally:
        for f in fixtures:
            f.close()
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main())

"""Independent checkpoint/admission probes. Executed only on GitHub runners.

Fixture conventions copied from 605e12c1b6:.github/rev1045r2/probe.py:
private HOME, real git root, linked fixture dependencies, explicit host bundle,
lookup-only baseline, read-only store snapshots and plain runner comparisons.
"""
import collections
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile
import time
import traceback
import uuid

W = Path(os.environ['GITHUB_WORKSPACE'])
VERSION = os.environ['PROBE_VERSION']
PHASE = os.environ.get('PROBE_PHASE', 'pilot')
OUT = W / 'evidence'
OUT.mkdir(exist_ok=True)
EXE = W / 'binaries' / VERSION / 'squeal'
SHAS = {'base': '4fe98a6a7cfc95799005f2dfc157b426c7ff5106',
        'head': 'f6ec517f6e1e075632764eb839578d6e0e424370'}


def emit(row):
    with (OUT / 'rows.jsonl').open('a') as f:
        f.write(json.dumps(row) + '\n')
    print(json.dumps(row), flush=True)


def run(args, cwd, env, timeout=90):
    started = time.monotonic()
    p = subprocess.run(list(map(str, args)), cwd=cwd, env=env, text=True,
                       capture_output=True, timeout=timeout)
    return {'exit': p.returncode, 'out': p.stdout, 'err': p.stderr,
            'seconds': time.monotonic() - started}


def wait_for(fn, timeout=30):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        value = fn()
        if value:
            return value
        time.sleep(.025)
    raise RuntimeError('probe condition deadline')


class Fixture:
    def __init__(self, runner, label):
        self.runner, self.label = runner, label
        self.temp = Path(tempfile.mkdtemp(prefix='r1039-'))
        self.root, self.home = self.temp / 'repo', self.temp / 'home'
        self.root.mkdir(); self.home.mkdir(mode=0o700)
        (self.root / 'tests').mkdir(); (self.root / 'data').mkdir()
        (self.root / 'node_modules').symlink_to(W / 'node_modules')
        self.log = self.temp / 'executions.jsonl'
        self.log.write_text('')
        self.env = {**os.environ, 'HOME': str(self.home), 'TMPDIR': str(self.temp),
                    'XDG_RUNTIME_DIR': str(self.home), 'CI': '1',
                    'SQUEAL_RUNNER_HOST': str(W / 'binaries' / VERSION / 'dist/cli/squeal.mjs'),
                    'CLAUDE_CODE_SESSION_ID': str(uuid.uuid4()),
                    'PROBE_EXECUTIONS': str(self.log),
                    'GIT_AUTHOR_NAME': 'Review', 'GIT_AUTHOR_EMAIL': 'review@example.invalid',
                    'GIT_COMMITTER_NAME': 'Review', 'GIT_COMMITTER_EMAIL': 'review@example.invalid'}
        for key in ['GH_TOKEN', 'GITHUB_TOKEN', 'ACTIONS_RUNTIME_TOKEN',
                    'ACTIONS_ID_TOKEN_REQUEST_TOKEN']:
            self.env.pop(key, None)
        self.put('package.json', '{"name":"checkpoint-review","private":true,"type":"module"}')
        self.put('.gitignore', 'node_modules/\ndata/\nhold\n')
        self.put('source.mjs', 'export const value=1;\n')
        self.put('data/x', '1')
        self.put('vitest.config.mjs', 'export default{test:{include:["tests/*.test.mjs"],maxWorkers:1,fileParallelism:false,watch:false}};')
        self.config = {'baseline': {'onStart': 'lookup-only'}, 'coverage': {'enabled': False},
                       'lint': {'enabled': False}, 'complexity': {'enabled': False},
                       'runner': {'timeoutMs': 30000},
                       'inputs': {'tests/reader.test.mjs': ['data/x']}}
        if runner == 'node':
            self.config['nodeTest'] = [{'name': 'app', 'include': ['tests/*.test.mjs']}]
            self.config['vitest'] = {'exclude': ['**/*']}
        else:
            self.config['vitest'] = {}
        self.put('squeal.config.json', json.dumps(self.config))
        for name in ['gate', 'reader', 'source', 'one', 'two', 'three']:
            self.put('tests/' + name + '.test.mjs', self.test(name))
        for args in [['git', 'init', '-qb', 'main'], ['git', 'add', '-A'],
                     ['git', 'commit', '-qm', 'fixture']]:
            assert run(args, self.root, self.env)['exit'] == 0
        self.children = []

    def put(self, path, text):
        (self.root / path).write_text(text)

    def test(self, name):
        imports = "import test from 'node:test';import assert from 'node:assert/strict';" if self.runner == 'node' else "import{test,expect}from'vitest';"
        value = "Number(fs.readFileSync('data/x','utf8'))" if name == 'reader' else 'source' if name == 'source' else '1'
        assertion = 'assert.equal(value,1);' if self.runner == 'node' else 'expect(value).toBe(1);'
        gate = "while(fs.existsSync('hold'))await sleep(20);" if name == 'gate' else ''
        return (imports + "import fs from'node:fs';import{setTimeout as sleep}from'node:timers/promises';import{value as source}from'../source.mjs';"
                + f"test('{name}',async()=>{{const value={value};const fact={{file:'tests/{name}.test.mjs',value,pid:process.pid}};"
                + "console.log('PROBE_ACTUAL='+JSON.stringify(fact));if(!process.env.PROBE_PLAIN)fs.appendFileSync(process.env.PROBE_EXECUTIONS,JSON.stringify({...fact,at:Date.now()})+'\\n');"
                + gate + assertion + '});\n')

    def cli(self, *args, timeout=90):
        return run([EXE, *args], self.root, self.env, timeout)

    def begin(self, *args):
        child = subprocess.Popen([str(EXE), *args], cwd=self.root, env=self.env,
                                 text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.children.append(child)
        return child, time.monotonic()

    def end(self, proc):
        child, started = proc
        out, err = child.communicate(timeout=80)
        return {'exit': child.returncode, 'out': out, 'err': err,
                'seconds': time.monotonic() - started}

    def executions(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def stored(self):
        db = sqlite3.connect('file:' + str(self.root / '.git/squeal/store.sqlite') + '?mode=ro', uri=True)
        db.row_factory = sqlite3.Row
        try:
            keys = [dict(r) for r in db.execute('SELECT project,path,key,revision,pending FROM test_file_keys ORDER BY path')]
            states = [dict(r) for r in db.execute('''SELECT c.test_path path,c.kind,c.full_name,s.outcome,s.validity,t.key,
                r.run_id,r.outcome result_outcome FROM checks c JOIN known_states s ON c.id=s.check_id
                JOIN test_file_keys t ON t.worktree_id=s.worktree_id AND t.project=c.project AND t.path=c.test_path
                LEFT JOIN results r ON r.check_id=c.id AND r.key=t.key
                WHERE c.kind='test' ORDER BY c.test_path,c.full_name''')]
            checkpoints = [dict(r) for r in db.execute('SELECT * FROM checkpoints ORDER BY rowid')]
            runs = [dict(r) for r in db.execute('SELECT * FROM runs ORDER BY rowid')]
            return {'keys': keys, 'states': states, 'checkpoints': checkpoints, 'runs': runs}
        finally:
            db.close()

    def hashes(self):
        paths = ['source.mjs', 'data/x', 'squeal.config.json', 'vitest.config.mjs', 'package.json']
        paths += [str(p.relative_to(self.root)) for p in (self.root / 'tests').glob('*.test.mjs')]
        return {p: hashlib.sha256((self.root / p).read_bytes()).hexdigest() for p in sorted(paths)}

    def plain(self):
        files = sorted(str(p.relative_to(self.root)) for p in (self.root / 'tests').glob('*.test.mjs'))
        args = ['node', '--test', *files] if self.runner == 'node' else ['node', str(W / 'node_modules/vitest/vitest.mjs'), 'run']
        result = run(args, self.root, {**self.env, 'PROBE_PLAIN': '1'})
        actual = []
        for line in (result['out'] + '\n' + result['err']).splitlines():
            if 'PROBE_ACTUAL=' in line:
                actual.append(json.JSONDecoder().raw_decode(line.split('PROBE_ACTUAL=', 1)[1])[0])
        counts = collections.Counter(v['file'] for v in actual)
        assert counts == {p: 1 for p in files}, (counts, files, result)
        expected = 1 if any(v['value'] != 1 for v in actual) else 0
        assert result['exit'] == expected, (actual, result)
        return {**result, 'actual': actual, 'files': files, 'counts': dict(counts)}

    def seed(self):
        started = self.cli('start')
        assert started['exit'] == 0, started
        initial = self.cli('run', '--all', '--force', '--wait', '60000')
        assert initial['exit'] == 0, initial
        counts = collections.Counter(v['file'] for v in self.executions())
        assert set(counts) == {str(p.relative_to(self.root)) for p in (self.root / 'tests').glob('*.test.mjs')}, counts
        self.baseline = initial
        self.seed_ids = {r['id'] for r in self.stored()['checkpoints']}

    def close(self):
        (self.root / 'hold').unlink(missing_ok=True)
        for child in self.children:
            if child.poll() is None:
                child.communicate(timeout=80)
        ended = self.cli('stop', '--until-start', timeout=40)
        assert ended['exit'] == 0, ended
        shutil.rmtree(self.temp)


def check_row(f, case, force, round):
    # Group commands take no --force: make the gate's key new, then explicitly
    # run its group/path. This starts no checkpoint and leaves admission free.
    before = len(f.executions())
    f.put('hold', '')
    f.put('tests/gate.test.mjs', f.test('gate') + f'// gate {round}\n')
    gate = f.begin('run', 'tests', 'tests/gate.test.mjs', '--wait', '60000')
    wait_for(lambda: any(v['file'] == 'tests/gate.test.mjs' for v in f.executions()[before:]))
    args = ['run', '--fast' if case == 'fast-config' else '--all']
    if force:
        args.append('--force')
    args += ['--wait', '60000']
    request = f.begin(*args)
    time.sleep(.5)
    assert request[0].poll() is None, 'request ended before the mutation window'
    before_hashes = f.hashes()
    mutate(f, case)
    # Let the watcher publish the mutation while the forced admission is held.
    time.sleep(.25)
    (f.root / 'hold').unlink()
    result = f.end(request)
    gate_result = f.end(gate)
    saved = f.stored()
    executions = f.executions()[before:]
    hashes = f.hashes()
    plain = f.plain()
    assert f.hashes() == hashes, 'plain runner changed the compared bytes'
    counts = execution_counts(executions, set(before_hashes) | set(hashes))
    assert counts.get('tests/gate.test.mjs', 0) >= 1, counts
    comparison = compare(case, result, saved, plain)
    admissions = [c for c in saved['checkpoints'] if c['id'] not in f.seed_ids]
    assert len(admissions) <= 1, admissions
    owning = [r for r in saved['runs'] if admissions and r['checkpoint_id'] == admissions[0]['id']]
    owned_counts = collections.Counter(v['path'] for r in owning for v in json.loads(r['test_files']))
    if force and comparison['verdict_matches']:
        assert dict(owned_counts) == {p: 1 for p in comparison['expected_files']}, owned_counts
    row = {'type': 'round', 'version': VERSION, 'source_sha': SHAS[VERSION], 'runner': f.runner,
           'case': case, 'force': force, 'round': round, 'args': args, 'result': result,
           'gate': gate_result, 'baseline': f.baseline, 'before_hashes': before_hashes,
           'hashes': hashes, 'stored': saved, 'executions': executions, 'counts': counts,
           'plain': plain, 'admissions': admissions, 'owned_counts': dict(owned_counts), **comparison}
    emit(row)
    assert comparison['acceptable'], row
    return row


def mutate(f, case):
    if case == 'source':
        f.put('source.mjs', 'export const value=0;\n')
    elif case == 'ignored':
        f.put('data/x', '0')
    elif case == 'listing':
        f.put('tests/new.test.mjs', f.test('new'))
        (f.root / 'tests/three.test.mjs').unlink()
    elif case in ['config', 'fast-config']:
        f.put('squeal.config.json', json.dumps({**f.config, 'slow': {'include': ['tests/two.test.mjs']}}))
    else:
        raise ValueError(case)


def execution_counts(executions, paths):
    counted = collections.Counter(v['file'] for v in executions)
    return {p: counted[p] for p in sorted(paths) if p.startswith('tests/') and p.endswith('.test.mjs')}


def stored_matches(saved, wanted):
    keys = {r['path']: r for r in saved['keys']}
    matches = {}
    for path, want in wanted.items():
        rows = [r for r in saved['states'] if r['path'] == path and r['key'] == keys.get(path, {}).get('key')]
        matches[path] = bool(rows) and all(r['outcome'] == r['result_outcome'] == want and r['validity'] == 'current' for r in rows)
    return matches


def compare(case, result, saved, plain):
    text = result['out'] + result['err']
    none = result['exit'] == 3 and ('No verdict' in text or 'has no verdict' in text or 'without a current result' in text)
    expected_files = [p for p in plain['files'] if case != 'fast-config' or p != 'tests/two.test.mjs']
    wanted = {v['file']: 'pass' if v['value'] == 1 else 'fail' for v in plain['actual'] if v['file'] in expected_files}
    matches = stored_matches(saved, wanted)
    expected_exit = int('fail' in wanted.values())
    verdict_match = result['exit'] == expected_exit and all(matches.values()) and f'{len(expected_files)} test file' in text
    # A null verdict is honest even when some newer files have no stored run.
    acceptable = none or verdict_match
    return {'expected_files': expected_files, 'expected_exit': expected_exit,
            'stored_matches': matches, 'null_verdict': none, 'verdict_matches': verdict_match,
            'acceptable': acceptable, 'refusal': 'daemon refused the request' in text}


def self_changing(runner, force, round):
    f = Fixture(runner, f'self-{force}-{round}')
    try:
        f.seed()
        f.put('data/self', '0')
        # A read followed by a write is normally a scratch file. Declare this
        # input so that every write really moves the check key in this probe.
        config = {**f.config, 'inputs': {'tests/reader.test.mjs': ['data/x', 'data/self']}}
        f.put('squeal.config.json', json.dumps(config))
        test = f.test('reader').replace("Number(fs.readFileSync('data/x','utf8'))",
                                     "Number(fs.readFileSync('data/self','utf8'))")
        assertion = 'assert.equal(value,1);' if runner == 'node' else 'expect(value).toBe(1);'
        test = test.replace(assertion, "fs.writeFileSync('data/self',String(value+1));")
        f.put('tests/reader.test.mjs', test)
        before = len(f.executions())
        args = ['run', '--all', *(['--force'] if force else []), '--wait', '8000']
        result = f.cli(*args, timeout=15)
        executions = f.executions()[before:]
        # Stop further mutation before the independent execution of the bytes
        # this caller left. Stop itself cannot produce a validation verdict.
        stopped = f.cli('stop', '--until-start', timeout=40)
        assert stopped['exit'] == 0, stopped
        saved = f.stored()
        hashes = f.hashes()
        value_before_plain = int((f.root / 'data/self').read_text())
        hashes['data/self'] = hashlib.sha256((f.root / 'data/self').read_bytes()).hexdigest()
        plain = run(['node', '--test', 'tests/reader.test.mjs'] if runner == 'node'
                    else ['node', str(W / 'node_modules/vitest/vitest.mjs'), 'run', 'tests/reader.test.mjs'],
                    f.root, {**f.env, 'PROBE_PLAIN': '1'})
        actual = []
        for line in (plain['out'] + '\n' + plain['err']).splitlines():
            if 'PROBE_ACTUAL=' in line:
                actual.append(json.JSONDecoder().raw_decode(line.split('PROBE_ACTUAL=', 1)[1])[0])
        expected = [{'file': 'tests/reader.test.mjs', 'value': value_before_plain}]
        values = [{'file': v['file'], 'value': v['value']} for v in actual]
        counts = execution_counts(executions, hashes)
        assert counts.get('tests/reader.test.mjs', 0) > 0, counts
        text = result['out'] + result['err']
        none = result['exit'] == 3 and ('No verdict' in text or 'has no verdict' in text)
        acceptable = none and result['seconds'] < 10 and plain['exit'] == 0 and values == expected
        row = {'type': 'self-changing', 'version': VERSION, 'source_sha': SHAS[VERSION],
               'runner': runner, 'force': force, 'round': round, 'result': result,
               'stored': saved, 'executions': executions, 'counts': counts, 'hashes': hashes,
               'plain': plain, 'plain_actual': values, 'plain_expected': expected,
               'input_after_plain': int((f.root / 'data/self').read_text()),
               'acceptable': acceptable}
        emit(row)
        assert acceptable, row
        return row
    finally:
        f.close()


def cells():
    for runner in (['node'] if PHASE == 'pilot' else ['node', 'vitest']):
        for force in ([True] if PHASE == 'pilot' else [True, False]):
            for case in (['source', 'ignored'] if PHASE == 'pilot' else ['source', 'ignored', 'listing', 'config', 'fast-config']):
                if os.environ.get('PROBE_RUNNER', runner) != runner or os.environ.get('PROBE_CASE', case) != case:
                    continue
                if case == 'fast-config' and not force:
                    continue
                for round in range(1, (2 if PHASE == 'pilot' else 30) + 1):
                    yield runner, force, case, round


def bounded_cells():
    if PHASE == 'full':
        for runner in ['node', 'vitest']:
            if os.environ.get('PROBE_RUNNER', runner) != runner or os.environ.get('PROBE_CASE', 'self') != 'self':
                continue
            for force in [True, False]:
                for round in range(1, 31):
                    yield runner, force, round


def main():
    rows = []
    for runner, force, case, round in cells():
        f = Fixture(runner, f'{case}-{force}-{round}')
        try:
            f.seed()
            rows.append(check_row(f, case, force, round))
        finally:
            f.close()
    expected = len(list(cells()))
    assert len(rows) == expected, (len(rows), expected)
    reached = sum(r['refusal'] for r in rows if r['case'] in ['source', 'ignored'])
    if VERSION == 'base' and any(r['case'] in ['source', 'ignored'] for r in rows):
        assert reached > 0, 'base never reached the refused-admission window'
    bounded = [self_changing(runner, force, round) for runner, force, round in bounded_cells()]
    assert len(bounded) == len(list(bounded_cells())), len(bounded)
    emit({'type': 'complete', 'version': VERSION, 'phase': PHASE, 'rounds': len(rows),
          'shard_runner': os.environ.get('PROBE_RUNNER'), 'shard_case': os.environ.get('PROBE_CASE'),
          'self_changing_rounds': len(bounded),
          'refusals': sum(r['refusal'] for r in rows), 'source_ignored_refusals': reached,
          'null_verdicts': sum(r['null_verdict'] for r in rows),
          'verdict_matches': sum(r['verdict_matches'] for r in rows)})


if __name__ == '__main__':
    try:
        main()
    except Exception:
        emit({'type': 'probe_error', 'trace': traceback.format_exc()})
        raise

#!/usr/bin/env python3
"""Independent row-1110 B: actual shipping daemon, Vitest, node:test and store.
Runs only on disposable CI runners. No user home or existing store is opened.
"""
import argparse
import collections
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

parser = argparse.ArgumentParser()
parser.add_argument('--base-bin', required=True)
parser.add_argument('--head-bin', required=True)
parser.add_argument('--bundle', required=True)
parser.add_argument('--modules', required=True)
parser.add_argument('--output', required=True)
parser.add_argument('--rounds', type=int, default=40)
parser.add_argument('--instrumented', action='store_true')
parser.add_argument('--side', choices=['base', 'head', 'both'], default='both')
args = parser.parse_args()
assert os.environ.get('GITHUB_ACTIONS') == 'true', 'Heavy probe belongs on GitHub Actions'
assert args.rounds >= 1
output = Path(args.output).resolve()
output.parent.mkdir(parents=True, exist_ok=True)
results = {'base': [], 'head': [], 'errors': [], 'rounds_requested': args.rounds,
           'vitest_files': 64, 'node_test_files': 1}


def persist():
    output.write_text(json.dumps(results, indent=2) + '\n')


def log(*items):
    print(time.strftime('%H:%M:%S'), *items, flush=True)


class Fixture:
    def __init__(self, label, binary):
        self.label = label
        self.binary = str(Path(binary).resolve())
        self.temp = tempfile.TemporaryDirectory(prefix=f'1110-B-{label}-')
        self.home = Path(self.temp.name).resolve()
        self.root = self.home / 'repo'
        self.root.mkdir(mode=0o700)
        self.logs = output.parent / ('b-' + label + '-logs')
        self.logs.mkdir(exist_ok=True)
        self.session = str(uuid.uuid4())
        self.sequence = 0
        self.heard = []
        self.env = {'PATH': os.environ['PATH'], 'HOME': str(self.home),
                    'LANG': 'C.UTF-8', 'GIT_NO_REPLACE_OBJECTS': '1',
                    'GIT_CONFIG_NOSYSTEM': '1', 'GIT_TERMINAL_PROMPT': '0',
                    'SQUEAL_RUNNER_HOST': str(Path(args.bundle).resolve()),
                    'CLAUDE_CODE_SESSION_ATTENDED': '1'}
        for name in ['TMPDIR', 'XDG_RUNTIME_DIR', 'XDG_CONFIG_HOME',
                     'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME']:
            path = self.home / name.lower()
            path.mkdir(mode=0o700)
            self.env[name] = str(path)
        self.trace = self.home / 'short-path.trace'
        self.env['SQUEAL_REVIEW_PARTIAL_TRACE'] = str(self.trace)
        self.db = self.root / '.git/squeal/store.sqlite'
        self.files = [f'{p}/f{i:02}.test.mjs' for p in ['a', 'b'] for i in range(32)]
        self.files += ['node/group.test.mjs']
        self.git('init', '-q', '--initial-branch=main')
        self.git('config', 'user.name', 'Probe')
        self.git('config', 'user.email', 'probe@example.invalid')
        self.put('.gitignore', 'node_modules/\nprobe-flags/\n')
        self.put('package.json', '{"type":"module"}\n')
        self.put('vitest.config.mjs', """import { defineConfig } from 'vitest/config';
export default defineConfig({test:{maxWorkers:2,fileParallelism:true,
 projects:[{test:{name:'alpha',include:['a/*.test.mjs']}},
           {test:{name:'bravo',include:['b/*.test.mjs']}}]}});
""")
        self.put('squeal.config.json', json.dumps({
            'baseline': {'onStart': 'lookup-then-run-missing'},
            'nodeTest': [{'name': 'node-group', 'include': ['node/*.test.mjs']}],
            'checks': [{'name': 'node-check', 'runner': 'nodeTest',
                        'project': 'node-group', 'at': 'edit'}],
            'runner': {'tierSize': 4, 'backlogTierSize': 100, 'timeoutMs': 60000},
            'coverage': {'enabled': False}, 'complexity': {'enabled': False},
            'observe': {'runtimeInputs': False}
        }) + '\n')
        self.put('shared.mjs', 'export const epoch = 0;\n')
        for path in self.files:
            self.put(path, self.test_text(path, False, -1))
        (self.root / 'probe-flags').mkdir()
        (self.root / 'node_modules').symlink_to(Path(args.modules).resolve(), target_is_directory=True)
        self.commit('fixture')

    def run(self, *argv, accepted=(0,), inp=None, timeout=90):
        self.sequence += 1
        p = subprocess.run([str(x) for x in argv], cwd=self.root, env=self.env,
                           input=inp, text=True, capture_output=True, timeout=timeout)
        (self.logs / f'{self.sequence:05}.txt').write_text(
            json.dumps([str(x) for x in argv]) + f'\nexit {p.returncode}\n' + p.stdout + '\nSTDERR\n' + p.stderr)
        if accepted is not None:
            assert p.returncode in accepted, f'{argv}: rc={p.returncode} stdout={p.stdout[-5000:]} stderr={p.stderr[-5000:]}'
        return p

    def git(self, *argv):
        return self.run('git', *argv)

    def sq(self, *argv, accepted=(0,), timeout=90):
        return self.run(self.binary, *argv, accepted=accepted, timeout=timeout)

    def put(self, rel, text):
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        old = path.read_text() if path.exists() else None
        assert old != text, f'fixture mutation did not change {rel}'
        temporary = self.home / 'next-file'
        temporary.write_text(text)
        temporary.replace(path)
        assert path.read_text() == text, f'fixture mutation did not install {rel}'

    def commit(self, msg):
        # Explicit paths only; all paths are the private generated fixture.
        paths = ['.gitignore', 'package.json', 'vitest.config.mjs', 'squeal.config.json', 'shared.mjs', *self.files]
        self.git('add', '--', *paths)
        self.git('commit', '-qm', msg, '--allow-empty')

    def hook(self, name='post-tool-batch', event='PostToolBatch', path=None):
        payload = {'cwd': str(self.root), 'session_id': self.session,
                   'hook_event_name': event, 'source': 'startup'}
        if path:
            payload['tool_calls'] = [{'tool_name': 'Edit', 'tool_use_id': str(uuid.uuid4()),
                                      'tool_input': {'file_path': str(self.root / path)}}]
        p = self.run(self.binary, 'hook', 'claude-code', name,
                     inp=json.dumps(payload), timeout=12)
        text = p.stdout
        # Native Claude hook output can be JSON; inspect decoded text, not escape sequences.
        try:
            value = json.loads(text)
            text = value.get('hookSpecificOutput', {}).get('additionalContext', text)
            if not isinstance(text, str):
                text = p.stdout
        except json.JSONDecodeError:
            pass
        self.heard.append(text)
        return text

    def sql(self, query, params=()):
        if not self.db.exists():
            return []
        con = sqlite3.connect(self.db.as_uri() + '?mode=ro', uri=True, timeout=5)
        try:
            return con.execute(query, params).fetchall()
        finally:
            con.close()

    def states(self):
        return self.sql("""SELECT c.project,c.test_path,c.full_name,s.outcome,s.validity,s.pending_phase
           FROM known_states s JOIN checks c ON c.id=s.check_id
           JOIN worktrees w ON w.id=s.worktree_id WHERE w.root=? AND c.kind='test'
           ORDER BY c.project,c.test_path,c.full_name""", (str(self.root),))

    def settle(self, target=None, expected=None, limit=240):
        start = time.monotonic()
        last = None
        same_since = None
        while time.monotonic() - start < limit:
            # Hooks observe work. No run/retry/named status request is used to create demand.
            self.hook(path=target)
            try:
                rows = self.states()
                listing = self.sql('SELECT k.project,k.path,k.key,k.pending FROM test_file_keys k JOIN worktrees w ON w.id=k.worktree_id WHERE w.root=?', (str(self.root),))
            except sqlite3.OperationalError:
                rows, listing = [], []
            correct_target = target is None or any(r[1] == target and r[3] == expected for r in rows)
            complete = len(rows) == len(self.files) and len(listing) == len(self.files)
            complete = complete and all(r[4] == 'current' and r[5] is None for r in rows)
            complete = complete and all(r[2] is not None and r[3] is None for r in listing)
            complete = complete and correct_target
            state = (rows, listing)
            if complete:
                if state != last:
                    same_since = time.monotonic()
                if same_since is not None and time.monotonic() - same_since >= 1.2:
                    return rows
            else:
                same_since = None
            last = state
            time.sleep(.25)
        raise AssertionError(f'not settled after {limit}s: target={target} expected={expected}; rows={rows}; listing={listing}')

    def test_text(self, path, broken, round_no, held=False):
        title = 'case ' + path
        marker = self.root / 'probe-flags' / ('started-' + str(round_no))
        gate = ("import {writeFileSync} from 'node:fs';\n" if held else '')
        body = (f"writeFileSync({json.dumps(str(marker))},'started');await new Promise(r=>setTimeout(r,10000));" if held else '')
        if path.startswith('node/'):
            imports = "import test from 'node:test';\nimport assert from 'node:assert/strict';\n"
            assertion = f'assert.equal({1 if broken else 0},0);'
            register = 'test'
        else:
            imports = "import {it,expect} from 'vitest';\n"
            assertion = f'expect({1 if broken else 0}).toBe(0);'
            register = 'it'
        return (imports + gate + "import {epoch} from '../shared.mjs';\n" +
                f"{register}({json.dumps(title)},async()=>{{if(epoch<0)throw Error('negative');{body}{assertion}}});\n" +
                f'// unique generation {round_no}\n')

    def plain(self, round_no):
        report = self.home / f'plain-{round_no}.json'
        vitest = Path(args.modules).resolve() / 'vitest/vitest.mjs'
        p = self.run('node', str(vitest), 'run', '--reporter=json', '--outputFile=' + str(report),
                     accepted=(0, 1), timeout=120)
        assert report.is_file(), f'Vitest did not write JSON: {p.stdout} {p.stderr}'
        data = json.loads(report.read_text())
        assert data.get('numTotalTests') == 64, f'plain Vitest did not run 64 tests: {data}'
        outcomes = {}
        for test in data['testResults']:
            path = str(Path(test['name']).relative_to(self.root))
            assertions = test.get('assertionResults', [])
            assert len(assertions) == 1, (path, assertions)
            state = assertions[0]['status']
            assert state in ('passed', 'failed'), (path, state)
            outcomes[path] = 'pass' if state == 'passed' else 'fail'
        assert set(outcomes) == set(self.files[:-1]), outcomes
        p = self.run('node', '--test', '--test-reporter=tap', 'node/group.test.mjs', accepted=(0, 1))
        assert re.search(r'^# tests 1$', p.stdout, re.M), f'node:test did not run one test: {p.stdout}'
        assert re.search(r'^# fail [01]$', p.stdout, re.M), p.stdout
        outcomes['node/group.test.mjs'] = 'fail' if p.returncode else 'pass'
        return outcomes

    def status(self):
        p = self.sq('status', '--json', accepted=(0, 1, 3))
        status = json.loads(p.stdout)
        assert status.get('available') is True, status
        # These are actual CLI counts, not counts reconstructed only from SQL.
        fields = ['counts', 'knownFailureCounts', 'testFilesWithoutChecks',
                  'pendingByPhase', 'testFilesWithoutChecksRunning', 'testFilesListed',
                  'fileLevelCounts', 'testFileCounts', 'testFilesByPhase', 'testsByPhase', 'runsOpen']
        counts = {key: status[key] for key in fields if key in status}
        assert 'counts' in counts, status
        assert counts['counts']['current'] == 2 * len(self.files), counts
        assert counts['counts'].get('pending', 0) == 0, counts
        return counts

    def once(self, mark, target, broken):
        text = '\n'.join(self.heard[mark:])
        # A check header names the path/title on one line; error detail may repeat the path.
        wanted = 'FAIL' if broken else 'PASS'
        other = 'PASS' if broken else 'FAIL'
        lines = [line for line in text.splitlines() if target in line and re.match(r'^\s*(FAIL|PASS)\s{2,}', line)]
        right = sum(re.match(r'^\s*' + wanted + r'\s{2,}', line) is not None for line in lines)
        wrong = sum(re.match(r'^\s*' + other + r'\s{2,}', line) is not None for line in lines)
        assert right == 1 and wrong == 0, f'{target}: expected exactly one {wanted}, got right={right} wrong={wrong}; hook outputs={self.heard[mark:]}'
        return {'fail': right if broken else 0, 'pass': right if not broken else 0}

    def execute(self):
        began = time.monotonic()
        self.hook('session-start', 'SessionStart')
        self.settle(limit=300)
        initial = self.status()
        results[self.label + '_initial_counts'] = initial
        log('B initial', self.label, 'files', len(self.files), 'counts', initial)
        targets = ['a/f00.test.mjs', 'b/f00.test.mjs', 'node/group.test.mjs']
        for round_no in range(args.rounds):
            tick = time.monotonic()
            target = targets[(round_no // 2) % len(targets)]
            broken = round_no % 2 == 0
            # Explicitly mark the start of the observation window before any changed bytes.
            mark = len(self.heard)
            modes = []
            trace_before = self.trace.read_text().splitlines() if self.trace.exists() else []
            if args.instrumented:
                # A structural source addition prevents narrow withdrawal. Both builds
                # use the same low listing limits; the named test still goes first.
                self.put(f'added-{round_no}.mjs', f'export const generation = {round_no};\n')
                modes.append('structural-addition')
            if round_no == 12:
                self.commit('before branch switch')
                self.git('switch', '-qc', 'probe-alternate')
                self.put('shared.mjs', f'export const epoch = {round_no + 100};\n')
                self.commit('alternate branch bytes')
                self.git('switch', '-q', 'main')
                self.git('switch', '-q', 'probe-alternate')
                modes.append('branch-switch')
            if round_no in (8, 24):
                # Graceful shutdown/restart of the actual daemon, retaining its store.
                self.sq('stop')
                self.sq('start')
                modes.append('daemon-restart')
            if round_no == 18:
                self.put(target, self.test_text(target, broken, round_no, held=True))
                started = self.root / 'probe-flags' / f'started-{round_no}'
                deadline = time.monotonic() + 120
                while not started.exists() and time.monotonic() < deadline:
                    self.hook(path=target)
                    time.sleep(.2)
                assert started.exists(), 'held test never began; cannot claim a run was stopped'
                self.sq('stop', '--until-start')
                self.put(target, self.test_text(target, broken, round_no))
                self.sq('start')
                modes.append('stopped-active-run')
            else:
                self.put(target, self.test_text(target, broken, round_no))
            if round_no % 8 == 6:
                # The two actual writes are 100 ms apart, with the first post-write hook after both.
                time.sleep(.1)
                self.put('shared.mjs', f'export const epoch = {round_no + 1000};\n')
                modes.append('two-edits-100ms')
            elif round_no % 8 == 2 and round_no != 18:
                self.put('shared.mjs', f'export const epoch = {round_no + 2000};\n')
                modes.append('shared-source-edit')
            modes.append('broken' if broken else 'fixed')
            rows = self.settle(target, 'fail' if broken else 'pass')
            plain = self.plain(round_no)
            saved = {row[1]: row[3] for row in rows}
            assert saved == plain, f'plain != known_states at {self.label} round {round_no}: stored={saved} plain={plain}'
            keyed_results = self.sql('''SELECT c.test_path,r.outcome FROM test_file_keys k
                JOIN worktrees w ON w.id=k.worktree_id
                JOIN checks c ON c.project=k.project AND c.test_path=k.path AND c.kind='test'
                JOIN results r ON r.check_id=c.id AND r.key=k.key
                WHERE w.root=? ORDER BY c.test_path''', (str(self.root),))
            assert len(keyed_results) == len(self.files), keyed_results
            assert dict(keyed_results) == plain, f'plain != results at {self.label} round {round_no}: {keyed_results}'
            # Drain two later hooks, so an incorrectly repeated alert is observable.
            for _ in range(2):
                self.hook()
                time.sleep(.3)
            told = self.once(mark, target, broken)
            counts = self.status()
            expected_fails = sum(outcome == 'fail' for outcome in plain.values())
            assert counts['knownFailureCounts']['current'] == expected_fails, (counts, expected_fails)
            trace_after = self.trace.read_text().splitlines() if self.trace.exists() else []
            assert trace_after[:len(trace_before)] == trace_before
            calls = [[int(v) for v in line.split()] for line in trace_after[len(trace_before):]]
            record = {'short_path_calls': len(calls), 'short_path_rows': calls, 'round': round_no, 'modes': modes, 'target': target, 'outcomes_checked': len(saved),
                      'failures': expected_fails, 'told': told, 'counts': counts,
                      'seconds': round(time.monotonic() - tick, 3)}
            results[self.label].append(record)
            persist()
            log('B round', self.label, round_no, ','.join(modes), json.dumps(record, sort_keys=True))
        results[self.label + '_seconds'] = round(time.monotonic() - began, 3)
        exercised = sum(r['short_path_calls'] > 0 for r in results[self.label])
        with_keyed = sum(any(row[2] > 0 for row in r['short_path_rows']) for r in results[self.label])
        results[self.label + '_exercised_rounds'] = exercised
        results[self.label + '_keyed_rounds'] = with_keyed
        log('B EXERCISE', self.label, 'rounds', exercised, 'with_keyed', with_keyed)
        if args.instrumented and self.label == 'head':
            assert exercised >= 20, f'only {exercised}/40 head rounds exercised short path'
            assert with_keyed > 0, 'no short-path call left non-NULL keys'

    def close(self):
        try:
            self.sq('stop', '--until-start', accepted=(0, 1), timeout=40)
        finally:
            self.temp.cleanup()


for label in ['base', 'head']:
    if args.side not in (label, 'both'):
        continue
    fixture = None
    try:
        fixture = Fixture(label, getattr(args, label + '_bin'))
        fixture.execute()
    except BaseException as e:
        text = ''.join(traceback.format_exception(type(e), e, e.__traceback__))
        results['errors'].append({'side': label, 'kind': type(e).__name__, 'error': text})
        log('B FAILED', label, text)
        persist()
    finally:
        if fixture is not None:
            try:
                fixture.close()
            except BaseException as e:
                results['errors'].append({'side': label, 'kind': 'cleanup', 'error': str(e)})
                persist()

if args.side == 'both' and len(results['base']) == args.rounds and len(results['head']) == args.rounds:
    for base, head in zip(results['base'], results['head']):
        if base['counts'] != head['counts']:
            results['errors'].append({'kind': 'counts-mismatch', 'round': base['round'],
                                      'base': base['counts'], 'head': head['counts']})

persist()
passed = not results['errors'] and all(len(results[side]) == args.rounds
                                     for side in ['base', 'head'] if args.side in (side, 'both'))
print(f"test result: {'ok' if passed else 'FAILED'}. B base={len(results['base'])} head={len(results['head'])} rounds; errors={len(results['errors'])}; per-round files=65", flush=True)
raise SystemExit(0 if passed else 1)

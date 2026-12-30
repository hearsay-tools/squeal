"""Throwaway paired public-interface probe; no live installations or stores."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time

p = argparse.ArgumentParser()
p.add_argument('stable')
p.add_argument('beta')
p.add_argument('out')
a = p.parse_args()
out = Path(a.out).resolve()
out.mkdir(parents=True, exist_ok=True)
base = Path(tempfile.mkdtemp(prefix='s3-', dir=os.environ['TMPDIR']))
records = {}

def paths(value, prefix=''):
    found = set()
    if isinstance(value, dict):
        for k, v in value.items():
            child = prefix + '.' + k if prefix else k
            found.add(child)
            found.update(paths(v, child))
    elif isinstance(value, list):
        for v in value:
            found.update(paths(v, prefix + '[]'))
    return found

def sanitize(text):
    return text.replace(str(base), '<probe>').replace(str(Path(a.stable).resolve()), '<stable>').replace(str(Path(a.beta).resolve()), '<beta>')

try:
    for side, entry in [('stable', a.stable), ('beta', a.beta)]:
        root = base / side / 'project'
        home = base / side / 'home'
        tmp = base / side / 'tmp'
        for d in (root, home, tmp):
            d.mkdir(parents=True)
        env = {'PATH': os.environ['PATH'], 'HOME': str(home), 'TMPDIR': str(tmp),
               'XDG_CONFIG_HOME': str(home / '.config'), 'XDG_CACHE_HOME': str(home / '.cache'),
               'XDG_DATA_HOME': str(home / '.local/share'), 'XDG_RUNTIME_DIR': str(home / 'runtime'),
               'GIT_CONFIG_NOSYSTEM': '1', 'GIT_NO_REPLACE_OBJECTS': '1', 'LANG': 'C.UTF-8'}
        (home / 'runtime').mkdir(mode=0o700)
        cmd = ['node', str(Path(entry).resolve())] if side == 'stable' else [str(Path(entry).resolve())]
        env['CLAUDE_PLUGIN_ROOT'] = str(Path(entry).resolve().parents[2] if side == 'stable' else Path(entry).resolve().parents[1])
        env['CLAUDE_PLUGIN_DATA'] = str(home / 'plugin-data')
        results = []
        def call(label, args, stdin=None, timeout=18):
            start = time.monotonic()
            try:
                r = subprocess.run(cmd + args, cwd=root, env=env, input=stdin, text=True, capture_output=True, timeout=timeout)
                code, stdout, stderr = r.returncode, r.stdout, r.stderr
            except subprocess.TimeoutExpired as e:
                code, stdout, stderr = 'timeout', (e.stdout or b'').decode() if isinstance(e.stdout, bytes) else e.stdout or '', (e.stderr or b'').decode() if isinstance(e.stderr, bytes) else e.stderr or ''
            record = {'label': label, 'args': args, 'code': code, 'ms': round((time.monotonic()-start)*1000), 'stdout': sanitize(stdout), 'stderr': sanitize(stderr)}
            try:
                value = json.loads(stdout)
                record['fields'] = sorted(paths(value))
            except (ValueError, TypeError):
                pass
            results.append(record)
            print(json.dumps({'side': side, **record}), flush=True)
            return record
        def hook(label, event, bundle):
            previous = cmd[:]
            args = ['hook', 'claude-code', bundle]
            if side == 'stable':
                cmd[:] = ['node', str(Path(entry).resolve().parent.parent / (bundle + '.mjs'))]
                args = []
            try:
                payload = {'session_id': 's3-session', 'cwd': str(root), 'hook_event_name': event, 'source': 'startup', 'tool_calls': [{'tool_name': 'Edit'}]}
                return call(label, args, stdin=json.dumps(payload))
            finally:
                cmd[:] = previous
        subprocess.run(['git', 'init', '-qb', 'main'], cwd=root, env=env, check=True, capture_output=True)
        subprocess.run(['git', 'config', 'user.email', 'probe@example.invalid'], cwd=root, env=env, check=True)
        subprocess.run(['git', 'config', 'user.name', 'Probe'], cwd=root, env=env, check=True)
        (root/'package.json').write_text('{"name":"probe","private":true}')
        (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'unit','include':['*.test.cjs']}], 'coverage':{'enabled':False}, 'complexity':{'enabled':False}, 'baseline':{'onStart':'lookup-only'}}))
        (root/'a.test.cjs').write_text("require('node:test')('one',()=>{require('node:assert/strict').equal(1,2)});\n")
        subprocess.run(['git', 'add', '.'], cwd=root, env=env, check=True)
        subprocess.run(['git', 'commit', '-qm', 'fixture'], cwd=root, env=env, check=True, capture_output=True)
        try:
            call('version', ['--version'])
            help_result = call('help', ['--help'])
            names = sorted(set(re.findall(r'^  squeal ([a-z][a-z-]+)', help_result['stdout'], re.M)))
            for name in names:
                call('help:' + name, [name, '--help'])
            call('unknown-command', ['s3-no-command'])
            call('empty-status', ['status','--json'])
            call('checks-empty', ['checks','--json'])
            call('empty-ps', ['ps','--json'])
            call('empty-failures', ['failures','--json'])
            start = call('start-smoke', ['start'])
            smoke = call('run-smoke', ['run','--all','--wait','8000'])
            status = call('status-full', ['status','--full','--json'])
            # A green wrapper or an available store alone proves no execution.
            snap = json.loads(status['stdout'])
            assert start['code'] == 0 and smoke['code'] == 1, (side, start, smoke)
            assert snap['available'] is True and len(snap['knownFailures']) == 1, (side, snap)
            print('SMOKE_EXECUTED ' + side, flush=True)
            call('named-fail', ['status','--wait','1000','a.test.cjs','--json'])
            call('focus-fail', ['status','a.test.cjs','--check','one','--json'])
            call('failures', ['failures','--json'])
            call('why', ['why','one','--include-logs','--json'])
            call('checks', ['checks','--json'])
            call('code', ['code','--json'])
            call('lint', ['lint','--json'])
            call('impact', ['impact','--json'])
            call('ps', ['ps','--repo','--json'])
            call('ps-locks', ['ps','--locks','--repo','--json'])
            hook('hook-register', 'SessionStart', 'session-start')
            hook('hook-prompt', 'UserPromptSubmit', 'user-prompt-submit')
            hook('hook-baseline', 'PostToolBatch', 'post-tool-batch')
            # Repair without an explicit run: normal automatic validation must answer.
            (root/'a.test.cjs').write_text("require('node:test')('one',()=>{require('node:assert/strict').equal(2,2)});\n")
            call('named-recovery', ['status','--wait','6000','a.test.cjs','--json'])
            call('status-recovery', ['status','--json'])
            recovery = hook('hook-recovery', 'PostToolBatch', 'post-tool-batch')
            repeated = hook('hook-recovery-repeated', 'PostToolBatch', 'post-tool-batch')
            assert 'PASS' in recovery['stdout'] and 'PASS' not in repeated['stdout'], (side, recovery, repeated)
            (root/'a.test.cjs').write_text("require('node:test')('one',()=>{require('node:assert/strict').equal(3,2)});\n")
            call('named-second-fail', ['status','--wait','6000','a.test.cjs','--json'])
            failure = hook('hook-failure', 'PostToolBatch', 'post-tool-batch')
            repeated = hook('hook-failure-repeated', 'PostToolBatch', 'post-tool-batch')
            assert 'FAIL' in failure['stdout'] and 'FAIL' not in repeated['stdout'], (side, failure, repeated)
            hook('hook-end', 'SessionEnd', 'session-end')
            print('DELIVERY_ONCE ' + side, flush=True)
            call('no-selection', ['status','not-present.js','--json'])
            call('bad-wait', ['status','--wait','wrong','--json'])
            call('bad-run', ['run','--all','--wait','wrong'])
            call('bad-retry', ['retry','a.test.cjs','--reason','wrong'])
            call('ci-proof-missing', ['ci','proof','--json'])
        finally:
            call('stop', ['stop','--until-start'])
            records[side] = results
            (out/(side+'.json')).write_text(json.dumps(results, indent=2)+'\n')
    comparison = {}
    for s in records['stable']:
        b = next((b for b in records['beta'] if b['label']==s['label']), None)
        if b is None:
            comparison[s['label']] = {'missingBetaSample': True}
            continue
        delta = {'stableCode':s['code'], 'betaCode':b['code']}
        if 'fields' in s or 'fields' in b:
            delta.update(stableOnly=sorted(set(s.get('fields',[]))-set(b.get('fields',[]))), betaOnly=sorted(set(b.get('fields',[]))-set(s.get('fields',[]))))
        if s['label'].startswith('help'):
            flags = lambda v: sorted(set(re.findall(r'(?<!\w)--[a-z][a-z-]*', v)))
            delta.update(stableFlags=flags(s['stdout']), betaFlags=flags(b['stdout']))
        comparison[s['label']] = delta
    (out/'comparison.json').write_text(json.dumps(comparison, indent=2)+'\n')
finally:
    shutil.rmtree(base)

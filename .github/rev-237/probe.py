#!/usr/bin/env python3
"""Independent release probes A, C, E, F. Run on free GitHub runners only.
Based on the observable fixtures in 6fa546c943:probe1046.py and
c9b970c8dc:probe.py. Raw evidence always precedes any plain-run comparison.
"""
import collections
import json
import os
from pathlib import Path
import re
import shutil
import signal
import sqlite3
import statistics
import subprocess as sp
import tempfile
import time
import traceback
import uuid

W = Path(os.environ['GITHUB_WORKSPACE'])
CASE = os.environ.get('PROBE_CASE', 'A')
RUNNER = os.environ.get('PROBE_RUNNER', 'node')
VERSION = os.environ.get('PROBE_VERSION', 'head')
PHASE = os.environ.get('PROBE_MODE', 'pilot')
OUT = W / 'evidence'
OUT.mkdir(exist_ok=True)
NODE = shutil.which('node')
PYTHON = str(W / '.review-venv/bin/python')
COUNTS = {'A': 30, 'C': 30, 'E': 2, 'F': 40}
ROUNDS = 2 if PHASE == 'pilot' else COUNTS[CASE]


def emit(row):
    row.update(case=CASE, runner=RUNNER, phase=PHASE)
    with (OUT / 'rows.jsonl').open('a') as f:
        f.write(json.dumps(row) + '\n')
    print(json.dumps(row), flush=True)


def wait(fn, label, timeout=60):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        x = fn()
        if x:
            return x
        time.sleep(.025)
    raise RuntimeError('timeout: ' + label)


def observe(fn, timeout=60):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if fn():
            return True
        time.sleep(.025)
    return False


def command(args, root, env, input=None, timeout=90):
    begin = time.time_ns() // 1_000_000
    t = time.monotonic()
    p = sp.run(list(map(str, args)), cwd=root, env=env, input=input,
               text=True, capture_output=True, timeout=timeout)
    return dict(args=list(map(str, args)), exit=p.returncode, out=p.stdout,
                err=p.stderr, begin=begin, seconds=time.monotonic()-t)


class Project:
    def __init__(self, version, label, files):
        self.version = version
        self.home = Path(tempfile.mkdtemp(prefix='joint237-'))
        self.root = self.home / 'repo'
        self.root.mkdir()
        (self.root / 'tests').mkdir()
        (self.home / 'tmp').mkdir()
        self.control = self.home / 'control'
        self.control.mkdir()
        self.logs = []
        self.children = []
        self.names = [self.path(n) for n in range(files)]
        self.env = {k: v for k, v in os.environ.items()
                    if k not in ('GH_TOKEN', 'GITHUB_TOKEN', 'ACTIONS_RUNTIME_TOKEN',
                                 'ACTIONS_ID_TOKEN_REQUEST_TOKEN')}
        self.env.update(HOME=str(self.home), TMPDIR=str(self.home / 'tmp'),
                        XDG_RUNTIME_DIR=str(self.home), GIT_NO_REPLACE_OBJECTS='1',
                        PYTHONDONTWRITEBYTECODE='1', PROBE_DIR=str(self.control),
                        CLAUDE_CODE_SESSION_ID=f'{label}-{uuid.uuid4()}',
                        GIT_AUTHOR_NAME='Review', GIT_AUTHOR_EMAIL='review@example.test',
                        GIT_COMMITTER_NAME='Review', GIT_COMMITTER_EMAIL='review@example.test')
        cfg = {'baseline': {'onStart': 'lookup-only'}, 'coverage': {'enabled': False},
               'lint': {'enabled': False}, 'complexity': {'enabled': False},
               'runner': {'tierSize': 2, 'timeoutMs': 60000},
               'observe': {'runtimeInputs': False}, 'vitest': {'exclude': ['**/*']}}
        if RUNNER == 'node':
            cfg['nodeTest'] = [{'name': 'app', 'node': NODE, 'include': ['tests/*.test.mjs']}]
        elif RUNNER == 'pytest':
            cfg['pytest'] = [{'name': 'app', 'python': PYTHON,
                              'batchSize': 1, 'include': ['tests/test_*.py']}]
        else:
            cfg['vitest'] = {}
            self.put('vitest.config.mjs', "export default{test:{include:['tests/*.test.mjs'],minWorkers:1,maxWorkers:1,fileParallelism:false}};\n")
        self.put('squeal.config.json', json.dumps(cfg))
        self.put('package.json', '{"name":"joint-review","private":true,"type":"module"}')
        self.put('.gitignore', 'node_modules/\n__pycache__/\n.pytest_cache/\n')
        (self.root / 'node_modules').symlink_to(W / 'node_modules')
        for n in range(files):
            self.source(n, 1)
            self.put(self.path(n), self.test(n))
        for args in (['git', 'init', '-qb', 'main'], ['git', 'add', '-A'],
                     ['git', 'commit', '-qm', 'fixture']):
            r = self.cmd(args)
            assert r['exit'] == 0, r
        self.select(version)

    def select(self, version):
        self.version = version
        if version == 'stable':
            self.bin = [NODE, W / 'published/stable/dist/cli/squeal.mjs']
            self.env.pop('SQUEAL_RUNNER_HOST', None)
        elif version == 'beta236':
            self.bin = [W / 'published/beta236/bin/squeal']
            self.env['SQUEAL_RUNNER_HOST'] = str(W / 'published/beta236/dist/cli/runner-host.mjs')
        else:
            self.bin = [W / 'binaries' / version / 'squeal']
            self.env['SQUEAL_RUNNER_HOST'] = str(W / 'binaries' / version / 'dist/cli/squeal.mjs')

    def path(self, n):
        return f'tests/test_{n:03}.py' if RUNNER == 'pytest' else f'tests/test_{n:03}.test.mjs'

    def put(self, path, text):
        (self.root / path).write_text(text)

    def source(self, n, value):
        self.put(f'value_{n:03}.py' if RUNNER == 'pytest' else f'value_{n:03}.mjs',
                 f'value={value}\n' if RUNNER == 'pytest' else f'export const value={value};\n')

    def test(self, n):
        if RUNNER == 'pytest':
            return f'''from value_{n:03} import value
import os,time,json
from pathlib import Path
# Capture before any gate; each file writes its own attempt log.
d=Path(os.environ['PROBE_DIR']);p=d/'{n:03}.jsonl'
seen=[json.loads(s) for s in p.read_text().splitlines()] if p.exists() else []
attempt=1+sum(s['phase']=='start' for s in seen)
fact=dict(file='{self.path(n)}',value=value,attempt=attempt)
with p.open('a') as f:f.write(json.dumps(dict(fact,phase='start',at=time.time_ns()//1000000))+'\\n')
def test_probe_{n:03}():
    while (d/f'hold-{n:03}-{{attempt}}').exists():time.sleep(.005)
    with p.open('a') as f:f.write(json.dumps(dict(fact,phase='end',at=time.time_ns()//1000000))+'\\n')
    assert value==1
'''
        header = "import test from 'node:test';" if RUNNER == 'node' else "import{test}from'vitest';"
        text = header + f'''import{{value}}from'../value_{n:03}.mjs';import fs from'node:fs';
const d=process.env.PROBE_DIR,p=d+'/{n:03}.jsonl';
const seen=fs.existsSync(p)?fs.readFileSync(p,'utf8').trim().split('\\n').filter(Boolean).map(s=>JSON.parse(s)):[];
const attempt=1+seen.filter(s=>s.phase==='start').length;
const fact={{file:'{self.path(n)}',value,attempt}};
fs.appendFileSync(p,JSON.stringify({{...fact,phase:'start',at:Date.now()}})+'\\n');
test('probe_{n:03}',async()=>{{
 while(fs.existsSync(d+'/hold-{n:03}-'+attempt))await new Promise(r=>setTimeout(r,5));
 fs.appendFileSync(p,JSON.stringify({{...fact,phase:'end',at:Date.now()}})+'\\n');
 if(value!==1)throw Error('wrong value '+value);
}});
'''
        if CASE=='C' and n==0:
            text=text.replace('import{value}', 'import{value as sourceValue}')
            text=text.replace("const d=process.env.PROBE_DIR", "const value=fs.existsSync(process.env.PROBE_DIR+'/repair-000')?1:sourceValue;\nconst d=process.env.PROBE_DIR")
        return text

    def cmd(self, args, **kw):
        r = command(args, self.root, self.env, **kw)
        self.logs.append(r)
        return r

    def cli(self, *args, **kw):
        return self.cmd([*self.bin, *args], **kw)

    def spawn(self, *args):
        p = sp.Popen(list(map(str, [*self.bin, *args])), cwd=self.root, env=self.env,
                     text=True, stdout=sp.PIPE, stderr=sp.PIPE)
        self.children.append(p)
        return p

    def finish(self, p):
        out, err = p.communicate(timeout=90)
        return {'exit': p.returncode, 'out': out, 'err': err}

    def start(self):
        r = self.cli('start')
        assert r['exit'] == 0, r
        return r

    def trace(self, directory=None):
        rows = []
        for path in (directory or self.control).glob('*.jsonl'):
            rows.extend(json.loads(s) for s in path.read_text().splitlines() if s)
        return sorted(rows, key=lambda x: (x['at'], x['file'], x['attempt']))

    def count(self, n):
        return sum(r['phase'] == 'start' and r['file'] == self.path(n) for r in self.trace())

    def hold(self, n, attempt):
        (self.control / f'hold-{n:03}-{attempt}').write_text('')

    def release(self, n, attempt):
        (self.control / f'hold-{n:03}-{attempt}').unlink(missing_ok=True)

    def release_all(self):
        for p in self.control.glob('hold-*'):
            p.unlink()

    def sql(self, query, args=()):
        path = self.root / '.git/squeal/store.sqlite'
        if not path.exists():
            return []
        with sqlite3.connect(f'file:{path}?mode=ro', uri=True, timeout=3) as c:
            c.row_factory = sqlite3.Row
            return [dict(r) for r in c.execute(query, args)]

    def stored(self):
        with sqlite3.connect(f'file:{self.root / ".git/squeal/store.sqlite"}?mode=ro', uri=True, timeout=3) as c:
            c.row_factory = sqlite3.Row
            c.execute('BEGIN')
            return {'keys': [dict(r) for r in c.execute('select path,key,revision,pending from test_file_keys order by path')],
                    'known': [dict(r) for r in c.execute("select c.test_path as path,k.outcome,k.validity,k.pending_phase from known_states k join checks c on c.id=k.check_id where c.kind='test' order by c.test_path")],
                    'runs': [dict(r) for r in c.execute('select id,started_at,ended_at,end_state,test_files from runs order by rowid')],
                    'retries': self.retries()}

    def retries(self):
        rows = self.sql("select value from meta where key='retries'")
        return json.loads(rows[0]['value']) if rows else []

    def plain(self):
        directory = self.home / ('plain-' + str(uuid.uuid4()))
        directory.mkdir()
        if (self.control/'repair-000').exists():
            (directory/'repair-000').write_text('')
        env = {**self.env, 'PROBE_DIR': str(directory)}
        args = ([PYTHON, '-m', 'pytest', '-q', *self.names] if RUNNER == 'pytest'
                else [NODE, '--test', *self.names] if RUNNER == 'node'
                else [NODE, W / 'node_modules/vitest/vitest.mjs', 'run', *self.names])
        result = command(args, self.root, env, timeout=120)
        traces = self.trace(directory)
        counts = collections.Counter(r['file'] for r in traces if r['phase'] == 'end')
        assert dict(counts) == {p: 1 for p in self.names}, (counts, result)
        expected = {r['file']: 'pass' if r['value'] == 1 else 'fail'
                    for r in traces if r['phase'] == 'end'}
        assert (result['exit'] == 0) == all(v == 'pass' for v in expected.values()), result
        return {'command': result, 'expected': expected, 'trace': traces}

    def compare(self, saved, plain):
        actual = {r['path']: r['outcome'] for r in saved['known'] if r['validity'] == 'current'}
        return {p: {'plain': v, 'stored': actual.get(p)} for p, v in plain['expected'].items() if actual.get(p) != v}

    def kill(self):
        found = []
        for p in Path('/proc').glob('[0-9]*'):
            try:
                args = (p / 'cmdline').read_bytes().split(b'\0')
                if any(a.startswith(b'--serve-live') for a in args) and str(self.root / '.git').encode() in args:
                    found.append(int(p.name))
            except OSError:
                continue
        assert len(found) == 1, found
        os.kill(found[0], signal.SIGKILL)
        time.sleep(.25)
        return found[0]

    def hook(self, event='PostToolBatch', edited=False):
        entry = 'session-start' if event == 'SessionStart' else 'post-tool-batch'
        payload = {'session_id': self.env['CLAUDE_CODE_SESSION_ID'],
                   'cwd': str(self.root), 'hook_event_name': event,
                   'tool_calls': [{'tool_name': 'Edit'}] if edited else []}
        if event == 'SessionStart':
            payload['source'] = 'startup'
        return self.cli('hook', 'claude-code', entry, input=json.dumps(payload), timeout=15)

    def close(self, label):
        self.release_all()
        try:
            self.cli('stop', '--until-start', timeout=40)
        except Exception as e:
            self.logs.append({'cleanup_error': repr(e)})
        for p in self.children:
            if p.poll() is None:
                p.terminate()
                try:
                    p.wait(timeout=5)
                except sp.TimeoutExpired:
                    p.kill()
                    p.wait(timeout=5)
        destination = OUT / label
        destination.mkdir(exist_ok=True)
        (destination / 'commands.json').write_text(json.dumps(self.logs))
        (destination / 'traces.json').write_text(json.dumps(self.trace()))
        db = self.root / '.git/squeal/store.sqlite'
        if db.exists():
            with sqlite3.connect(db) as src, sqlite3.connect(destination / 'store.sqlite') as dst:
                src.backup(dst)
            for log in db.parent.glob('*.log'):
                shutil.copy(log, destination / log.name)
        shutil.rmtree(self.home)


def case_a(n, version):
    p = Project(version, f'A-{n}', 60)
    row = {'round': n, 'version': version, 'interruption': 'stop' if n % 2 == 0 else 'kill'}
    try:
        p.source(59, 0)
        p.cmd(['git','add','-A'])
        p.cmd(['git','commit','-qm','initial failing last file'])
        p.hold(59, 2)
        row['start'] = p.start()
        first = p.spawn('run', 'tests', '--wait', '60000')
        row['twenty_ended'] = observe(lambda: len({r['file'] for r in p.trace() if r['phase']=='end'})>=20, 45)
        # Put the gates in only after ordinary work has made progress.
        for i in range(30, 60):
            p.hold(i, 1)
        row['before_interrupt'] = p.stored()
        row['interrupt_trace'] = p.trace()
        row['interrupted'] = p.cli('stop') if row['interruption'] == 'stop' else {'pid': p.kill()}
        row['first_command'] = p.finish(first)
        for i in range(30, 60):
            p.release(i, 1)
        row['restart'] = p.start()
        row['restart_first_look'] = p.stored()
        time.sleep(5)
        row['restart_after_five_seconds'] = p.stored()
        resumed = p.spawn('run', 'tests', '--wait', '60000')
        row['confirmation_reached'] = observe(lambda: p.count(59)>=2, 15)
        row['during_confirmation'] = p.stored()
        # A publication beside the automatic confirmation must not orphan debt.
        p.put('value_000.py' if RUNNER == 'pytest' else 'value_000.mjs',
              'value=1 # publication during confirmation\n' if RUNNER == 'pytest'
              else 'export const value=1; // publication during confirmation\n')
        old = next((r['key'] for r in row['during_confirmation']['keys'] if r['path']==p.path(0)), None)
        row['publication_reached'] = observe(lambda: any(r['path']==p.path(0) and r['key']!=old for r in p.stored()['keys']), 10)
        p.release(59, 2)
        row['resumed_command'] = p.finish(resumed)
        row['settled'] = observe(lambda: all(r['ended_at'] is not None for r in p.stored()['runs'])
             and len({r['path'] for r in p.stored()['known'] if r['validity']=='current'})==60,
             10)
        row['status'] = p.cli('status', '--wait', '60000', '.', '--json', timeout=75)
        row['saved_before_plain'] = p.stored()
        row['trace_before_plain'] = p.trace()
        row['plain'] = p.plain()
        row['differences'] = p.compare(row['saved_before_plain'], row['plain'])
        row['pending'] = [r for r in row['saved_before_plain']['keys'] if r['pending'] is not None]
    except Exception:
        row['error'] = traceback.format_exc()
        row['trace_at_error'] = p.trace()
        try:
            row['saved_at_error'] = p.stored()
        except Exception as e:
            row['snapshot_error'] = repr(e)
    finally:
        p.close(f'A-{version}-{n}')
    return row


def case_c(n, version):
    p = Project(version, f'C-{n}', 2)
    row = {'round': n, 'version': version}
    try:
        p.source(0, 0)
        p.cmd(['git','add','-A'])
        p.cmd(['git','commit','-qm','initial failing retry target'])
        p.start()
        row['initial'] = p.cli('run', 'tests', '--wait', '60000')
        wait(lambda: p.count(0)>=2 and len(p.stored()['known']) == 2 and
             all(r['ended_at'] is not None for r in p.stored()['runs']) and
             not any(r['pending'] for r in p.stored()['keys']), 'initial pass settles')
        held = p.count(0) + 1
        p.hold(0, held)
        forced = p.spawn('run', '--all', '--force', '--wait', '60000')
        wait(lambda: p.count(0) >= held, 'forced target starts')
        row['before_ask'] = p.stored()
        retry = p.spawn('retry', p.path(0), '--reason', 'environment')
        row['retry_command'] = p.finish(retry)
        wait(lambda: len(p.retries()) == 1 and p.retries()[0].get('claim'), 'retry durable claim')
        row['claimed'] = p.retries()
        # Another file's imported source changes while both requests wait.
        row['edit_target'] = 0 if n % 2 == 0 else 1
        p.source(row['edit_target'], 1 if row['edit_target']==0 else 0)
        if row['edit_target']==1:
            (p.control/'repair-000').write_text('')
        row['edit_at_ms'] = time.time_ns() // 1_000_000
        p.release(0, held)
        row['forced_command'] = p.finish(forced)
        row['settled'] = observe(lambda: p.retries() and all(r.get('end') for r in p.retries()), 15)
        row['status'] = p.cli('status', '--wait', '60000', '.', '--json', timeout=75)
        row['saved_before_plain'] = p.stored()
        row['trace_before_plain'] = p.trace()
        row['plain'] = p.plain()
        row['differences'] = p.compare(row['saved_before_plain'], row['plain'])
        current_key = next(r['key'] for r in row['saved_before_plain']['keys'] if r['path']==p.path(0))
        completions = []
        for r in row['saved_before_plain']['retries']:
            end = r.get('end') or {}
            run = next((x for x in row['saved_before_plain']['runs'] if x['id']==end.get('runId')), None)
            want = row['plain']['expected'][p.path(0)]
            completions.append({'request': r, 'run': run, 'lapsed':r['key']!=current_key,
                                'after_ask': bool(run) and run['started_at'] >= r['askedAt'],
                                'outcome_matches_plain': end.get('outcome') == ('passed' if want=='pass' else 'failed')})
        row['completion_comparisons'] = completions
        row['pending'] = [r for r in row['saved_before_plain']['keys'] if r['pending'] is not None]
    except Exception:
        row['error'] = traceback.format_exc()
        row['trace_at_error'] = p.trace()
    finally:
        p.close(f'C-{version}-{n}')
    return row


def case_e(n, version):
    p = Project(version, f'E-{n}', 2)
    row = {'round': n, 'version': version, 'stages': []}
    try:
        for stage, selected in enumerate([version, 'beta236', 'stable', version]):
            p.select(selected)
            result = {'version': selected, 'start': p.start()}
            if stage == 0:
                result['run'] = p.cli('run', '--all', '--force', '--wait', '60000')
            else:
                p.source(0, 1 if stage % 2 == 0 else 0)
            result['status'] = p.cli('status', '--wait', '60000', '.', '--json', timeout=75)
            if selected=='stable':
                result['before_explicit_demand']={'status':result['status'],'stored':p.stored()}
                result['explicit_demand']=p.cli('run','tests','--wait','60000')
                result['status']=p.cli('status','--wait','60000','.','--json',timeout=75)
            result['saved_before_plain'] = p.stored()
            result['trace_before_plain'] = p.trace()
            result['plain'] = p.plain()
            result['differences'] = p.compare(result['saved_before_plain'], result['plain'])
            result['pending'] = [r for r in result['saved_before_plain']['keys'] if r['pending'] is not None]
            result['stop'] = p.cli('stop')
            row['stages'].append(result)
    except Exception:
        row['error'] = traceback.format_exc()
    finally:
        p.close(f'E-{version}-{n}')
    return row


def hook_text(hook):
    def strings(value):
        if isinstance(value, str):
            return [value]
        if isinstance(value, dict):
            return [s for child in value.values() for s in strings(child)]
        if isinstance(value, list):
            return [s for child in value for s in strings(child)]
        return []
    raw = hook['out'] + hook['err']
    try:
        return '\n'.join(strings(json.loads(hook['out']))) + '\n' + hook['err']
    except (ValueError, TypeError):
        return raw


def measure_f(p, start, count):
    measurements = []
    for i in range(start, start+count):
        value = i % 2
        t = time.monotonic()
        p.source(0, value)
        hooks = []
        found = None
        while time.monotonic() - t < 60:
            h = p.hook(edited=len(hooks)==0)
            hooks.append(h)
            text = hook_text(h)
            # Decode structured output first; match an actual result line.
            told = bool(re.search(r'(?m)^\s*FAIL\s+.*(?:test_000|probe_000)', text)) if value==0 else bool(re.search(r'(?m)^\s*PASS\s+.*(?:test_000|probe_000|\d+ checks recovered)', text))
            if told:
                found = time.monotonic()-t
                break
            time.sleep(.025)
        saved = p.stored()
        measurements.append({'edit':i,'value':value,'edit_to_message_seconds':found,
                             'first_hook':hooks[0],'hooks':hooks,'tool_calls':len(hooks),
                             'saved_before_plain':saved,
                             'right_at_message':any(r['outcome']==('pass' if value else 'fail') and r['validity']=='current' for r in saved['known'])})
    return measurements


def case_f():
    projects = {v: Project(v, 'F', 1) for v in ['base','head']}
    rows = {v: {'round':1,'version':v,'measurements':[]} for v in projects}
    count = 2 if PHASE=='pilot' else 40
    block = 2 if PHASE=='pilot' else 10
    try:
        # Each version keeps one session; only its own daemon runs in its block.
        for start in range(0,count,block):
            for version,p in projects.items():
                row = rows[version]
                row.setdefault('starts',[]).append(p.start())
                if start==0:
                    row['registration']=p.hook('SessionStart')
                    row['initial']=p.cli('run','--all','--force','--wait','60000')
                    row['baseline_hooks']=[p.hook() for _ in range(2)]
                row['measurements'].extend(measure_f(p,start,block))
                row.setdefault('stops',[]).append(p.cli('stop'))
        for version,p in projects.items():
            row=rows[version]
            row['saved_before_plain']=p.stored()
            row['plain']=p.plain()
            row['differences']=p.compare(row['saved_before_plain'],row['plain'])
            values=[m['edit_to_message_seconds'] for m in row['measurements'] if m['edit_to_message_seconds'] is not None]
            row['missing_messages']=len(row['measurements'])-len(values)
            row['median']=statistics.median(values) if values else None
            row['p95']=sorted(values)[max(0,int(len(values)*.95+.999)-1)] if values else None
    except Exception:
        for row in rows.values():row['error']=traceback.format_exc()
    finally:
        for version,p in projects.items():p.close('F-'+version)
    return list(rows.values())


def main():
    if CASE=='F':
        rows=case_f()
        for row in rows:emit(row)
    else:
        fn={'A':case_a,'C':case_c,'E':case_e}[CASE]
        rows=[]
        start=int(os.environ.get('PROBE_SHARD','0'))*5 if PHASE=='full' and CASE in ('A','C') else 0
        total=5 if PHASE=='full' and CASE in ('A','C') else ROUNDS
        for n in range(start+1,start+total+1):
            row=fn(n,VERSION)
            rows.append(row)
            emit(row)
    if any(r.get('error') for r in rows):raise SystemExit(1)


if __name__=='__main__':main()

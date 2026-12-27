#!/usr/bin/env python3
"""Independent Linux resource/control probe for row 032-1042. No build step.

Copy beside the existing common.py and bash_series.py to scripts/review-1042/.
Run in isolated Linux CI with the release candidate already built:
  RUNNER_TEMP=... SQUEAL_NODE=/absolute/path/to/node \
    REVIEW_VERSION=candidate REVIEW_SHA=96e7744e9e8662574928a283d7cb6d45b2064314 \
    python3 scripts/review-1042/resources.py

REPO is parents[2]; CLI is review-1042-bins/base-squeal; evidence is under
review-1042-evidence/resources-<unique-run>/. Uses the old World/packet APIs;
no oracle executable, pytest, SQL writes, private RPC, or product edits.
The parent owns below-limit exact base/head byte comparisons and link/checkout
controls. This script does not perform those controls or the optional 4097
revision exercise. Its generated-file control is node:test with two tests/tree.

Budgets are harness safeguards, never product latency limits. Packet's existing
12 s subprocess safeguard is retained. RESOURCE_OBSERVE_SECONDS (default 180)
bounds each observation; an expired budget means incomplete evidence. No RSS or
wall-time threshold is invented. Linux /proc VmHWM is lifetime high-water RSS;
VmRSS is also sampled every 10 ms. Neither includes runner-host descendants.
"""

import concurrent.futures
import contextlib
import copy
import json
import os
import pathlib
import shutil
import sqlite3
import subprocess
import sys
import threading
import time
import traceback
import types
import uuid
import xml.etree.ElementTree as ET

CANDIDATE = '96e7744e9e8662574928a283d7cb6d45b2064314'
BASE = 'f701cababdbee3788db317af7a03610e6e19b6ed'
REPO = pathlib.Path(__file__).resolve().parents[2]
os.environ['REVIEW_FUNCTIONS_ONLY'] = '1'  # importing packet must not run series
os.environ.setdefault('REVIEW_VERSION', 'candidate-1042')
os.environ.setdefault('REVIEW_SHA', CANDIDATE)
os.environ['SQUEAL_HOOK_DEBUG'] = '1'
import common
import bash_series as series

SAME = os.environ.get('RESOURCE_SAME_INPUTS') == '1'
RUN = uuid.uuid4().hex[:12]
OUT = REPO / 'review-1042-evidence' / ('resources-' + RUN)
OUT.mkdir(parents=True, exist_ok=False)
CLI = REPO / 'review-1042-bins/base-squeal'
OBSERVE = float(os.environ.get('RESOURCE_OBSERVE_SECONDS', '180'))
LOCK = threading.RLock()
EVENTS = OUT / 'events.jsonl'
FIXTURES = tuple((size, mode) for size in (int(os.environ['RESOURCE_SIZE']),)
                 for mode in ('pending', 'ready-control'))
# N-1 generated files + the real dependency dep0.mjs = exactly N dirty paths.
BULK = pathlib.PurePosixPath(*(['generated-resource-control-files'] * 5))
TRANSITIONS = {'break': 'PASS -> FAIL', 'fix': 'FAIL -> PASS'}


def emit(kind, **fields):
    row = dict(kind=kind, **fields)
    with LOCK:
        with EVENTS.open('a') as f:
            f.write(json.dumps(row) + '\n')
        print(json.dumps(row), flush=True)


# Old and parent-adjusted helpers both work. Only this process's module globals
# change; neither helper's source nor the parent's event files are modified.
common.REPO = REPO
common.OUT = OUT
common.emit = emit
series.OUT = OUT
series.emit = emit
PACKET_CLOCK = threading.local()


def packet_subprocess(*args, **kwargs):
    # Instrument the actual subprocess boundary rather than the preceding SQL
    # snapshot. Each concurrent packet keeps its own clock in thread local data.
    PACKET_CLOCK.began_ns = time.monotonic_ns()
    measurement = OUT / ('hook-memory-' + uuid.uuid4().hex + '.txt')
    command = ['/usr/bin/time', '-v', '-o', str(measurement)] + list(args[0])
    try:
        return subprocess.run(command, *args[1:], **kwargs)
    finally:
        PACKET_CLOCK.ended_ns = time.monotonic_ns()
        import re
        measured = measurement.read_text() if measurement.exists() else ''
        match = re.search(r'Maximum resident set size \(kbytes\): (\d+)', measured)
        PACKET_CLOCK.rss_kib = int(match[1]) if match else None


series.subprocess = types.SimpleNamespace(run=packet_subprocess)


def require(ok, label, detail=None):
    if not ok:
        raise AssertionError((label, detail))


@contextlib.contextmanager
def read_db(w):
    # Short snapshots, mode=ro; no long-lived read transaction across a sleep.
    db = sqlite3.connect(w.dbPath.resolve().as_uri() + '?mode=ro', uri=True,
                         timeout=1)
    db.row_factory = sqlite3.Row
    try:
        yield db
    finally:
        db.close()


def snapshot(w):
    # Columns documented in frozen-store-and-keys.md / src/core/store/schema.ts.
    with read_db(w) as db:
        rows = db.execute('''
            SELECT w.root, w.id AS worktree_id, w.daemon_socket,
                   c.full_name AS name, c.test_path AS path,
                   s.outcome, s.validity, s.pending_phase,
                   k.key, k.revision, k.pending AS key_pending
            FROM worktrees w JOIN known_states s ON s.worktree_id=w.id
            JOIN checks c ON c.id=s.check_id
            JOIN test_file_keys k ON k.worktree_id=w.id
                 AND k.project=c.project AND k.path=c.test_path
            WHERE c.kind='test' ORDER BY w.root,c.full_name
        ''').fetchall()
        revisions = db.execute('''SELECT worktree_id,MAX(number) AS revision,COUNT(*) AS count
            FROM revisions GROUP BY worktree_id''').fetchall()
    return dict(rows=[dict(r) for r in rows], revisions=[dict(r) for r in revisions])


def tree_rows(w, snap, index):
    root = str(w.roots[index].resolve())
    return {r['name']: r for r in snap['rows'] if r['root'] == root}


def active(w, snap, index):
    return tree_rows(w, snap, index).get(f'ROOT_{index}_active', {})


def wait_for(w, label, predicate):
    deadline = time.monotonic() + OBSERVE
    last = None
    transient = None
    while time.monotonic() < deadline:
        require(w.process.poll() is None, 'DAEMON_EXIT', w.process.returncode)
        try:
            last = snapshot(w)
            if predicate(last):
                emit('sql-wait', label=w.label, step=label, snapshot=last)
                return last
        except sqlite3.OperationalError as error:
            if 'locked' not in str(error).lower() and 'busy' not in str(error).lower():
                raise
            transient = str(error)
        time.sleep(.01)
    emit('observation-exhausted', label=w.label, step=label, last=last,
         last_busy=transient, harness_budget_s=OBSERVE)
    raise TimeoutError('Harness observation budget exhausted: ' + label)


class RSS:
    def __init__(self, w):
        self.w = w
        self.stop_event = threading.Event()
        self.peak_sample_kib = 0
        self.high_water_kib = 0
        self.samples = 0
        self.errors = []
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self):
        with (self.w.out / 'daemon-rss.jsonl').open('w') as f:
            while not self.stop_event.is_set():
                process = self.w.process
                if process is not None and process.poll() is None:
                    try:
                        fields = {}
                        for line in pathlib.Path(f'/proc/{process.pid}/status').read_text().splitlines():
                            if line.startswith(('VmRSS:', 'VmHWM:')):
                                name, value, unit = line.split()
                                require(unit == 'kB', 'PROC_RSS_UNIT', line)
                                fields[name.rstrip(':')] = int(value)
                        require('VmRSS' in fields and 'VmHWM' in fields,
                                'PROC_RSS_FIELDS', fields)
                        self.peak_sample_kib = max(self.peak_sample_kib, fields['VmRSS'])
                        self.high_water_kib = max(self.high_water_kib, fields['VmHWM'])
                        self.samples += 1
                        f.write(json.dumps(dict(monotonic_ns=time.monotonic_ns(),
                                                pid=process.pid, **fields)) + '\n')
                        f.flush()
                    except FileNotFoundError:
                        if process.poll() is None:
                            self.errors.append('daemon /proc status disappeared')
                    except Exception:
                        self.errors.append(traceback.format_exc())
                self.stop_event.wait(.01)

    def close(self):
        self.stop_event.set()
        self.thread.join(timeout=3)
        require(not self.thread.is_alive(), 'RSS_SAMPLER_DID_NOT_STOP')
        return dict(pid=self.w.process.pid if self.w.process else None,
                    samples=self.samples, sampled_peak_kib=self.peak_sample_kib,
                    lifetime_high_water_kib=self.high_water_kib, errors=self.errors,
                    includes_descendants=False, nominal_sample_ms=10)


class ResourceWorld(common.World):
    def quiet_source(self, index):
        if not SAME:
            return super().quiet_source(index)
        return "import {test} from 'node:test';const index=process.cwd().endsWith('/peer1')?1:0;test('ROOT_'+index+'_quiet',()=>{});\n"

    def source(self, index, n):
        if SAME:
            return """import {test} from 'node:test';
import assert from 'node:assert/strict';
import {appendFileSync} from 'node:fs';
import value, * as dependency from './dep0.mjs';
const index=process.cwd().endsWith('/peer1')?1:0;
const mark=(event)=>appendFileSync(process.env.HSQ_RESOURCE_MARKERS+'/tree-'+index+'.jsonl',
 JSON.stringify({event,token:dependency.token??'baseline',pid:process.pid,ns:process.hrtime.bigint().toString()})+'\\n');
test('ROOT_'+index+'_active',async()=>{mark('start');try{await new Promise(r=>setTimeout(r,400));
 assert.equal(value,'good','ROOT_'+index+'_break_0');}finally{mark('done');}});
"""
        # The marker is outside both worktrees. It cannot itself create revisions.
        # CLOCK_MONOTONIC on Linux underlies Node hrtime and Python monotonic_ns.
        return """import {test} from 'node:test';
import assert from 'node:assert/strict';
import {appendFileSync} from 'node:fs';
import value, * as dependency from './dep0.mjs';
const mark = (event) => appendFileSync(process.env.HSQ_RESOURCE_MARKERS + '/tree-%d.jsonl',
  JSON.stringify({event,token:dependency.token ?? 'baseline',pid:process.pid,
                  ns:process.hrtime.bigint().toString()}) + '\\n');
test('ROOT_%d_active', async () => {
  mark('start');
  try {
    await new Promise(resolve => setTimeout(resolve, 400));
    assert.equal(value, 'good', 'ROOT_%d_break_0');
  } finally { mark('done'); }
});
""" % (index, index, index)

    def start(self, force_initial=True, resume_stopped=False):
        self.cli = CLI  # old common.py hard-codes a different bins directory
        markers = self.top / 'active-markers'
        markers.mkdir(exist_ok=True)
        self.env['HSQ_RESOURCE_MARKERS'] = str(markers)
        # Each tree is clean at session registration, including ROOT_1 names.
        for root in self.roots:
            self.git(root, 'add', 'active.test.mjs', 'quiet.test.mjs')
            self.git(root, 'commit', '--allow-empty', '-qm', 'resource control baseline')
        self.rss = RSS(self)
        super().start(force_initial=force_initial, resume_stopped=(resume_stopped or os.environ['REVIEW_VERSION'].startswith('stable-')))


def markers(w, index, token):
    path = pathlib.Path(w.env['HSQ_RESOURCE_MARKERS']) / f'tree-{index}.jsonl'
    rows = []
    for line in path.read_text().splitlines() if path.exists() else ():
        try:
            row = json.loads(line)
        except ValueError:
            continue  # a concurrently appended last line may be incomplete
        if row.get('token') == token:
            rows.append(row)
    return rows


def hooks(w, phase, stage, changed, count=1):
    # packet's old API addresses roots[0]. A shallow view preserves each tree's
    # actual session id while avoiding any mutation of the shared World object.
    barrier = threading.Barrier(len(w.roots) * count)

    def one(index, ordinal):
        view = copy.copy(w)
        view.roots = [w.roots[index]]
        view.label = f'{w.label}-tree{index}-{phase}-{stage}-{ordinal}'
        view.serial = f'{phase}-{stage}-{index}-{ordinal}'
        before = snapshot(w)
        barrier.wait(timeout=10)
        began = time.monotonic_ns()
        try:
            row = series.packet(view, 'Bash', phase + '-' + stage, changed)
        except subprocess.TimeoutExpired as error:
            emit('hook-harness-timeout', label=view.label, tree=index,
                 safeguard_s=error.timeout, stdout=str(error.stdout),
                 stderr=str(error.stderr), elapsed_ms=(time.monotonic_ns()-began)/1e6)
            raise
        began = PACKET_CLOCK.began_ns
        ended = PACKET_CLOCK.ended_ns
        after = snapshot(w)
        row.update(label=w.label, tree=index, ordinal=ordinal, stage=stage, began_ns=began,
                   ended_ns=ended, hook_rss_kib=PACKET_CLOCK.rss_kib, before=before, after=after)
        emit('resource-hook', **row)
        return row

    rows, errors = [], []
    with concurrent.futures.ThreadPoolExecutor(max_workers=len(w.roots)*count) as pool:
        jobs = [pool.submit(one, i, n) for i in range(len(w.roots)) for n in range(count)]
        for job in jobs:
            try:
                rows.append(job.result())
            except Exception:
                errors.append(traceback.format_exc())
    require(not errors, 'HOOK_GROUP_INCOMPLETE', errors)
    return rows


def generate(w, size):
    began = time.monotonic()
    for root in w.roots:
        folder = root.joinpath(*BULK.parts)
        folder.mkdir(parents=True)
        for n in range(size-1):
            suffix = 'mjs' if n % 2 == 0 else 'txt'
            content = f'export default {n};\n' if suffix == 'mjs' else f'control {n}\n'
            (folder / f'f{n:06d}.{suffix}').write_text(content)
    emit('generated', label=w.label, per_tree=size-1,
         mjs_per_tree=(size-1+1)//2, txt_per_tree=(size-1)//2,
         path_prefix=str(BULK), write_ms=(time.monotonic()-began)*1000)
    # Confirm the real watcher recorded every generated file. Do not equate the
    # count of files written by Python with the count observed by the daemon.
    deadline = time.monotonic() + OBSERVE
    seen = []
    while time.monotonic() < deadline:
        require(w.process.poll() is None, 'DAEMON_EXIT', w.process.returncode)
        with read_db(w) as db:
            seen = [dict(r) for r in db.execute('''
                SELECT w.root,COUNT(DISTINCT json_extract(c.value,'$.path')) AS paths
                FROM worktrees w JOIN revisions r ON r.worktree_id=w.id,
                     json_each(r.changes) c
                WHERE r.trigger<>'start' AND json_extract(c.value,'$.path') LIKE ?
                GROUP BY w.root
            ''', (str(BULK) + '/%',)).fetchall()]
        if len(seen) == 2 and all(r['paths'] == size-1 for r in seen):
            emit('watcher-count', label=w.label, rows=seen)
            # Read the large JSON payloads once, outside hook timing and the
            # running-test witness. Fast SQL polling above uses only small rows.
            with read_db(w) as db:
                sizes = [dict(r) for r in db.execute('''SELECT worktree_id,
                    SUM(length(CAST(changes AS BLOB))) AS change_bytes
                    FROM revisions GROUP BY worktree_id''').fetchall()]
            emit('recorded-change-bytes', label=w.label, rows=sizes)
            return
        time.sleep(.5)
    emit('watcher-count-incomplete', label=w.label, rows=seen)
    raise TimeoutError('Harness budget exhausted waiting for generated-file revisions')


def dirty_count(w, index, size):
    root = w.roots[index]
    p = subprocess.run(['git', 'status', '--porcelain=v1', '-z', '--untracked-files=all'],
                       cwd=root, env=w.env, capture_output=True, timeout=OBSERVE)
    require(p.returncode == 0, 'GIT_STATUS', p.stderr.decode(errors='replace'))
    records = [r for r in p.stdout.split(b'\0') if r]
    paths = [r[3:].decode() for r in records]
    require(len(paths) == size and len(set(paths)) == size, 'DIRTY_PATH_COUNT',
            dict(tree=index, expected=size, actual=len(paths)))
    require('dep0.mjs' in paths and all(p == 'dep0.mjs' or p.startswith(str(BULK)+'/')
                                      for p in paths), 'UNPLANNED_DIRTY_PATH')
    emit('dirty-count', label=w.label, tree=index, paths=len(paths))


def is_ready(w, snap, want, old=None):
    for i in range(2):
        rows = tree_rows(w, snap, i)
        if set(rows) != {f'ROOT_{i}_active', f'ROOT_{i}_quiet'}:
            return False
        for name, row in rows.items():
            expected = want if name.endswith('_active') else 'pass'
            if (row['outcome'] != expected or row['validity'] != 'current'
                    or row['pending_phase'] is not None or row['key_pending'] is not None
                    or not row['key']):
                return False
        if old is not None and active(w, snap, i)['key'] == old[i]:
            return False
    return True


def plain_agreement(w, phase, want):
    results = []
    for i, root in enumerate(w.roots):
        # Retain exact JUnit/stdout/stderr, unlike the old plain() API. No pytest.
        p = subprocess.run([w.node, '--test', '--test-reporter=junit',
                            'active.test.mjs', 'quiet.test.mjs'], cwd=root, env=w.env,
                           capture_output=True, text=True, timeout=30)
        (w.out / f'plain-{phase}-tree{i}.xml').write_text(p.stdout)
        (w.out / f'plain-{phase}-tree{i}.stderr').write_text(p.stderr)
        xml = ET.fromstring(p.stdout)
        tests = list(xml.iter('testcase'))
        expected = {f'ROOT_{i}_active': want, f'ROOT_{i}_quiet': 'pass'}
        got = {t.get('name'): ('fail' if t.find('failure') is not None
                              or t.find('error') is not None else 'pass') for t in tests}
        require(len(tests) == 2 and got == expected, 'PLAIN_COUNT_OR_RESULTS', got)
        require(not any(t.find('skipped') is not None for t in tests), 'PLAIN_SKIPPED')
        require(p.returncode == (1 if want == 'fail' else 0), 'PLAIN_EXIT', p.returncode)
        results.append(got)
    snap = wait_for(w, phase+'-plain-agreement', lambda s: is_ready(w, s, want))
    emit('plain-agreement', label=w.label, phase=phase, plain=results, snapshot=snap)
    return results


def check_news(w, phase, want, old, all_hooks, quiet):
    wanted = TRANSITIONS[phase]
    other = TRANSITIONS['fix' if phase == 'break' else 'break']
    for i in range(2):
        rows = [r for r in all_hooks if r['tree'] == i]
        news = [r for r in rows if wanted in r['text']]
        require(len(news) == 1, 'MISSING_OR_DUPLICATED_TRANSITION',
                dict(tree=i, wanted=wanted, hooks=rows))
        require(news[0]['text'].count(wanted) == 1, 'DUPLICATED_IN_PACKET', news[0])
        require(f'ROOT_{i}_active' in news[0]['text'], 'TRANSITION_TEST_ID', news[0])
        for row in rows:
            text = row['text']
            require(row['code'] == 0, 'HOOK_EXIT', row)
            require(other not in text, 'WRONG_TRANSITION', row)
            require(f'ROOT_{1-i}_' not in text, 'CROSS_TREE_NEWS', row)
            for line in text.splitlines():
                require(not ('dep0.mjs' in line and
                             ('No result for' in line or 'no test Squeal runs reads' in line)),
                        'COVERED_DEPENDENCY_CALLED_UNCOVERED', row)
            if wanted in text:
                a = active(w, row['after'], i)
                require(a.get('outcome') == want and a.get('validity') == 'current'
                        and a.get('key') not in (None, old[i]),
                        'NEWS_NOT_CURRENT_AT_RETURN', row)
                if phase == 'break':
                    require("seen by Squeal's run" in text, 'FAILURE_PROVENANCE', row)
    require(all(r['text'] == '' for r in quiet), 'QUIET_NOT_SILENT', quiet)


def diagnostic(w, stage):
    with read_db(w) as db:
        rows=db.execute("""SELECT k.worktree_id,k.project,k.path,k.key,k.revision,r.created_at,
            t.updated_by,t.closure_paths,e.hash AS environment,ew.files AS environment_files,
            p.key AS producer_key
            FROM test_file_keys k
            LEFT JOIN revisions r ON r.worktree_id=k.worktree_id AND r.number=k.revision
            LEFT JOIN test_files t ON t.project=k.project AND t.path=k.path
            LEFT JOIN test_file_keys p ON p.worktree_id=t.updated_by AND p.project=k.project AND p.path=k.path
            LEFT JOIN worktree_environment_hashes e ON e.worktree_id=k.worktree_id AND e.project=k.project
            LEFT JOIN environment_walks ew ON ew.project=e.project AND ew.environment=e.hash
            WHERE k.path='active.test.mjs'""").fetchall()
        for source in rows:
            row=dict(source)
            row['trusted_producer']=(row['updated_by']==row['worktree_id'] or row['producer_key']==row['key'])
            root=db.execute('SELECT root FROM worktrees WHERE id=?',(row['worktree_id'],)).fetchone()[0]
            for field in ('closure_paths','environment_files'):
                value=row.pop(field)
                row[field+'_bytes']=len(value.encode()) if value is not None else None
                try:names=json.loads(value) if value is not None else None
                except ValueError:names=None
                row[field+'_count']=len(names) if isinstance(names,list) else None
                row[field+'_small_sample']=names[:12] if isinstance(names,list) else None
                row[field+'_directories']=[]
                for name in names or []:
                    if not name.endswith('/'):continue
                    try:
                        at=(pathlib.Path(root)/name).stat().st_ctime*1000
                        row[field+'_directories'].append(dict(path=name,ctime_ms=at,since=row['created_at'],safe=at+20<row['created_at']))
                    except Exception as error:row[field+'_directories'].append(dict(path=name,error=repr(error)))
            emit('proof-input-diagnostic',label=w.label,stage=stage,**row)


def phase(w, size, mode, name, want):
    old_snap = snapshot(w)
    old = [active(w, old_snap, i)['key'] for i in range(2)]
    tokens = [f'{RUN}-{size}-{mode}-{name}-tree{0 if SAME else i}' for i in range(2)]
    changed = time.monotonic()
    # Both edits precede any hooks. Distinct content makes their key evidence
    # independent, even when both trees are expected to fail.
    for i, root in enumerate(w.roots):
        value = 'bad' if want == 'fail' else 'good'
        (root/'dep0.mjs').write_text(f'export default {json.dumps(value)};\n'
                                  f'export const token={json.dumps(tokens[i])};\n')
    if SAME:
        require((w.roots[0]/'active.test.mjs').read_bytes()==(w.roots[1]/'active.test.mjs').read_bytes(),'SAME_TEST_TEXT')
        require((w.roots[0]/'dep0.mjs').read_bytes()==(w.roots[1]/'dep0.mjs').read_bytes(),'SAME_DEPENDENCY_TEXT')
    pending_hooks = []
    if mode == 'pending':
        pending = wait_for(w, name+'-new-inputs-running', lambda s: any(
            any(m['event'] == 'start' for m in markers(w, i, tokens[i]))
            and not any(m['event'] == 'done' for m in markers(w, i, tokens[i]))
            for i in range(2)))
        emit('pending-witness', label=w.label, phase=name, snapshot=pending)
        pending_hooks = hooks(w, name, 'pending', changed)
    ready = wait_for(w, name+'-new-key-current', lambda s: is_ready(w, s, want, old))
    if SAME:
        require(active(w,ready,0)['key']==active(w,ready,1)['key'],'SAME_INPUTS_REQUIRE_SAME_KEYS',ready)
    # Readiness is an SQL new-key/current witness, never a sleep or status guess.
    ready_hooks = hooks(w, name, 'ready', changed)
    quiet = hooks(w, name, 'quiet', changed)
    all_hooks = pending_hooks + ready_hooks + quiet
    for i in range(2):
        dirty_count(w, i, size)
        runs = markers(w, i, tokens[i])
        # Capture before plain Node appends its own markers. A reused process
        # may run the failure confirmation too; pair each start/done in order.
        starts, intervals = {}, []
        for r in runs:
            if r['event'] == 'start':
                starts[r['pid']] = int(r['ns'])
            elif r['event'] == 'done' and r['pid'] in starts:
                intervals.append((starts.pop(r['pid']), int(r['ns'])))
        require(intervals and all(b-a >= 390_000_000 for a, b in intervals),
                'ACTIVE_TEST_NOT_400MS', intervals)
        emit('active-durations', label=w.label, phase=name, tree=i,
             intervals_ns=intervals, durations_ms=[(b-a)/1e6 for a,b in intervals])
    if mode == 'pending':
        intervals = []
        for i in range(2):
            starts = {}
            for m in markers(w, i, tokens[i]):
                if m['event'] == 'start': starts[m['pid']] = int(m['ns'])
                elif m['event'] == 'done' and m['pid'] in starts:
                    intervals.append((starts.pop(m['pid']),int(m['ns'])))
        overlaps = [any(a <= h['began_ns'] < b for a,b in intervals) for h in pending_hooks]
        require(overlaps and all(overlaps),'HOOKS_NOT_BESIDE_RUNNING_TEST',dict(overlaps=overlaps,intervals=intervals))
    initially_missing = [i for i in range(2) if not any(TRANSITIONS[name] in h['text'] for h in all_hooks if h['tree']==i)]
    diagnostic(w, name+'-ready')
    if initially_missing:
        emit('initially-missing-news',label=w.label,phase=name,trees=initially_missing)
        for attempt in range(10):
            time.sleep(.5)
            extra = hooks(w,name,'followup-'+str(attempt),changed,count=1)
            all_hooks.extend(extra)
            if all(any(TRANSITIONS[name] in h['text'] for h in all_hooks if h['tree']==i) for i in initially_missing):break
    diagnostic(w, name+'-after-followups')
    delivery = []
    stops = []
    for i in range(2):
        rows = [h for h in all_hooks if h['tree']==i]
        news = [h for h in rows if TRANSITIONS[name] in h['text']]
        require(len(news)<=1,'DUPLICATE_TOOL_NEWS',dict(tree=i,news=news))
        # Stop in every cell, also verifies the receipt after a tool delivery.
        view=copy.copy(w);view.roots=[w.roots[i]];view.serial='stop-diagnostic-'+name
        stop=series.packet(view,None,name+'-stop-diagnostic',changed,'stop')
        stops.append(stop)
        emit('comparison-stop',tree=i,**stop)
        stop_tells=TRANSITIONS[name] in stop['text']
        require(not(news and stop_tells),'DUPLICATED_AT_STOP',dict(tree=i,news=news,stop=stop))
        for row in rows+[stop]:
            require(row['code']==0,'HOOK_EXIT',row)
            require(TRANSITIONS['fix' if name=='break' else 'break'] not in row['text'],'WRONG_TRANSITION',row)
            require(f'ROOT_{1-i}_' not in row['text'],'CROSS_TREE_NEWS',row)
        first=news[0] if news else stop if stop_tells else None
        delivery.append(dict(tree=i, event='tool' if news else 'Stop' if stop_tells else 'missing',
            told_ms=first['at_ms'] if first else None, longest_tool_ms=max(h['hook_ms'] for h in rows),
            longest_hook_ms=max(h['hook_ms'] for h in rows+[stop]),stop_ms=stop['hook_ms'],
            silent_tool_hooks=sum(not h['text'] for h in rows),tool_hook_count=len(rows)))
    # Always continue to the repair after missing failure, and retain plain oracle.
    plain = plain_agreement(w, name, want)
    result = dict(size=size, mode=mode, phase=name, wanted=want, trees=2, initially_missing=initially_missing,
                  completed_tree_phases=2, plain=plain, ready=ready, delivery=delivery,
                  hook_ms=[dict(tree=r['tree'], stage=r['stage'], ms=r['hook_ms'],rss_kib=r['hook_rss_kib'])
                           for r in all_hooks])
    emit('resource-phase-complete', label=w.label, **result)
    return result


def cleanup(w):
    errors = []
    rss = None
    if getattr(w, 'rss', None) is not None:
        try:
            rss = w.rss.close()
        except Exception:
            errors.append(traceback.format_exc())
    # Preserve logs and markers even when World.__init__ failed halfway through.
    if getattr(w, 'out', None) is not None:
        sources = []
        if getattr(w, 'roots', None):
            sources.append((w.roots[0]/'.git/squeal/logs', 'hook-traces'))
        if getattr(w, 'top', None):
            sources.append((w.top/'active-markers', 'active-markers'))
        for source, target in sources:
            if source.exists():
                try:
                    shutil.copytree(source, w.out/target, dirs_exist_ok=True)
                except Exception:
                    errors.append(traceback.format_exc())
    if getattr(w, 'env', None) is not None and getattr(w, 'cli', None) is not None:
        for root in getattr(w, 'roots', []):
            try:
                w.call(root, ['stop'], timeout=20)
            except Exception:
                errors.append(traceback.format_exc())
    process = getattr(w, 'process', None)
    if process is not None and process.poll() is None:
        try:
            process.terminate()
            process.wait(timeout=20)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)
        except Exception:
            errors.append(traceback.format_exc())
    for log in getattr(w, 'logs', []):
        log.close()
    return rss, errors


def main():
    summary = dict(candidate=CANDIDATE, base=BASE, observed_sha=os.environ['REVIEW_SHA'],
                   version=os.environ['REVIEW_VERSION'], repo=str(REPO), cli=str(CLI),
                   planned_fixtures=len(FIXTURES), planned_phases=len(FIXTURES)*2,
                   planned_tree_phases=len(FIXTURES)*4, results=[], fixtures=[], errors=[],
                   parent_scope=['below-limit exact base/head byte comparison',
                                 'link and checkout controls'],
                   omitted=['4097 real source-change revisions'],
                   budgets_are_product_limits=False)
    emit('resource-plan', **summary)
    for size, mode in FIXTURES:
        label = f'resources-{RUN}-{size}-{mode}'
        w = ResourceWorld.__new__(ResourceWorld)
        completed = 0
        try:
            require(sys.platform.startswith('linux'), 'LINUX_REQUIRED')
            require(CLI.is_file() and os.access(CLI, os.X_OK), 'RELEASE_CLI_REQUIRED', str(CLI))
            require(len(os.environ['REVIEW_SHA']) == 40, 'PINNED_SHA_REQUIRED')
            require(OBSERVE > 0, 'OBSERVATION_BUDGET_POSITIVE')
            ResourceWorld.__init__(w, 'base', 'node', 2, label)
            # The binaries are supplied by CI; filename alone cannot prove SHA or
            # release profile. Retain the actual version, requiring parent provenance.
            version = w.call(w.roots[0], ['--version'])
            require(version.returncode == 0, 'VERSION_COMMAND', version.stderr)
            emit('binary-version', label=label, stdout=version.stdout,
                 supplied_build_sha=os.environ['REVIEW_SHA'],
                 release_profile_verification='parent scope; not independently inspected')
            initial = wait_for(w, 'baseline-pass', lambda s: is_ready(w, s, 'pass'))
            sockets = {r['daemon_socket'] for r in initial['rows']}
            common_dirs = {(root / w.git(root, 'rev-parse', '--git-common-dir').strip()).resolve()
                           for root in w.roots}
            require(len(common_dirs) == 1 and w.process.poll() is None,
                    'SHARED_CLONE_AND_LIVE_COORDINATOR', list(map(str, common_dirs)))
            emit('shared-clone', common_dirs=list(map(str, common_dirs)),
                 coordinator_pid=w.process.pid, legacy_sockets=list(sockets))
            require(len(set(w.sessions.values())) == 2, 'TWO_DISTINCT_SESSIONS')
            generate(w, size)
            wait_for(w, 'generated-files-settled', lambda s: is_ready(w, s, 'pass'))
            drain = hooks(w, 'baseline', 'drain', time.monotonic(), count=1)
            require(not any(t in r['text'] for r in drain for t in TRANSITIONS.values()),
                    'BASELINE_HAS_TRANSITION', drain)
            for name, want in (('break', 'fail'), ('fix', 'pass')):
                result = phase(w, size, mode, name, want)
                summary['results'].append(result)
                completed += 1
        except Exception as error:
            row = dict(label=label, size=size, mode=mode, error=repr(error),
                       trace=traceback.format_exc(),
                       evidence='incomplete' if isinstance(error, (TimeoutError,
                                   subprocess.TimeoutExpired)) else 'probe-check-failed')
            summary['errors'].append(row)
            emit('resource-error', **row)
        finally:
            try:
                rss, errors = cleanup(w)
                if rss is None or rss['samples'] == 0 or rss['errors']:
                    errors.append('Missing or incomplete daemon RSS evidence: ' + repr(rss))
                fixture = dict(label=label, size=size, mode=mode,
                               completed_phases=completed, rss=rss, cleanup_errors=errors)
                summary['fixtures'].append(fixture)
                for error in errors:
                    summary['errors'].append(dict(label=label, cleanup=error))
                emit('resource-fixture', **fixture)
            except Exception:
                summary['errors'].append(dict(label=label, cleanup=traceback.format_exc()))
            summary['completed_phases'] = len(summary['results'])
            summary['completed_tree_phases'] = sum(r['completed_tree_phases']
                                                   for r in summary['results'])
            summary['completed_fixtures'] = sum(f['completed_phases'] == 2
                                               for f in summary['fixtures'])
            summary['probe_status'] = ('complete' if not summary['errors'] and
                summary['completed_phases'] == summary['planned_phases'] and
                summary['completed_tree_phases'] == summary['planned_tree_phases'] and
                summary['completed_fixtures'] == summary['planned_fixtures']
                else 'failed-or-incomplete')
            (OUT/'summary.json').write_text(json.dumps(summary, indent=2))
    emit('resource-summary', **summary)
    return int(summary['probe_status'] != 'complete')


if __name__ == '__main__':
    raise SystemExit(main())

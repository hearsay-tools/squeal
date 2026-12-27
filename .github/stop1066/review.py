#!/usr/bin/env python3
"""Independent row-1059 probe and judgement.

The fixture deliberately records a failure before a later edit.  The probe takes
that stored verdict before every plain run, then attributes words to each hook
from raw output only.  ``Known failures:`` is a status summary, not a message.
"""
import json, os, re, statistics, subprocess as sp, time, traceback
from pathlib import Path
from proof import Target, hook_args, owed, logs, now
from probe_b import text_of
from project_b import OUT, RUNNER

HARNESS = os.environ.get('HARNESS', 'claude-code')
VERSIONS = os.environ.get('VERSIONS', 'base head').split()
ROUNDS = int(os.environ.get('ROUNDS', '2'))
SCENARIO = os.environ.get('SCENARIO') or 'target'
ARM = os.environ.get('STOP_ARM', 'trio')
TOOL_EVENT = 'PostToolUse' if HARNESS == 'codex' else 'PostToolBatch'


def packet(p, session='A', event='Stop', active=False):
    x = {'session_id': p.sessions[session], 'cwd': str(p.root),
         'hook_event_name': event, 'tool_calls': []}
    if event == 'SessionStart': x['source'] = 'startup'
    if event == 'Stop': x['stop_hook_active'] = active
    return x


def call(p, session='A', event='Stop', active=False):
    names = {'SessionStart': 'session-start', 'UserPromptSubmit': 'user-prompt-submit',
             'PostToolBatch': 'post-tool-batch', 'PostToolUse': 'post-tool-use', 'Stop': 'stop'}
    return p.cmd(hook_args(p, names[event]), input=json.dumps(packet(p, session, event, active)), timeout=15)


def setup(p):
    # Policy is part of the test: this also exercises the block decision seam.
    cfg = json.loads((p.root / 'squeal.config.json').read_text())
    if SCENARIO == 'block':
        cfg['stop'] = {'blockOnKnownFailures': True}
    if SCENARIO == 'input':
        cfg['inputs'] = {'tests/test_001.test.mjs': ['listed_001.txt']}
        p.put('listed_001.txt', 'before\n')
    p.put('squeal.config.json', json.dumps(cfg))
    p.cmd(['git', 'add', '-A']); p.cmd(['git', 'commit', '-qm', 'probe policy'])
    p.start()
    call(p, 'A', 'SessionStart'); call(p, 'B', 'SessionStart')
    for s in 'AB':
        x = packet(p, s, 'UserPromptSubmit')
        p.cmd(hook_args(p, 'user-prompt-submit'), input=json.dumps(x), timeout=15)
    baseline = p.cli('run', '--all', '--force', '--wait', '60000')
    if baseline['exit']: raise RuntimeError(baseline)


def wait_owed(p, session='A', timeout=90):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        s = p.snapshot(); x = owed(s, p.sessions[session])
        if x: return s
        time.sleep(.05)
    raise RuntimeError('stored failure did not become owed')


def wait_green(p, paths, timeout=90):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        s = p.snapshot(); known = {x['path']: x for x in s['known']}
        if all(known.get(path, {}).get('outcome') == 'pass' and
               known.get(path, {}).get('validity') == 'current' for path in paths):
            return s
        time.sleep(.05)
    raise RuntimeError('repair did not become current pass')


def raw_words(raw):
    text, decoded = text_of(raw)
    words=[]
    starts=list(re.finditer(r'^[ \t]*(FAIL|PASS)[ \t]+(?=\[|tests/|\d)', text, re.M))
    for i, match in enumerate(starts):
        block=text[match.start():starts[i+1].start() if i+1<len(starts) else len(text)]
        value=re.search(r'wrong value (-?\d+)', block)
        names=set(re.findall(r'^\s*(?:FAIL|PASS)\s+(?:\[[^]]+\]\s+)?(tests/test_\d{3}\.test\.mjs)\b', block, re.M))
        names.update(re.findall(r'(?m)^\s{2,}(?:\[[^]]+\]\s+)?(tests/test_\d{3}\.test\.mjs)\b', block))
        names=sorted(names)
        for path in names:
            words.append({'word':match.group(1).lower(),'path':path,
                          'value':int(value.group(1)) if value else None,
                          'unconfirmed':'not confirmed' in block.lower()})
    return words, text, decoded


def short_batch(p, label, active=False, session='A'):
    names = ['stop', 'stop-slow'] + (['waiter'] if HARNESS == 'claude-code' else []) if ARM == 'trio' else ['stop']
    pkt = json.dumps(packet(p, session, 'Stop', active))
    result = {'entries': {}, 'before': p.snapshot(), 'before_logs': logs(p), 'session': session}
    procs = {}; handles = {}; starts = {}
    for name in names:
        out = p.home / f'{label}-{name}.out'; err = p.home / f'{label}-{name}.err'
        handles[name] = (out.open('w'), err.open('w')); starts[name] = time.monotonic()
        proc = sp.Popen(list(map(str, hook_args(p, name))), cwd=p.root, env=p.env,
                        stdin=sp.PIPE, stdout=handles[name][0], stderr=handles[name][1], text=True)
        proc.stdin.write(pkt); proc.stdin.close(); p.children.append(proc); procs[name] = proc
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        for name, proc in procs.items():
            if name not in result['entries'] and proc.poll() is not None:
                out, err = handles[name]; raw = {'out': Path(out.name).read_text(), 'err': Path(err.name).read_text(),
                    'exit': proc.returncode, 'seconds': time.monotonic() - starts[name]}
                words, text, decoded = raw_words(raw)
                result['entries'][name] = {'raw': raw, 'words': words, 'text': text, 'decoded': decoded}
        if all(name in result['entries'] for name in names if name != 'waiter') and (
                'waiter' not in names or 'waiter' in result['entries']): break
        time.sleep(.01)
    for name, proc in procs.items():
        if name in result['entries']: continue
        proc.terminate(); proc.wait(timeout=5)
        out, err = handles[name]; raw = {'out': Path(out.name).read_text(), 'err': Path(err.name).read_text(),
            'exit': proc.returncode, 'seconds': time.monotonic() - starts[name], 'cancelled': True}
        words, text, decoded = raw_words(raw)
        result['entries'][name] = {'raw': raw, 'words': words, 'text': text, 'decoded': decoded}
    for out, err in handles.values(): out.close(); err.close()
    result['after'] = p.snapshot()
    result['new_logs'] = [line for name, text in logs(p).items()
                          for line in text[len(result['before_logs'].get(name, '')):].splitlines()]
    return result


def all_words(row):
    out = []
    for source in row.get('hooks', []):
        for name, entry in source['entries'].items():
            for w in entry['words']:
                out.append(dict(w, hook=name, phase=source['phase'], session=source.get('session', 'A')))
    return out


def settled_snapshot(p, timeout=60):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        snap = p.snapshot()
        if len(snap.get('keys', [])) >= len(p.names) and len(snap.get('known', [])) >= len(p.names) and all(x.get('pending') is None for x in snap.get('keys', [])) and all(x.get('ended_at') is not None for x in snap.get('runs', [])):
            return snap
        time.sleep(.1)
    return p.snapshot()


def target_case(version, n):
    p = Target(version, f'1059-{SCENARIO}-{n}')
    try:
        setup(p)
        p.source(1, 0); p.source(2, 0)
        gate = wait_owed(p); old = {x['path'] for x in owed(gate, p.sessions['A'])}
        edit_at = now()
        if SCENARIO in ('target', 'tool', 'prompt', 'block'):
            edit_at = now(); attempt = p.count(3) + 1; p.hold(3, attempt); p.source(3, 0); expected = old
            import threading; threading.Timer(.8, lambda: p.release(3, attempt)).start()
        elif SCENARIO == 'repair': edit_at = now(); p.source(1, 1); expected = old
        elif SCENARIO == 'change': edit_at = now(); p.source(1, 2); expected = old
        elif SCENARIO == 'delete': edit_at = now(); (p.root / p.path(1)).unlink(); expected = old
        elif SCENARIO == 'input': (p.root / 'listed_001.txt').write_text('after\n'); expected = old
        else: raise RuntimeError(SCENARIO)
        # The edit is this many milliseconds before all Stop programs start.
        time.sleep(int(os.environ.get('EDIT_OFFSET_MS', '300')) / 1000)
        first = short_batch(p, 'first', session='A') if SCENARIO not in ('tool','prompt') else {'entries': {}, 'before': p.snapshot(), 'session': 'A'}
        first_b = short_batch(p, 'first-b', session='B') if SCENARIO not in ('tool','prompt') else {'entries': {}, 'before': p.snapshot(), 'session': 'B'}
        second = short_batch(p, 'second', active=any(e['text'].strip() for e in first['entries'].values()), session='A') if SCENARIO not in ('tool','prompt') else {'entries': {}, 'before': p.snapshot(), 'session': 'A'}
        tool_event = TOOL_EVENT
        tool = call(p, 'A', tool_event) if SCENARIO in ('tool','target','repair','change','delete','input','block') else {'out':'','err':''}
        prompt = call(p, 'A', 'UserPromptSubmit') if SCENARIO in ('prompt','target','repair','change','delete','input','block') else {'out':'','err':''}
        tw, tt, td = raw_words(tool)
        pw, pt, pd = raw_words(prompt)
        row = {'scenario': SCENARIO, 'version': version, 'round': n, 'runner': RUNNER,
               'harness': HARNESS, 'binary_sha': p.binary_sha, 'expected': sorted(expected), 'gate': gate,
               'hooks': [{'phase': 'first', **first}, {'phase': 'first-session-B', **first_b}, {'phase': 'second', **second},
                         {'phase': 'tool', 'entries': {'tool': {'words': tw, 'text': tt,
                         'decoded': td, 'raw': tool}}}, {'phase': 'prompt', 'entries': {'prompt': {'words': pw, 'text': pt, 'decoded': pd, 'raw': prompt}}}],
               'tool_event': tool_event, 'tool': tool, 'prompt': prompt}
        # Stored verdict is captured before plain, as required by the review brief.
        row['stored_before_plain'] = settled_snapshot(p)
        row['run_end_times'] = [r.get('ended_at') for r in row['stored_before_plain'].get('runs', []) if r.get('ended_at') is not None]
        row['edit_at'] = edit_at
        row['hook_times'] = {phase: {name: {'begin': entry['raw'].get('begin'), 'end': entry['raw'].get('ended_at')}
                                     for name, entry in hook['entries'].items()}
                            for phase, hook in ((h['phase'], h) for h in row['hooks'][:3])}
        try: row['plain'] = p.plain()
        except Exception as exc: row['plain'] = {'expected': {}, 'error': repr(exc)}
        first_a = next(h for h in row['hooks'] if h['phase'] == 'first')
        row['first_a_by'] = {name: sorted({w['path'] for w in entry['words'] if w['word'] == 'fail'}) for name, entry in first_a['entries'].items()}
        words = all_words(row); row['words'] = words
        row['duplicates'] = sorted({f"{w.get('session')}:{w['word']}:{w['path']}" for w in words if sum(x.get('session') == w.get('session') and x['word'] == w['word'] and x['path'] == w['path'] for x in words) > 1})
        row['spoken_expected'] = sorted({w['path'] for w in words if w['word'] == 'fail' and w['path'] in expected})
        row['old_counting_after_edit'] = sorted({w['path'] for w in words if w['path'] == 'tests/test_001.test.mjs' and w['word'] == 'fail' and w.get('value') == 0}) if SCENARIO not in ('target','block') else []
        row['over_1_8'] = [e['raw']['seconds'] for h in row['hooks'][:3] for name,e in h['entries'].items() if name == 'stop' and e['raw']['seconds'] > 1.8]
        actual = {x['path']: x['outcome'] for x in row['stored_before_plain']['known'] if x['validity'] == 'current'}
        row['stored_plain_mismatch'] = {path: {'stored': actual.get(path), 'plain': outcome} for path, outcome in row['plain']['expected'].items() if actual.get(path) != outcome}
        row['timings'] = [e['raw']['seconds'] for h in row['hooks'][:2] for e in h['entries'].values()]
        return row
    except Exception:
        return {'scenario': SCENARIO, 'version': version, 'round': n, 'error': traceback.format_exc()}
    finally:
        p.close(f'1059-{SCENARIO}-{version}-{n}')


def busy_case(version, n, failing):
    p = Target(version, f'1059-busy-{failing}-{n}')
    try:
        setup(p)
        p.hold(1, 1)
        p.source(1, 0 if failing else 1)
        # Keep the engine occupied with a broad edit while the held file settles.
        for i in range(2, 52):
            p.source(i, 1)
        delays = (0.3, 0.7, 1.1)
        delay = delays[(n - 1) % len(delays)]
        started_ms = now()
        import threading
        threading.Timer(delay, lambda: p.release(1, 1)).start()
        result = short_batch(p, 'busy', session='A')
        ended_ms = now()
        snap = result.get('after', p.snapshot())
        path = 'tests/test_001.test.mjs'
        stored = next((x for x in snap.get('known', []) if x['path'] == path), None)
        all_words = [w for e in result['entries'].values() for w in e['words']]
        plain = p.plain()
        return {'scenario': 'busy-fail' if failing else 'busy-pass', 'version': version, 'round': n,
                'runner': RUNNER, 'harness': HARNESS, 'release_delay': delay,
                'stop_started_ms': started_ms, 'stop_ended_ms': ended_ms,
                'recorded_at': stored.get('observed_at') if stored else None,
                'recorded_before_stop_end': bool(stored and stored.get('observed_at') is not None and stored['observed_at'] <= ended_ms),
                'entries': result['entries'], 'words': all_words, 'plain_expected': plain.get('expected', {}),
                'text': '\n'.join(e['text'] for e in result['entries'].values()),
                'timings': {name: e['raw']['seconds'] for name, e in result['entries'].items()}}
    except Exception:
        return {'scenario': 'busy-fail' if failing else 'busy-pass', 'version': version, 'round': n, 'error': traceback.format_exc()}
    finally: p.close(f'1059-busy-{failing}-{version}-{n}')


def timing_case(version, n):
    p = Target(version, f'1059-timing-{n}')
    row = {'scenario': 'timing', 'version': version, 'round': n, 'runner': RUNNER,
           'harness': HARNESS, 'confirmed': [], 'clean': [],
           'confirmed_texts': [], 'clean_texts': [], 'untold_texts': [],
           'untold_not_confirmed': 0}
    try:
        setup(p); p.source(1, 0); p.source(2, 0); wait_owed(p)
        call(p, 'A', TOOL_EVENT)  # make the failure confirmed/told
        for _ in range(100):
            t = time.monotonic(); x = call(p, 'A', 'Stop'); row['confirmed'].append(time.monotonic() - t)
            row['confirmed_texts'].append(raw_words(x)[1])
        p.source(1, 1); p.source(2, 1); wait_green(p, ['tests/test_001.test.mjs', 'tests/test_002.test.mjs'])
        # Tell the recovery before starting another failure. Otherwise the
        # next FAIL is not owed to this session and the probe loses its loop.
        call(p, 'A', TOOL_EVENT)
        for _ in range(100):
            t = time.monotonic(); x = call(p, 'A', 'Stop'); row['clean'].append(time.monotonic() - t)
            row['clean_texts'].append(raw_words(x)[1])
        for _ in range(20):
            p.source(1, 0); wait_owed(p); time.sleep(5)
            x = call(p, 'A', 'Stop'); row['untold_texts'].append(raw_words(x)[1])
            row['untold_not_confirmed'] += 'not confirmed' in row['untold_texts'][-1].lower()
            p.source(1, 1); wait_green(p, ['tests/test_001.test.mjs'])
            call(p, 'A', TOOL_EVENT)
        return row
    except Exception:
        row['error'] = traceback.format_exc()
        return row
    finally: p.close(f'1059-timing-{version}-{n}')


def judge(rows):
    failures = []
    for r in rows:
        if r.get('error'): failures.append({'kind': 'probe-error', 'row': r['round'], 'error': r['error']}); continue
        if r['scenario'] in ('target','block','tool','prompt'):
            if r['scenario'] in ('tool','prompt'):
                first = set().union(*(set(w['path'] for w in e.get('words', [])) for h in r.get('hooks', []) if h['phase'] == r['scenario'] for e in h['entries'].values()))
            else:
                first = set().union(*(set(v) for v in r.get('first_a_by', {}).values()))
            if not set(r['expected']) <= first: failures.append({'kind': 'silent', 'version': r['version'], 'round': r['round'], 'expected': r['expected'], 'spoken_first_a': sorted(first)})
            if r['duplicates']: failures.append({'kind': 'duplicate', 'version': r['version'], 'round': r['round'], 'paths': r['duplicates']})
            if r.get('stored_plain_mismatch'): failures.append({'kind': 'stored/plain mismatch', 'version': r['version'], 'round': r['round'], 'paths': r['stored_plain_mismatch']})
        elif r['scenario'] in ('repair','change','delete','input'):
            if r.get('old_counting_after_edit'): failures.append({'kind': 'stale-counting', 'version': r['version'], 'round': r['round'], 'paths': r['old_counting_after_edit']})
        elif r['scenario'] == 'busy-fail':
            if r.get('recorded_before_stop_end') and not any(w.get('path') == 'tests/test_001.test.mjs' and w.get('word') == 'fail' for w in r.get('words', [])):
                failures.append({'kind': 'busy failure silent', 'version': r['version'], 'round': r['round'], 'delay': r.get('release_delay')})
            if any(w.get('path') == 'tests/test_001.test.mjs' and w.get('word') == 'fail' for w in r.get('words', [])) and r.get('plain_expected', {}).get('tests/test_001.test.mjs') != 'fail':
                failures.append({'kind': 'busy/plain mismatch', 'version': r['version'], 'round': r['round']})
        elif r['scenario'] == 'busy-pass':
            if any(w.get('word') == 'fail' for w in r.get('words', [])):
                failures.append({'kind': 'busy pass emitted fail', 'version': r['version'], 'round': r['round']})
        elif r['scenario'] == 'timing':
            if len(set(r.get('confirmed_texts', []))) > 1: failures.append({'kind': 'timing text changed', 'version': r['version'], 'round': r['round']})
        if r.get('over_1_8'): failures.append({'kind': 'budget', 'version': r['version'], 'round': r['round'], 'seconds': r['over_1_8']})
    return failures


def main():
    rows = []
    shard = int(os.environ.get('PROBE_SHARD') or '0'); start = shard * ROUNDS + 1
    for n in range(start, start + ROUNDS):
        order = VERSIONS[(n - start) % len(VERSIONS):] + VERSIONS[:(n - start) % len(VERSIONS)]
        for version in order:
            row = timing_case(version, n) if SCENARIO == 'timing' else busy_case(version, n, SCENARIO == 'busy-fail') if SCENARIO.startswith('busy-') else target_case(version, n)
            rows.append(row)
            with (OUT / 'rows.jsonl').open('a') as f: f.write(json.dumps(row) + '\n')
            print(json.dumps({'scenario': SCENARIO, 'version': version, 'round': n,
                              'error': row.get('error'), 'silent': bool(row.get('expected') and set(row['expected']) - set(row.get('spoken_expected', []))),
                              'duplicates': row.get('duplicates'), 'old_counting': row.get('old_counting_after_edit'), 'busy_elapsed': row.get('elapsed'),
                              'timing': {k: (statistics.median(row[k]), max(row[k])) for k in ('confirmed','clean') if k in row}}), flush=True)
    (OUT / 'judgement.json').write_text(json.dumps({'scenario': SCENARIO, 'rows': len(rows), 'failures': judge(rows)}, indent=2))
    if any(r.get('error') for r in rows): raise SystemExit(1)

if __name__ == '__main__': main()

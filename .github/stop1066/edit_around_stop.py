#!/usr/bin/env python3
"""A stored, untold failure and an unrelated edit racing the first Stop."""
import hashlib, json, os, re, subprocess as sp, threading, time
from pathlib import Path
from stop_cost import Project, PROGRAMS, KIND

OUT = Path(os.environ.get('GITHUB_WORKSPACE', '.')) / 'evidence'
OUT.mkdir(exist_ok=True)
OFFSET = int(os.environ.get('EDIT_OFFSET_MS', '0'))
ROUNDS = int(os.environ.get('ROUNDS', '1'))
ALONE = os.environ.get('STOP_ALONE') == '1'
EXPECTED = {'tests/t0000.test.mjs'} if ALONE else {'tests/t0000.test.mjs', 'tests/t0001.test.mjs'}

def ms():
    return time.time_ns() // 1_000_000

def messages(text):
    try:
        value = json.loads(text)
        text = value.get('hookSpecificOutput', {}).get('additionalContext', text)
    except (ValueError, TypeError):
        pass
    blocks = list(re.finditer(r'^[ \t]*(FAIL|PASS)[ \t]+(?=\[|tests/|\d)', text, re.M))
    result = []
    for i, match in enumerate(blocks):
        block = text[match.start():blocks[i+1].start() if i+1 < len(blocks) else len(text)]
        paths = re.findall(r'(?m)^\s*(?:FAIL\s+|PASS\s+)?(?:\[[^]]+\]\s+)?(tests/t\d{4}\.test\.mjs)\b', block)
        value = re.search(r'wrong value (-?\d+)', block)
        result.extend({'path': path, 'word': match.group(1).lower(),
                       'value': int(value.group(1)) if value else None,
                       'unconfirmed': 'not confirmed' in block.lower()} for path in sorted(set(paths)))
    return result

def known(p):
    return [dict(zip(('path','outcome','validity'), r)) for r in p.sql(
        "select c.test_path,k.outcome,k.validity from known_states k join checks c on c.id=k.check_id where c.kind='test'")]

def ready(p, timeout=60):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        failures = {r['path'] for r in known(p) if r['outcome'] == 'fail' and r['validity'] == 'current'}
        if EXPECTED <= failures:
            return known(p)
        time.sleep(.02)
    raise RuntimeError('the two failures did not become current')

def sleep_until(target):
    while (left := target - time.monotonic()) > 0:
        time.sleep(min(left, .001))

def batch(p, row):
    packet = p.packet('Stop')
    procs, handles = {}, {}
    target = time.monotonic() + .1
    fact = {}
    def edit():
        sleep_until(target + OFFSET / 1000)
        fact['begin'] = ms()
        p.source(2, 2)
        fact['end'] = ms()
    writer = threading.Thread(target=edit)
    if not ALONE: writer.start()
    try:
        names = ('stop',) if ALONE else ('stop', 'stop-slow', 'waiter')
        if ALONE:
            fact['begin'] = ms(); p.source(2, 2); fact['end'] = ms()
        for entry in names:
            if entry == 'stop' and not ALONE: sleep_until(target)
            out = p.home / f'{entry}.out'; err = p.home / f'{entry}.err'
            handles[entry] = (out.open('w'), err.open('w'))
            begin = ms()
            proc = sp.Popen(p.args(entry), cwd=p.root, env=p.env, stdin=sp.PIPE,
                            stdout=handles[entry][0], stderr=handles[entry][1], text=True)
            proc.stdin.write(packet); proc.stdin.close()
            procs[entry] = (proc, out, err, begin)
        if not ALONE: writer.join()
        results = {}
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            for entry, (proc, out, err, begin) in procs.items():
                if entry not in results and proc.poll() is not None:
                    results[entry] = {'begin': begin, 'end': ms(), 'exit': proc.returncode,
                                      'out': out.read_text(), 'err': err.read_text()}
            if len(results) == len(procs): break
            time.sleep(.005)
        for entry, (proc, out, err, begin) in procs.items():
            if entry in results: continue
            proc.terminate(); proc.wait(5)
            results[entry] = {'begin': begin, 'end': ms(), 'exit': proc.returncode,
                              'out': out.read_text(), 'err': err.read_text(), 'cancelled': True}
        for result in results.values():
            result['words'] = messages(result['out']) + messages(result['err'])
        row['entries'] = results
        row['edit'] = fact
        row['actual_offset_ms'] = fact['begin'] - results['stop']['begin']
    finally:
        if not ALONE: writer.join()
        for proc, *_ in procs.values():
            if proc.poll() is None: proc.terminate(); proc.wait(5)
        for out, err in handles.values(): out.close(); err.close()

def one(name, program, round_no):
    p = Project(name, program)
    row = {'version': name, 'runner': KIND, 'round': round_no, 'offset_ms': OFFSET,
           'binary_sha': hashlib.sha256((Path(program) / 'cli/squeal.mjs' if program.endswith('dist') else Path(program)).read_bytes()).hexdigest()}
    try:
        if p.cli('start').returncode: raise RuntimeError('start failed')
        p.hook('SessionStart'); p.hook('UserPromptSubmit')
        initial = p.cli('run', '--all', '--force', '--wait', '60000')
        if initial.returncode: raise RuntimeError(initial.stdout + initial.stderr)
        p.source(0, 0)
        if not ALONE: p.source(1, 0)
        row['before'] = ready(p)
        time.sleep(1.5)
        row['recorded'] = p.sql("select c.test_path,r.recorded_at from results r join checks c on c.id=r.check_id where c.test_path in ('tests/t0000.test.mjs','tests/t0001.test.mjs') and r.outcome='fail'")
        batch(p, row)
        said = {w['path'] for r in row['entries'].values() for w in r['words'] if w['word'] == 'fail' and w['value'] == 0}
        row['untold'] = sorted(EXPECTED - said)
        row['counts'] = bool(row['recorded']) and max(r[1] for r in row['recorded']) < row['entries']['stop']['begin']
        row['after'] = known(p)
    except Exception as exc:
        row['error'] = repr(exc)
    finally:
        p.close()
    return row

def main():
    rows = []
    with (OUT / 'edit-around-stop.jsonl').open('a') as f:
        for n in range(1, ROUNDS + 1):
            for name, program in PROGRAMS:
                row = one(name, program, n); rows.append(row)
                f.write(json.dumps(row) + '\n'); f.flush()
                print('ROW', json.dumps({k:v for k,v in row.items() if k not in ('entries','before','after')}), flush=True)
    for name, _ in PROGRAMS:
        mine = [r for r in rows if r['version'] == name]
        print('SUM', name, 'rows', len(mine), 'errors', sum('error' in r for r in mine),
              'count', sum(bool(r.get('counts')) for r in mine), 'lost', sum(bool(r.get('untold')) for r in mine), flush=True)
    if any('error' in row for row in rows): raise SystemExit(1)

if __name__ == '__main__': main()

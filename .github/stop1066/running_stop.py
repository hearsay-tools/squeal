#!/usr/bin/env python3
"""A Stop while an edit to a shared file has 500 tests running; the failure of a held one arrives after the Stop."""
import hashlib, json, os, re, subprocess as sp, threading, time
from pathlib import Path
from stop_cost import Project, PROGRAMS, KIND, FILES

HARNESS = os.environ.get('HARNESS', 'claude-code')
DELAY = float(os.environ.get('FAILURE_DELAY', '0.5'))
ROUNDS = int(os.environ.get('ROUNDS', '1'))
OUT = Path(os.environ.get('GITHUB_WORKSPACE', '.')) / 'evidence'
OUT.mkdir(exist_ok=True)

def rendered(value):
    if isinstance(value, str): return value
    if isinstance(value, dict):
        return '\n'.join(rendered(v) for k,v in value.items() if k in ('hookSpecificOutput','additionalContext','reason','systemMessage'))
    if isinstance(value, list): return '\n'.join(rendered(v) for v in value)
    return ''

def words(text):
    try:
        payload = json.loads(text)
        text = rendered(payload)
    except (ValueError, TypeError):
        pass
    found = []
    for m in re.finditer(r'^\s*(FAIL|PASS)\s+(?:\[[^]]+\]\s+)?(tests/t\d{4}\.test\.mjs)\b', text, re.M):
        block = text[m.start():]
        value = re.search(r'wrong value (-?\d+)', block)
        found.append({'word': m.group(1).lower(), 'path': m.group(2), 'value': int(value.group(1)) if value else None})
    return found

def wait_current(p, path, outcome, timeout=180):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        rows = p.sql("select k.outcome from known_states k join checks c on c.id=k.check_id where c.test_path='" + path + "' and k.validity='current'")
        if rows and rows[0][0] == outcome:
            return time.time_ns() // 1_000_000
        time.sleep(.1)
    raise RuntimeError(f'{path} did not become {outcome}')

def run_hook(p, entry, event):
    return sp.run(p.args(entry), cwd=p.root, env=p.env, input=p.packet(event), capture_output=True, text=True, timeout=60)

def busy(p):
    """Test files that run and that wait, by the version's own status: the beta keeps runs in memory."""
    try: x = json.loads(p.cli('status', '--json').stdout).get('testFilesByPhase') or {}
    except ValueError: return 0, 0
    return x.get('running') or 0, (x.get('queued') or 0) + (x.get('running') or 0)

def recorded(p, since):
    """When the store took the failure of t0000 in, by its own clock."""
    rows = p.sql("select min(r.recorded_at) from results r join checks c on c.id=r.check_id where c.kind='test' "
                 f"and c.test_path='tests/t0000.test.mjs' and r.outcome='fail' and r.recorded_at>={since}")
    return rows[0][0] if rows else None

def reader(q, into):
    def go():
        into['out'], into['err'] = q.stdout.read(), q.stderr.read(); into['at'] = ms()
    t = threading.Thread(target=go, daemon=True); t.start(); return t

def ms():
    return time.time_ns() // 1_000_000

def one(name, program, round_no):
    os.environ['RUNNING_STOP'] = '1'
    p = Project(name, program)
    row = {'version': name, 'round': round_no, 'files': FILES, 'runner': KIND, 'harness': HARNESS, 'failure_delay': DELAY,
           'binary_sha': hashlib.sha256((Path(program) / 'cli/squeal.mjs' if program.endswith('dist') else Path(program)).read_bytes()).hexdigest()}
    procs = {}
    try:
        if p.cli('start').returncode != 0: raise RuntimeError('start failed')
        p.hook('SessionStart'); p.hook('UserPromptSubmit')
        # Everything has passed once, so that a failure is news.
        first = p.cli('run', '--all', '--force', '--wait', '300000'); row['first_exit'] = first.returncode
        wait_current(p, 'tests/t0000.test.mjs', 'pass', 60)
        p.hold(0, 1); began = ms(); p.source(0, 0)
        p.put('src/shared.mjs', 'export const shared=2;\n') # an edit that reaches every test, as an agent makes it
        row['tool_text'] = p.hook('PostToolUse' if HARNESS == 'codex' else 'PostToolBatch')[1]
        end = time.monotonic() + 20
        while time.monotonic() < end and busy(p)[1] < 20: time.sleep(.01)
        row['running_at_stop'], row['files_at_stop'] = busy(p)
        names = ['stop-slow'] + (['waiter'] if HARNESS == 'claude-code' else []) + ['stop']
        texts = {}; readers = {}; row['stop_started_at'] = ms()
        for entry in names:
            q = procs[entry] = sp.Popen(p.args(entry), cwd=p.root, env=p.env, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE, text=True)
            q.stdin.write(p.packet('Stop')); q.stdin.close(); texts[entry] = {}; readers[entry] = reader(q, texts[entry])
        time.sleep(max(0, DELAY - (ms() - row['stop_started_at']) / 1000))
        p.release(0, 1); row['release_at'] = ms()
        readers['stop'].join(30); row['stop_ms'] = texts['stop'].get('at', ms()) - row['stop_started_at']
        end = time.monotonic() + 60; row['recorded_at'] = None
        while time.monotonic() < end and not row['recorded_at']:
            row['recorded_at'] = recorded(p, began)
            if not row['recorded_at']: time.sleep(.02)
        if HARNESS == 'claude-code':
            readers['waiter'].join(30); row['waiter_ended'] = not readers['waiter'].is_alive()
        else:
            # The next tool calls of the agent, one every half second.
            for n in range(20):
                text = p.hook('PostToolUse')[1]; texts[f'tool-{n}'] = {'out': text, 'err': '', 'at': ms()}
                if told(texts[f'tool-{n}']): break
                time.sleep(.5)
        row['texts'] = {k: v for k, v in texts.items() if v}
        row['told_by'] = sorted((k for k, v in texts.items() if told(v)), key=lambda k: texts[k]['at'])
        row['told'] = bool(row['told_by'])
        if row['told'] and row['recorded_at']: row['told_after_ms'] = texts[row['told_by'][0]]['at'] - row['recorded_at']
        row['early'] = bool(row['recorded_at']) and row['stop_started_at'] + row['stop_ms'] < row['recorded_at']
        row['counts'] = row['files_at_stop'] >= 20 and row['early']
    except Exception as e:
        row['error'] = repr(e)
    finally:
        for q in procs.values():
            if q.poll() is None: q.terminate(); q.wait(10)
        p.close()
    return row

def told(v):
    return any(w['path'] == 'tests/t0000.test.mjs' and w['word'] == 'fail' and w['value'] == 0 for w in words(v.get('out', '')) + words(v.get('err', '')))

def main():
    rows = []
    with (OUT / 'running-stop.jsonl').open('a') as f:
        for n in range(1, ROUNDS + 1):
            for name, program in PROGRAMS:
                row = one(name, program, n); rows.append(row); f.write(json.dumps(row) + '\n'); f.flush()
                print('ROW', json.dumps({k: v for k, v in row.items() if k != 'texts'}), flush=True)
    for name, _ in PROGRAMS:
        mine = [r for r in rows if r['version'] == name]; good = [r for r in mine if r.get('counts')]
        late = sorted(r['told_after_ms'] for r in good if 'told_after_ms' in r); stop = sorted(r['stop_ms'] for r in mine if 'stop_ms' in r)
        print(f"SUM {KIND} {HARNESS} {DELAY} {name}: rows {len(mine)} errors {sum('error' in r for r in mine)} count {len(good)} untold {sum(not r['told'] for r in good)} told after ms {late} stop ms {stop}", flush=True)
    raise SystemExit(any('error' in r for r in rows))

if __name__ == '__main__': main()

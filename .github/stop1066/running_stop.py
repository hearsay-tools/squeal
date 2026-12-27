#!/usr/bin/env python3
"""Stop beside a forced full pass, with a failure arriving after Stop starts."""
import hashlib, json, os, re, subprocess as sp, threading, time
from pathlib import Path
from stop_cost import Project, PROGRAMS, KIND, FILES

HARNESS = os.environ.get('HARNESS', 'claude-code')
DELAY = float(os.environ.get('FAILURE_DELAY', '0.5'))
ROUNDS = int(os.environ.get('ROUNDS', '1'))
OUT = Path(os.environ.get('GITHUB_WORKSPACE', '.')) / 'evidence'
OUT.mkdir(exist_ok=True)

def words(text):
    found = []
    for m in re.finditer(r'^\s*(FAIL|PASS)\s+(?:\[[^]]+\]\s+)?(tests/t\d{4}\.test\.mjs)\b', text, re.M):
        found.append({'word': m.group(1).lower(), 'path': m.group(2)})
    return found

def wait_current(p, path, outcome, timeout=180):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        try:
            rows = p.sql("select k.outcome from known_states k join checks c on c.id=k.check_id where c.test_path=? and k.validity='current'", (path,))
            if rows and rows[0][0] == outcome:
                return True
        except Exception:
            pass
        time.sleep(.1)
    return False

def run_hook(p, entry, event):
    return sp.run(p.args(entry), cwd=p.root, env=p.env, input=p.packet(event), capture_output=True, text=True, timeout=60)

def one(name, program, round_no):
    os.environ['RUNNING_STOP'] = '1'
    p = Project(name, program)
    row = {'version': name, 'round': round_no, 'files': FILES, 'harness': HARNESS, 'failure_delay': DELAY,
           'binary_sha': hashlib.sha256((Path(program) / 'cli/squeal.mjs' if program.endswith('dist') else Path(program)).read_bytes()).hexdigest()}
    children = []
    try:
        if p.cli('start').returncode != 0:
            raise RuntimeError('start failed')
        # Warm the fixture so the background pass is the only run observed by Stop.
        p.hold(0, 1)
        full = sp.Popen(p.cli_args('run', '--all', '--force'), cwd=p.root, env=p.env,
                        stdout=(p.home / 'full-pass.log').open('w'), stderr=sp.STDOUT, text=True)
        started = time.time_ns() // 1_000_000
        children = []
        for entry in ('stop-slow', 'waiter') if HARNESS == 'claude-code' else ('stop-slow',):
            q = sp.Popen(p.args(entry), cwd=p.root, env=p.env, stdin=sp.PIPE,
                         stdout=sp.PIPE, stderr=sp.PIPE, text=True)
            q.stdin.write(p.packet('Stop')); q.stdin.close(); q.stdin = None; children.append((entry, q))
        primary = sp.Popen(p.args('stop'), cwd=p.root, env=p.env, stdin=sp.PIPE,
                           stdout=sp.PIPE, stderr=sp.PIPE, text=True)
        primary.stdin.write(p.packet('Stop')); primary.stdin.close(); primary.stdin = None
        timer = threading.Timer(DELAY, lambda: p.source(0, 0)); timer.start()
        out, err = primary.communicate(timeout=90)
        row['stop'] = {'out': out, 'err': err, 'returncode': primary.returncode, 'elapsed_ms': (time.time_ns() // 1_000_000) - started}
        timer.join(5)
        p.release(0, 1)
        # The delayed edit is a real tool boundary; this schedules its affected check
        # if the forced pass reached the file before the edit landed.
        follow_event = 'PostToolUse' if HARNESS == 'codex' else 'PostToolBatch'
        p.hook(follow_event)
        full.wait(timeout=900)
        row['full_exit'] = full.returncode
        row['stored_fail'] = wait_current(p, 'tests/t0000.test.mjs', 'fail')
        follow = 'waiter' if HARNESS == 'claude-code' else 'post-tool-use'
        if HARNESS == 'claude-code':
            q = next((q for entry, q in children if entry == 'waiter'), None)
            if q is not None:
                qo, qe = q.communicate(timeout=90); row['follow'] = {'entry': follow, 'out': qo, 'err': qe, 'returncode': q.returncode}
        else:
            q = run_hook(p, 'post-tool-use', 'PostToolUse')
            row['follow'] = {'entry': follow, 'out': q.stdout, 'err': q.stderr, 'returncode': q.returncode}
        row['words_stop'] = words(row['stop']['out']); row['words_follow'] = words(row['follow']['out'])
        row['told'] = any(w['path'] == 'tests/t0000.test.mjs' for w in row['words_stop'] + row['words_follow'])
        row['ok'] = row['stored_fail'] and row['told']
    finally:
        for entry, q in children:
            if q.poll() is None: q.terminate(); q.wait(10)
        p.close()
    return row

def main():
    rows = [one(name, program, n) for n in range(1, ROUNDS + 1) for name, program in PROGRAMS]
    with (OUT / 'running-stop.jsonl').open('a') as f:
        for row in rows:
            f.write(json.dumps(row) + '\n'); print(json.dumps(row), flush=True)
    if not all(row.get('ok') for row in rows): raise SystemExit(1)

if __name__ == '__main__': main()

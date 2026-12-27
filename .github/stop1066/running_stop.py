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
    try:
        payload = json.loads(text)
        text = payload.get('hookSpecificOutput', {}).get('additionalContext', text)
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

def one(name, program, round_no):
    os.environ['RUNNING_STOP'] = '1'
    p = Project(name, program)
    row = {'version': name, 'round': round_no, 'files': FILES, 'harness': HARNESS, 'failure_delay': DELAY,
           'binary_sha': hashlib.sha256((Path(program) / 'cli/squeal.mjs' if program.endswith('dist') else Path(program)).read_bytes()).hexdigest()}
    children = []
    try:
        if p.cli('start').returncode != 0:
            raise RuntimeError('start failed')
        p.hook('SessionStart')
        p.hook('UserPromptSubmit')
        p.hold(0, 1)
        p.source(0, 0)
        tool_event = 'PostToolUse' if HARNESS == 'codex' else 'PostToolBatch'
        p.hook(tool_event)
        full = sp.Popen(p.cli_args('run', '--all', '--force'), cwd=p.root, env=p.env,
                        stdout=(p.home / 'full-pass.log').open('w'), stderr=sp.STDOUT, text=True)
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline and not p.sql("select 1 from runs where ended_at is null or end_state in ('queued','running')"):
            time.sleep(.02)
        started = time.time_ns() // 1_000_000
        row['stop_started_at'] = started
        row['running_at_stop'] = p.sql("select count(*) from runs where ended_at is null or end_state in ('queued','running')")[0][0]
        children = []
        for entry in ('stop-slow', 'waiter') if HARNESS == 'claude-code' else ('stop-slow',):
            q = sp.Popen(p.args(entry), cwd=p.root, env=p.env, stdin=sp.PIPE,
                         stdout=sp.PIPE, stderr=sp.PIPE, text=True)
            q.stdin.write(p.packet('Stop')); q.stdin.close(); q.stdin = None; children.append((entry, q))
        primary = sp.Popen(p.args('stop'), cwd=p.root, env=p.env, stdin=sp.PIPE,
                           stdout=sp.PIPE, stderr=sp.PIPE, text=True)
        primary.stdin.write(p.packet('Stop')); primary.stdin.close(); primary.stdin = None
        released = {}
        def release():
            p.release(0, 1); released['at'] = time.time_ns() // 1_000_000
        timer = threading.Timer(DELAY, release); timer.start()
        out, err = primary.communicate(timeout=90)
        row['stop'] = {'out': out, 'err': err, 'returncode': primary.returncode}
        row['stop_ended_at'] = time.time_ns() // 1_000_000
        timer.join(5)
        full.wait(timeout=900)
        row['full_exit'] = full.returncode
        row['release_at'] = released.get('at')
        row['recorded_at'] = wait_current(p, 'tests/t0000.test.mjs', 'fail', timeout=30)
        follow = 'waiter' if HARNESS == 'claude-code' else 'post-tool-use'
        if HARNESS == 'claude-code':
            q = next((q for entry, q in children if entry == 'waiter'), None)
            if q is not None:
                try:
                    qo, qe = q.communicate(timeout=30)
                except sp.TimeoutExpired:
                    q.terminate(); qo, qe = q.communicate(timeout=10)
                row['follow'] = {'entry': follow, 'out': qo, 'err': qe, 'returncode': q.returncode}
        else:
            q = run_hook(p, 'post-tool-use', 'PostToolUse')
            row['follow'] = {'entry': follow, 'out': q.stdout, 'err': q.stderr, 'returncode': q.returncode}
        row['message_at'] = time.time_ns() // 1_000_000
        row['words_stop'] = words(row['stop']['out'] + row['stop'].get('err', ''))
        row['words_follow'] = words(row['follow']['out'] + row['follow'].get('err', ''))
        row['told'] = any(w['path'] == 'tests/t0000.test.mjs' and w.get('value') == 0 for w in row['words_stop'] + row['words_follow'])
        row['early'] = row['stop_ended_at'] < row['recorded_at']
        row['ok'] = row['told'] and row['recorded_at'] and row['running_at_stop'] > 0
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

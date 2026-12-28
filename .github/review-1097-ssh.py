#!/usr/bin/python3
"""Local-only SSH substitute. Every child has an isolated HOME and process group."""
import json, os, pathlib, signal, subprocess, sys, threading, time
home = pathlib.Path(os.environ['HOME'])
command = sys.argv[-1]
def record(name, value):
    with (home / name).open('a') as f:
        f.write(json.dumps({'at': time.time(), 'pid': os.getpid(), 'value': value}) + '\n')
record('ssh.jsonl', command)
(home / 'ssh-entered').touch()
while not (home / 'go').exists():
    time.sleep(.02)
if (home / 'refuse').exists():
    print('ssh: connect to host private-fixture.example port 22: Connection refused', file=sys.stderr)
    sys.exit(255)
there = home / 'there'
there.mkdir(exist_ok=True)
env = dict(os.environ, HOME=str(there))
if ' runner-host ' not in command:
    os.chdir(there)
    os.execvpe('sh', ['sh', '-c', command], env)
child = subprocess.Popen(['sh', '-c', command], env=env, cwd=there, stdin=subprocess.PIPE, stdout=subprocess.PIPE, start_new_session=True)
methods = {}
phase = (home / 'phase').read_text() if (home / 'phase').exists() else ''
def lose(marker):
    record('loss.jsonl', marker)
    (home / 'refuse').touch()
    (home / ('hit-' + marker)).touch()
    try:
        os.killpg(child.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    os._exit(255)
def incoming():
    for line in sys.stdin.buffer:
        try:
            msg = json.loads(line.split(b' ',1)[1] if line.startswith(b'\x01squeal-runner-host ') else line)
            method = msg.get('m', '')
            methods[msg.get('id', msg.get('i'))] = method
        except Exception:
            method = ''
        record('wire-in.jsonl', line.decode(errors='replace'))
        if method == 'testFiles':
            (home / 'listing-entered').touch()
            while (home / 'hold-list').exists():
                time.sleep(.02)
        if method == 'run':
            (home / 'run-entered').touch()
            if phase == 'during-run' and not (home / 'loss.jsonl').exists():
                # Forward the run, then let its test begin before losing its machine.
                child.stdin.write(line)
                child.stdin.flush()
                until = time.monotonic() + 2
                while not (home / 'there/executions').exists() and time.monotonic() < until:
                    time.sleep(.01)
                lose('during-run')
        try:
            child.stdin.write(line)
            child.stdin.flush()
        except BrokenPipeError:
            break
threading.Thread(target=incoming, daemon=True).start()
for line in child.stdout:
    record('wire-out.jsonl', line.decode(errors='replace'))
    try:
        msg = json.loads(line.split(b' ',1)[1] if line.startswith(b'\x01squeal-runner-host ') else line)
        method = methods.get(msg.get('id', msg.get('i')), '')
    except Exception:
        method = ''
    if method == 'testFiles' and phase == 'during-listing' and not (home / 'loss.jsonl').exists():
        lose('during-listing')
    if method == 'start':
        (home / 'start-answer').touch()
        if phase == 'at-bind' and not (home / 'loss.jsonl').exists():
            lose('at-bind')
    sys.stdout.buffer.write(line)
    sys.stdout.buffer.flush()
sys.exit(child.wait())

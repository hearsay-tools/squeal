"""Exercise the CLI and the isolated library entry with the same child."""
import os
import signal
import subprocess
import sys
from pathlib import Path

child = r"""
import os, signal, time
def caught(sig, frame):
    os.write(1, f'caught {sig}\n'.encode())
    os._exit(37)
for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
    signal.signal(sig, caught)
assert os.read(0, 1) == b'x'
tracking = int('SQUEAL_CI_RECORD' in os.environ)
os.write(1, f'ready {tracking}\n'.encode())
time.sleep(2)
print('timeout')
"""
subprocess.run(['git', 'init', '-q'], check=True)
failures = []
for tracking in (0, 1):
    if tracking:
        Path('squeal.config.json').write_text(
            '{"nodeTest":[{"name":"js","include":["**/*.test.mjs"]}]}')
    for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        command = sys.argv[1:]
        env = os.environ.copy()
        if command[-1] == 'record':
            command.extend(['--', 'python3', '-c', child])
        else:
            env['SQUEAL_TEST_FORWARD_SCRIPT'] = child
        with subprocess.Popen(command, start_new_session=True, env=env,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              text=True) as wrapper:
            wrapper.stdin.write('x')
            wrapper.stdin.flush()
            # libtest emits its own banner before the child's output.
            for line in wrapper.stdout:
                if line.startswith('ready '):
                    assert line.strip() == f'ready {tracking}', line
                    os.kill(wrapper.pid, sig)
                    break
            out, err = wrapper.communicate(timeout=15)
            if wrapper.returncode != 37 or out.strip() != f'caught {int(sig)}':
                failures.append((tracking, sig, wrapper.returncode, out, err))
assert not failures, failures

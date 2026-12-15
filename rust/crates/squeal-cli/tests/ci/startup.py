"""A native child can be ready before spawn returns to the wrapper."""
import os
import signal
import subprocess
import sys

source = r"""
#include <signal.h>
#include <time.h>
#include <unistd.h>
static void caught(int s) { _exit(37); }
int main(void) {
    signal(SIGTERM, caught); signal(SIGINT, caught); signal(SIGHUP, caught);
    if (write(1, "ready\n", 6) != 6) return 2;
    struct timespec t, u;
    clock_gettime(CLOCK_MONOTONIC, &t);
    do { clock_gettime(CLOCK_MONOTONIC, &u); }
    while ((u.tv_sec-t.tv_sec)*1e9 + u.tv_nsec-t.tv_nsec < 1500000);
    usleep(90000);
    return 43;
}
"""
cc = ['cc', '-O2', '-x', 'c', '-', '-o', 'child']
pin = None
if sys.platform == 'linux':
    cpus = sorted(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpus[-1]})

    # Do not let the wrapper preempt its still-runnable child on exec.
    def pin():
        os.sched_setaffinity(0, {cpus[0]})
        os.sched_setscheduler(0, os.SCHED_BATCH, os.sched_param(0))

    cc.append('-static')
subprocess.run(cc, input=source, text=True, check=True)
failures = []
for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
    for _ in range(5):
        with subprocess.Popen([sys.argv[1], 'ci', 'record', '--', './child'],
                              preexec_fn=pin, start_new_session=True,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as wrapper:
            assert wrapper.stdout.readline() == b'ready\n'
            os.kill(wrapper.pid, sig)
            out, err = wrapper.communicate(timeout=10)
            if wrapper.returncode != 37:
                failures.append((sig, wrapper.returncode, out, err))
assert not failures, failures

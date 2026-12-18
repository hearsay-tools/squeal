"""A native child can be ready before spawn returns to the wrapper."""
import os
import select
import signal
import subprocess
import sys

# record::signal::tests::pending_handoff forces the wrapper's Pending slot.
# Here gate delivery in the child: the exact signal must be pending before
# unmasking. Neither readiness nor forwarding depends on a scheduling delay.
source = r"""
#include <signal.h>
#include <stdlib.h>
#include <unistd.h>
static void caught(int s) { _exit(37); }
static void fuse(int s) { _exit(43); }
int main(int argc, char **argv) {
    int expected = atoi(argv[1]);
    sigset_t blocked, pending;
    sigemptyset(&blocked);
    sigaddset(&blocked, SIGTERM);
    sigaddset(&blocked, SIGINT);
    sigaddset(&blocked, SIGHUP);
    if (sigprocmask(SIG_SETMASK, &blocked, NULL)) return 2;
    signal(SIGTERM, caught); signal(SIGINT, caught); signal(SIGHUP, caught);
    signal(SIGALRM, fuse);
    alarm(3);
    if (write(1, "ready\n", 6) != 6) return 2;
    for (;;) {
        if (sigpending(&pending)) return 2;
        if (sigismember(&pending, SIGTERM) || sigismember(&pending, SIGINT) ||
            sigismember(&pending, SIGHUP)) break;
        usleep(1000);
    }
    if (!expected || sigismember(&pending, expected) != 1) return 3;
    if (sigprocmask(SIG_UNBLOCK, &blocked, NULL)) return 2;
    return 4; // The pending handler must have run.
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


def check(sig):
    with subprocess.Popen([sys.argv[1], 'ci', 'record', '--', './child', str(int(sig))],
                          preexec_fn=pin, start_new_session=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as wrapper:
        try:
            assert select.select([wrapper.stdout], [], [], 10)[0], 'no child readiness'
            assert wrapper.stdout.readline() == b'ready\n'
            if sig:
                os.kill(wrapper.pid, sig)
            out, err = wrapper.communicate(timeout=10)
        finally:
            if wrapper.poll() is None:
                os.killpg(wrapper.pid, signal.SIGKILL)
        expected = 37 if sig else 43
        assert wrapper.returncode == expected, (sig, expected, wrapper.returncode, out, err)


if sys.argv[2] == 'no-signal':
    check(0)
else:
    for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        for _ in range(5):
            check(sig)

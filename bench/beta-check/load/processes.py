"""Every process start and its processor time, from the kernel (bpftrace), split into the daemon, its children, the
commands of the sessions, and what ran on the other machine."""
import collections, os, re, subprocess as sp, time
from pathlib import Path

TRACE = '''
tracepoint:sched:sched_process_fork { printf("F %llu %d %d\\n", nsecs, pid, args.child_pid); }
tracepoint:syscalls:sys_enter_execve { printf("X %llu %d ", nsecs, pid); join(args.argv, " "); }
tracepoint:sched:sched_process_exec { printf("E %llu %d\\n", nsecs, pid); }
tracepoint:sched:sched_process_exit { printf("Q %llu %d %llu\\n", nsecs, pid, curtask->se.sum_exec_runtime); }
'''
DAEMON = re.compile(r' (?:daemon|store|--serve-live(?:-inherited)?)(?: |$)')


class Trace:
    def __init__(self, out):
        self.path, self.errors = out / 'processes.txt', out / 'bpftrace.txt'
        script = out / 'trace.bt'
        script.write_text(TRACE)
        self.child = sp.Popen(['sudo', '-n', 'env', 'BPFTRACE_PERF_RB_PAGES=2048', 'BPFTRACE_STRLEN=200', 'bpftrace', '-q',
                               '-B', 'line', '-o', str(self.path), str(script)], stderr=open(self.errors, 'w'), stdout=sp.DEVNULL)
        for _ in range(300):                    # ready once it sees a process of ours
            sp.run(['/bin/true'])
            if self.path.exists() and '/bin/true' in self.path.read_text(errors='replace'):
                return
            if self.child.poll() is not None:
                break
            time.sleep(.1)
        raise RuntimeError('bpftrace did not start: ' + self.errors.read_text()[-800:])

    def stop(self):
        sp.run(['sudo', '-n', 'pkill', '-INT', '-x', 'bpftrace'])
        self.child.wait(30)
        lost = re.search(r'[Ll]ost \d+ events', self.errors.read_text())
        if lost:
            raise RuntimeError('bpftrace: ' + lost[0])


def live():
    """pid -> processor nanoseconds of its living threads."""
    out = {}
    for d in os.scandir('/proc'):
        if d.name.isdigit():
            try:
                out[int(d.name)] = sum(int(Path(t.path, 'schedstat').read_text().split()[0]) for t in os.scandir(d.path + '/task'))
            except (OSError, IndexError):
                pass
    return out


def command(argv):
    """`git status`, `node oxlint`, `sh`: what ran, without its arguments."""
    words = argv.split()
    if not words:
        return '?'
    name = os.path.basename(words[0])
    rest = iter(words[1:])
    for w in rest:
        if w in ('-c', '-C') and name == 'git':
            next(rest, None)
        elif not w.startswith('-') and (name == 'git' or name.startswith('node')):
            return f'{name} {os.path.basename(w)}'
        elif name not in ('git', 'node'):
            break
    return name


def read(path, base):
    """All starts as (time, kind, command, pid), all thread ends as (time, pid, ns), and the kind of each pid by time."""
    parent, kind, argv, starts, ends, kinds = {}, {}, {}, [], [], collections.defaultdict(list)
    last = None
    for line in path.read_text(errors='replace').splitlines():
        x = line.split(' ', 3)
        if x[0] == 'F' and len(x) == 4:
            at, up, pid = int(x[1]), int(x[2]), int(x[3])
            parent[pid] = up
            if up in kind and pid != up:
                kind[pid] = 'child' if kind[up] == 'daemon' else kind[up]
                kinds[pid].append((at, kind[pid]))
        elif x[0] == 'X' and len(x) >= 3:
            last = int(x[2])
            argv[last] = x[3] if len(x) == 4 else ''
        elif x[0] == 'E' and len(x) == 3:
            at, pid, args = int(x[1]), int(x[2]), argv.get(int(x[2]), '')
            was = kind.get(pid)
            if args.split(' ')[0].endswith('ssh'):   # the stand-in for ssh: it and all below it are the other machine
                if was == 'child':
                    starts.append((at, 'child', 'ssh', pid))
                now = 'remote'
            elif was == 'remote':
                now = was
            elif base in args and DAEMON.search(args):
                now = 'daemon'
            elif was:
                now = was
            elif base in args or 'squeal' in args:
                now = 'session'
            else:
                continue
            kind[pid] = now
            kinds[pid].append((at, now))
            starts.append((at, now, command(args), pid))
        elif x[0] == 'Q' and len(x) == 4:
            ends.append((int(x[1]), int(x[2]), int(x[3])))
        elif last is not None and x[0] not in 'FXEQ':
            argv[last] = argv.get(last, '') + ' ' + line     # an argument with a line break
    return starts, ends, kinds


def between(starts, ends, kinds, before, after):
    """`before` and `after` are (time, live()). Processor seconds by kind, and starts by kind and command."""
    (t0, was), (t1, now) = before, after
    kind = lambda pid: next((k for at, k in reversed(kinds.get(pid, ())) if at <= t1), None)
    used = collections.Counter()
    for at, pid, ns in ends:
        if t0 < at <= t1:
            used[pid] += ns
    for pid in {*was, *now}:
        used[pid] += now.get(pid, 0) - was.get(pid, 0)
    cpu, count = collections.Counter(), collections.defaultdict(collections.Counter)
    for pid, ns in used.items():
        if kind(pid):
            cpu[kind(pid)] += ns / 1e9
    for at, k, name, _ in starts:
        if t0 < at <= t1:
            count[k][name] += 1
    return {k: round(v, 2) for k, v in cpu.items()}, {k: dict(v.most_common()) for k, v in count.items()}

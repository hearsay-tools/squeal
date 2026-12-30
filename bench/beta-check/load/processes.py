"""Every process start and its processor time, from the kernel (bpftrace), split into the daemon, its children, the
commands of the sessions, and what ran on the other machine."""
import collections, os, re, subprocess as sp, time
from pathlib import Path

# Each event is one line with its time: lines of different processors arrive out of order. The arguments of a started
# program are read from its new memory, 200 bytes at a time, which is the most bpftrace takes at once and
# must be a fixed number. So a part can hold some of the environment behind the arguments: events() cuts it off, and
# load-check.yml does not keep this file.
TRACE = '''
tracepoint:sched:sched_process_fork { printf("F %llu %d %d\\n", nsecs, pid, args.child_pid); }
tracepoint:sched:sched_process_exec {
  $t = nsecs; $a = curtask->mm->arg_start; $n = curtask->mm->arg_end - $a;
  printf("E %llu %d 0 %d %r\\n", $t, pid, $n, buf(uptr($a), 200));
  if ($n > 200) { printf("E %llu %d 1 %d %r\\n", $t, pid, $n, buf(uptr($a + 200), 200)); }
}
tracepoint:sched:sched_process_exit { printf("Q %llu %d %llu\\n", nsecs, pid, curtask->se.sum_exec_runtime); if (tid == pid) { printf("X %llu %d 0\\n", nsecs, pid); } }
'''
DAEMON = re.compile(r' (?:daemon|store|--serve-live(?:-inherited)?)(?: |$)')


class Trace:
    def __init__(self, out):
        self.path, self.errors = out / 'processes.txt', out / 'bpftrace.txt'
        script = out / 'trace.bt'
        script.write_text(TRACE)
        self.child = sp.Popen(['sudo', '-n', 'env', 'BPFTRACE_PERF_RB_PAGES=2048', 'BPFTRACE_STRLEN=200', 'BPFTRACE_MAX_STRLEN=200', 'bpftrace', '-q',
                               '-B', 'line', '-o', str(self.path), str(script)], stderr=open(self.errors, 'w'), stdout=sp.DEVNULL)
        for _ in range(300):                    # ready once it sees a process of ours
            sp.run(['/bin/true'])
            if self.path.exists() and 'bin/true' in self.path.read_text(errors='replace'):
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


def command(words):
    """`git status`, `node oxlint`, `sh ssh`: what ran, without its arguments."""
    if not words:
        return '?'
    name = os.path.basename(words[0])
    if name not in ('git', 'node', 'sh', 'bash', 'python3'):
        return name
    rest = iter(words[1:])
    for w in rest:
        if w in ('-c', '-C') and name == 'git' or name == 'node' and w in ('-r', '--require', '--import'):
            next(rest, None)
        elif not w.startswith('-'):
            return f'{name} {os.path.basename(w)}' if ' ' not in w and len(w) < 200 else name
        elif name == 'sh' or w in ('-e', '-p'):
            break
    return name


def events(path):
    """(time, letter, pid, rest) in the order of time. The parts of one start's arguments are joined and cut into words."""
    out, parts = [], {}
    for line in path.read_text(errors='replace').splitlines():
        x = line.split(' ', 5)
        if x[0] in ('F', 'Q', 'X') and len(x) == 4:
            out.append((int(x[1]), x[0], int(x[2]), int(x[3])))
        elif x[0] == 'E' and len(x) == 6:
            parts.setdefault((int(x[1]), int(x[2]), int(x[4])), {})[int(x[3])] = re.sub(r'\\x([0-9a-fA-F]{2})', lambda m: chr(int(m[1], 16)), x[5])
    for (at, pid, size), got in parts.items():
        out.append((at, 'E', pid, ''.join(got[i] for i in sorted(got))[:size].rstrip('\0').split('\0')))
    return sorted(out, key=lambda x: x[0])


def hosts(path):
    """(start, end or None, runner, tree) of each test host, here and on the other machine."""
    live, last, done = {}, {}, []
    def close(pid):
        at, words = live.pop(pid)
        tree = next((w.split('/trees/')[1].split('/')[0][:6] for w in words if '/trees/' in w), '')
        done.append((at, last.pop(pid, None), ' '.join(w for w in words if w in ('vitest', 'node-test')), tree))
    for at, letter, pid, x in events(path):
        if letter == 'F' and x in live:
            close(x)
        elif letter == 'E' and any(w == 'runner-host' for w in x):
            live[pid] = (live[pid][0] if pid in live else at, x)
        elif letter == 'X' and pid in live:
            last[pid] = at
    for pid in list(live):
        close(pid)
    return sorted(done, key=lambda x: x[0])


def read(path, base):
    """All started processes as (time, kind, command, pid), all thread ends as (time, pid, ns), and the kind of each pid by time."""
    kind, starts, ends, kinds, place = {}, [], [], collections.defaultdict(list), {}
    def set_kind(at, pid, now):
        kind[pid] = now
        kinds[pid].append((at, now))
    for at, letter, pid, x in events(path):
        if letter == 'F':
            place.pop(x, None)                  # a process number that is used again
        if letter == 'F' and pid in kind and x != pid:
            set_kind(at, x, 'child' if kind[pid] == 'daemon' else kind[pid])
        elif letter == 'Q':
            ends.append((at, pid, x))
        elif letter == 'E':
            was, line = kind.get(pid), ' '.join(x)
            if any(w.split('/')[-2:] == ['home', 'ssh'] for w in x[:3]):   # the stand-in for ssh: it and all below it are the other machine
                if was == 'child':
                    starts.append((at, 'child', 'ssh', pid))
                set_kind(at, pid, 'remote')
                continue
            if was != 'remote':
                if base in line and DAEMON.search(line + ' '):
                    set_kind(at, pid, 'daemon')
                elif not was:
                    if 'squeal' not in line and base not in line:
                        continue
                    set_kind(at, pid, 'session')
            # `sh -c 'umask 077; exec "$@"' stop-git git status` and `env node` become git and node: one process, not two.
            if pid in place:
                starts[place[pid]] = (starts[place[pid]][0], kind[pid], command(x), pid)
            else:
                place[pid] = len(starts)
                starts.append((at, kind[pid], command(x), pid))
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

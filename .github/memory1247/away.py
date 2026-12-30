"""Row 032-1250: what it frees and costs to let a resting worktree go. away.py <package> <out>

`squeal stop` in a worktree takes the same way out as the expiry of an unused one (Registry::retire), so the
package is an unchanged beta. Processor time: of the daemon, and of the whole machine (nothing else runs here)."""
import contextlib, json, os, sys, threading
from pathlib import Path
from run import Run, log, now, sleep, T0


def machine():
    x = [int(v) for v in open('/proc/stat').readline().split()[1:9]]
    return (sum(x) - x[3] - x[4]) / 100


class Away(Run):
    p = None

    def sampler(self):
        while not self.stop:
            try:
                self.p = self.p or self.pid()
                s = self.status(self.p)
                self.samples.append((round(now() - T0, 2), self.phase, self.p, s['RssAnon'], s['Threads'], self.cpu(self.p)))
            except (OSError, TypeError, ValueError, IndexError, KeyError):
                self.p = None
            sleep(.1)

    def used(self):
        """Processor seconds of the daemon that lives now, and which one."""
        with contextlib.suppress(OSError, TypeError):
            return self.p, self.cpu(self.p)
        return None, 0

    def settle(self, most=240):
        end = now() + 20
        while self.p is None and now() < end:
            sleep(.1)
        return self.p is not None and self.quiet(most)

    def mem(self, label, wait):
        self.phase = label
        began = now()
        for at in wait:
            sleep(max(0, at - (now() - began)))
            log('MEM', json.dumps(dict(label=label, after=at, rssAnon=round(self.rss(), 1))))
        self.rows.append(dict(kind='mem', label=label, rssAnon=round(self.rss(), 1), after=wait[-1],
                              low=round(min(s[3] for s in self.samples if s[1] == label) / 1024, 1)))

    def walks(self):
        return [d for d in self.state.rglob('walks') if d.is_dir()]

    def stopped(self, trees):
        for t in trees:
            said = self.sq(t, 'stop', ok=False)
            if 'stopped for' not in said:
                log('STOP?', t.name, said[-300:])

    def edit(self, t):
        self.count += 1
        f = self.files[self.count % len(self.files)]
        (t / f).write_text((t / f).read_text() + f'// away {self.count}\n')
        self.hook(t, 'PostToolBatch', tool_calls=[dict(tool_name='Write', tool_use_id=str(self.count), tool_input=dict(file_path=str(t / f)))])
        return f

    def do(self, how, t):
        """Until the user has the answer."""
        if how == 'session':
            self.hook(t, 'SessionStart', source='resume')
        elif how == 'edit':
            f = self.edit(t)
            return self.sq(t, 'status', '--wait', '60000', f, ok=False)
        return ''

    def act(self, how, trees, state, keep=True):
        """state: awake, lists (away, lists on the disk), restart (no daemon at all)."""
        self.settle()
        if state != 'awake':
            self.stopped(self.trees if state == 'restart' else trees)
            sleep(3)
        self.phase = f'{how}-{len(trees)}-{state}'
        first = len(self.samples)
        pid, cpu = self.used()
        all0, began, took, said = machine(), now(), {}, {}

        def one(t):
            said[t] = self.do(how, t)
            took[t] = round(now() - began, 2)
        threads = [threading.Thread(target=one, args=(t,)) for t in trees]
        [x.start() for x in threads]
        [x.join() for x in threads]
        ok = self.settle()
        wall = now() - began - 6
        pid1, cpu1 = self.used()
        row = dict(kind='act', how=how, n=len(trees), state=state, answer=sorted(took.values()), settled=round(wall, 1) if ok else None,
                   daemon=round(cpu1 - (cpu if pid1 == pid else 0), 2), machine=round(machine() - all0, 2), same=pid1 == pid,
                   peak=round(max((s[3] for s in self.samples[first:]), default=0) / 1024, 1))
        log('ACT', json.dumps(row), '' if keep else '(not counted)')
        for t, s in said.items():
            if s:
                log('   ', t.name, s[-160:].replace('\n', ' | '))
        if keep:
            self.rows.append(row)
        (self.out / 'rows.json').write_text(json.dumps(self.rows, indent=1))

    def go(self, out):
        self.out, self.rows, self.count, self.mode = Path(out), [], 0, 'release'
        self.out.mkdir(parents=True)
        self.files = self.edits()
        five, last = self.trees, self.trees[4]
        threading.Thread(target=self.sampler, daemon=True).start()
        for t in five:
            began = now()
            log(t.name, self.sq(t, 'start', ok=False)[-200:])
            self.hook(t, 'SessionStart', source='startup')
            sleep(3)
            log('caught up', self.settle(420), round(now() - began), 's', round(self.rss()), 'MB')
        log('walks', [(str(d), len(list(d.iterdir()))) for d in self.walks()])
        for t in five:
            self.edit(t)
        self.settle()

        self.mem('5-awake', (120, 180, 240))
        self.stopped([last])
        self.mem('1-of-5-away', (10, 60, 180))
        self.act('session', [last], 'lists')
        self.act('nothing', [last], 'awake')
        for _ in range(3):
            for how in ('session', 'edit'):
                for state in ('awake', 'lists'):
                    self.act(how, [last], state)
        self.mem('5-awake-again', (180, 240))
        self.stopped(five[1:])
        self.mem('4-of-5-away', (10, 60, 180))
        for how, state in (('session', 'awake'), ('session', 'lists'), ('edit', 'awake'), ('edit', 'lists')):
            self.act(how, five[1:], state)
        self.mem('5-awake-last', (180, 240))
        self.act('session', [last], 'restart')
        self.act('session', five, 'restart')
        self.mem('5-after-restart', (180, 240))
        self.stop = True
        sleep(.3)
        with open(self.out / 'samples.csv', 'w') as f:
            f.writelines(','.join(map(str, s)) + '\n' for s in self.samples)
        (self.out / 'rows.json').write_text(json.dumps(self.rows, indent=1))
        log(self.sq(five[0], 'ps', ok=False)[:1500])


if __name__ == '__main__':
    Away('made', sys.argv[1]).go(sys.argv[2])

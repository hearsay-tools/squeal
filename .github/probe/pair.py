"""PROBE ONLY (032-1256): two versions side by side on one machine, taking turns: hooks, commands, a normal edit, a new file.
pair.py <package a> <package b> <new work folder> <result.json>"""
import json, resource, statistics, sys, time
from pathlib import Path
from big import Big, now, sleep


class One(Big):
    def __init__(self, *a):
        super().__init__(*a)
        self.took = {}

    def rested(self):
        return super().rested() and not self.sql('store', "select count(*) from meta where key like 'dev.withdrawn.%'")[0][0]

    def note(self, what, value):
        self.took.setdefault(what, []).append(round(value, 4))

    def timed(self, what, do):
        a, t = resource.getrusage(resource.RUSAGE_CHILDREN), now()
        do()
        t, b = now() - t, resource.getrusage(resource.RUSAGE_CHILDREN)
        self.note(what + ' cpu ms', 1000 * (b.ru_utime + b.ru_stime - a.ru_utime - a.ru_stime))
        self.note(what + ' wall ms', 1000 * t)

    def small(self):
        d = self.p.donor
        change = dict(file_path=str(d / 'src/only.mjs'), old_string='only = 1', new_string='only = 1')
        self.timed('hook after a read', lambda: self.look(d, 'src/only.mjs'))
        self.timed('hook before an edit', lambda: self.hook(d, 'PreToolUse', tool_name='Edit', tool_input=change))
        self.timed('hook at start', lambda: self.hook(d, 'SessionStart', source='resume'))
        self.timed('status', lambda: self.p.sq(d, 'status', ok=False))
        self.timed('status of a file', lambda: self.p.sq(d, 'status', 'test/f001.test.mjs', ok=False))

    def act(self, what, do):
        """To the answer about the edited file, and what the daemon used until all rests."""
        d = self.p.donor
        self.idle(now() + 20)
        cpu, wrote = self.tree_cpu(), self.sample()[3]
        do()
        t = now()
        said = self.p.sq(d, 'status', '--wait', '60000', 'src/only.mjs', ok=False)
        self.note(what + ' s to the answer', now() - t)
        if 'still' in said[:400] or 'unknown' in said[:400].lower():
            print('SAID', self.label, what, said[:400].replace(chr(10), ' | '), flush=True)
        sleep(1)
        self.idle(now() + 20)
        after = self.tree_cpu()
        self.note(what + ' daemon cpu s', after[0] - cpu[0])
        self.note(what + ' MB', (self.sample()[3] - wrote) / 1e6)


def main():
    packages, work, result = [Path(x).resolve() for x in sys.argv[1:3]], Path(sys.argv[3]).resolve(), Path(sys.argv[4])
    two = [One(name, p, work / name) for name, p in zip(('a', 'b'), packages)]
    for c in two:
        c.p.make()
        print(c.label, 'ready', c.p.sq(c.p.donor, '--version', ok=False), flush=True)
    turn = lambda n: two if n % 2 else two[::-1]
    for n in range(40):
        for c in turn(n):
            c.small()
    for n in range(16):
        for c in turn(n):
            path = c.p.donor / 'src/only.mjs'
            c.act('edit', lambda: path.write_text(f'export const only = 1; // {n}\n'))
    for n in range(5):
        for c in turn(n):
            c.act('new file', lambda: (c.p.donor / f'beside{n}.txt').write_text('x\n'))
    out = {}
    for what in two[0].took:
        a, b = (c.took[what] for c in two)
        m = [statistics.median(x) for x in (a, b)]
        delta = statistics.median(y - x for x, y in zip(a, b))
        out[what] = dict(a=a, b=b)
        print(f'{what:32} a {m[0]:9.3f}  b {m[1]:9.3f}  median of b-a {delta:+8.3f}  b slower in {sum(y > x for x, y in zip(a, b))} of {len(a)}', flush=True)
    result.write_text(json.dumps(out) + '\n')
    for c in two:
        c.p.sq(c.p.donor, 'stop', ok=False)


if __name__ == '__main__':
    main()

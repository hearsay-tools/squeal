"""What one save costs with LOAD_FILES test files: scale.py <as run.py>. PERF=<folder> profiles each scene."""
import collections, json, os, statistics, subprocess as sp, sys, threading
from pathlib import Path
import processes, recorder, rows, run
from project import CHECKS, FILES

run.LIMIT = 3000
SAVES, APART = 20, 2


class Check(run.Check):
    def known(self):
        got = dict(self.sql('store', "select worktree_id,count(*) from known_states where validity='current' group by 1"))
        return self.listed() and len(got) >= len(self.p.trees) and min(got.values()) >= CHECKS

    times = []

    def hook(self, tree, event, **data):
        start = run.now()
        super().hook(tree, event, **data)
        self.times.append((start, event, 1000 * (run.now() - start)))

    def waits(self, name, start):
        for event in ('PreToolUse', 'PostToolBatch', 'Stop'):
            got = sorted(ms for at, kind, ms in self.times if at >= start and kind == event)
            if got:
                print('HOOKS', json.dumps(dict(label=self.label, scene=name, event=event, n=len(got), median=round(statistics.median(got)), p90=round(got[int(len(got) * .9)]), longest=round(got[-1]), cut=self.hooks['cut'])), flush=True)

    def rest(self, quiet=8, most=300):
        """No commit of weight for `quiet` seconds."""
        start = run.now()
        while run.now() - start < most:
            since, last = run.now(), recorder.signature(self.state)
            while run.now() - since < quiet:
                run.sleep(.5)
                if recorder.apart(last, recorder.signature(self.state)) > 40:
                    break
            else:
                return round(run.now() - start, 1)
        return f'NOT at rest after {most}'

    def daemons(self):
        out = []
        for d in os.scandir('/proc'):
            try:
                if d.name.isdigit():
                    line = Path(d.path, 'cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace')
                    if str(self.p.base) in line and '/there/' not in line and processes.DAEMON.search(line):
                        out.append(d.name)
            except OSError:
                pass
        return out

    def watch(self):
        """(time, own memory in MB of all daemons), twice a second: RssAnon, as the question names it."""
        self.memory, self.over = [], threading.Event()
        def look():
            while not self.over.wait(.5):
                total = 0
                for pid in self.daemons():
                    try:
                        total += int(run.re.search(r'RssAnon:\s+(\d+)', Path('/proc', pid, 'status').read_text())[1]) * 1024
                    except (OSError, IndexError):
                        pass
                self.memory.append((run.now(), round(total / 1e6, 1)))
        threading.Thread(target=look, daemon=True).start()

    def resident(self, name, start, end):
        got = [mb for at, mb in self.memory if start <= at < end]
        if got:
            print('MEMORY', json.dumps(dict(label=self.label, files=FILES, checks=CHECKS, when=name, low=min(got), median=statistics.median(got), high=max(got), last=got[-1])), flush=True)

    def scene(self, name, save):
        waited = self.rest()
        perf = None
        if os.environ.get('PERF') and save:
            to = Path(os.environ['PERF'], f'{self.label}-{name}.data')
            perf = sp.Popen(['sudo', '-n', 'perf', 'record', '-q', '-F', '499', '-g', '-p', ','.join(self.daemons()), '-o', str(to)])
            run.sleep(1)
        before, start = self.sample(), run.now()
        for n in range(SAVES):
            due = start + n * APART
            run.sleep(max(0, due - run.now()))
            if save:
                save(n)
        run.sleep(max(0, start + SAVES * APART - run.now()))
        after_saves = run.now() - start
        self.resident(name, start, run.now())
        settled = self.rest() if save else 0
        self.waits(name, start)
        after = self.sample()
        if perf:
            sp.run(['sudo', '-n', 'pkill', '-INT', '-x', 'perf'])
            perf.wait(60)
        self.steps.append(dict(name=name, seconds=round(run.now() - start, 1), saving=round(after_saves, 1), waited=waited, settled=settled,
                               daemon_wrote=after[3] - before[3], marks=(before[:2], after[:2])))
        print(name, waited, settled, flush=True)

    def all(self):
        p, (one, *_) = self.p, self.p.trees
        def start():
            for t in p.trees:
                p.sq(t, 'start')
                self.hook(t, 'SessionStart', source='startup')
        self.step('start', start, 15, 1500, self.known)
        if not self.steps[-1]['settled'] and not self.known():
            print(self.sql('store', "select worktree_id,validity,outcome,count(*) from known_states group by 1,2,3"), flush=True)
            raise RuntimeError('the results never came')
        text = (one / 'src/only.mjs').read_text()
        def in_first(count):
            """One edit in turn in each of the first `count` worktrees: every one of them has a working agent."""
            def save(n):
                tree = p.trees[n % count]
                self.edit(tree, 'src/only.mjs', (tree / 'src/only.mjs').read_text(), text + f'// {n}\n')
                for _ in range(2):              # its agent goes on
                    run.sleep(.4)
                    self.look(tree, 'src/m01.mjs')
            return save
        def reading(n):
            """No save: the agents of all worktrees read a file each, one after the other."""
            for tree in p.trees:
                self.look(tree, 'src/m01.mjs')
        if os.environ.get('POOLS') == '':       # no other machine: after the last save nothing happens at all
            for tree in p.trees:
                p.sq(tree, 'stop', ok=False)
            (p.home / '.config/squeal/pools.json').unlink()
            start()
            run.sleep(20)
        self.watch()
        self.scene('nothing', None)
        for count in map(int, os.environ.get('ACTIVE', '1 2 3 4 5').split()):
            self.scene(f'{count} active', in_first(count))
            run.sleep(35)                       # past the writer's idle shrink
            self.resident(f'{count} active, 35 s after', run.now() - 4, run.now())
        if os.environ.get('READING'):
            self.scene('5 reading', reading)
            run.sleep(35)
            self.resident('5 reading, 35 s after', run.now() - 4, run.now())
        if os.environ.get('READING'):
            def ending(edits):
                """One worktree after the other: two tool calls, then its agent stops."""
                def turn(n):
                    tree = p.trees[n % len(p.trees)]
                    if edits:
                        self.edit(tree, 'src/only.mjs', (tree / 'src/only.mjs').read_text(), text + f'// end {n}\n')
                    for _ in range(2):
                        run.sleep(.4)
                        self.look(tree, 'src/m01.mjs')
                    self.hook(tree, 'Stop', stop_hook_active=False, last_assistant_message='done')
                return turn
            self.scene('5 ending', ending(False))
            self.scene('5 ending after a save', ending(True))
        for n in range(1, 4):
            run.sleep(30)
            self.resident(f'{35 + 30 * n} s after', run.now() - 5, run.now())

    def costs(self):
        path = self.out / 'processes.txt'
        trace, writes = processes.read(path, str(self.p.base)), list(rows.changes(self.out, self.state))
        locks = json.loads((self.out / 'locks.json').read_text())
        idle = None
        for s in self.steps:
            if 'marks' not in s:
                continue
            before, after = s.pop('marks')
            mine = [x for x in writes if before[0] < x[0] <= after[0]]
            tables = sum((x[2] for x in mine), collections.Counter())
            cpu, starts = processes.between(*trace, before, after)
            held = [(b - a) / 1e6 for store, a, b in locks if store == 'store' and a < after[0] and b > before[0]]
            seconds = (after[0] - before[0]) / 1e9
            s.update(rows=tables.total(), tables=dict(tables.most_common(6)), log_bytes=sum(x[3] for x in mine) * recorder.PAGE, unseen=sum(x[4] for x in mine), cpu=cpu,
                     git=sum(v for k, v in starts.get('child', {}).items() if k.startswith('git')), children=sum(starts.get('child', {}).values()),
                     transactions=len(mine), listings=sum(x[2]['test_file_keys'] >= FILES // 2 for x in mine), longest_lock=round(max(held, default=0)), locked=round(sum(held)))
            if s['name'] == 'nothing':
                idle = cpu.get('daemon', 0) / seconds
            if s['name'] != 'nothing' and idle is not None:
                per = lambda x: round(x / SAVES, 1)
                print('SAVE', json.dumps(dict(label=self.label, files=FILES, checks=CHECKS, scene=s['name'], rows=per(s['rows']), keys=per(tables['test_file_keys']), states=per(tables['known_states']),
                      log_kb=per(s['log_bytes'] / 1e3), wrote_kb=per(s['daemon_wrote'] / 1e3), lock_ms=s['longest_lock'], locked_ms=per(s['locked']),
                      daemon_ms=per(1000 * (cpu.get('daemon', 0) - idle * seconds)), idle_ms_per_s=round(idle * 1000, 1), child_ms=per(1000 * cpu.get('child', 0)),
                      git=per(s['git']), listings=s['listings'], unseen=s['unseen'], seconds=s['seconds'], settled=s['settled'])), flush=True)
        return self.steps


if __name__ == '__main__':
    label, package, work, result = sys.argv[1], *(Path(x).resolve() for x in sys.argv[2:5])
    got = Check(label, package, work).main()
    result.write_text(json.dumps(got, indent=1) + '\n')
    for s in got['steps']:
        print('STEP', s)
    print('ERROR', got['error'], got['cpu'])
    sys.exit(2 if got['error'] else 0)

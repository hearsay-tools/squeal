"""Probe for the step lint: which transactions, which answers, which children. detail.py <as run.py>"""
import collections, json, sys
from pathlib import Path
import processes, rows, run

KINDS = {}


def shape(store, tables):
    return store + ': ' + ', '.join(f"{t} {n if n > 20 else '.'}" for t, n in sorted(tables.items()))


def window(name, begin, end, writes, trace, raw):
    rel = lambda t: round((t - begin) / 1e9, 1)
    mine = [x for x in writes if begin < x[0] <= end]
    total = sum((x[2] for x in mine), collections.Counter())
    print(f'\nDETAIL {name}: {rel(end)} s, {len(mine)} transactions, {total.total()} rows', flush=True)
    print('TABLES', name, dict(total.most_common()))
    groups = collections.defaultdict(list)
    for at, store, tables, pages, _ in mine:
        groups[shape(store, tables)].append((rel(at), tables.total(), pages))
    for s, xs in sorted(groups.items(), key=lambda g: -sum(x[1] for x in g[1]))[:25]:
        print('TX', name, f'{len(xs)} x, {sum(x[1] for x in xs)} rows, {sum(x[2] for x in xs)} pages, at {[x[0] for x in xs[:12]]} | {s}')
    for table in ('known_states',):
        print('BIG', name, table, [(rel(at), t[table]) for at, _, t, _, _ in mine if t[table] > 200])
    answers = collections.Counter()
    for at, store, t, _, _ in mine:
        if store == 'lint':
            answers[int(rel(at) // 10) * 10] += t['results']
    print('ANSWERS by 10 s', name, dict(answers), 'sum', sum(answers.values()))
    starts, ends, _ = trace
    last = {}
    for at, pid, ns in ends:
        last.setdefault(pid, []).append((at, ns))
    calls = []
    for at, kind, cmd, pid in starts:
        if begin < at <= end and kind == 'child' and 'oxlint' in cmd:
            got = [x for x in last.get(pid, ()) if x[0] >= at]
            size = max((n for t, p, n in raw if p == pid and abs(t - at) < 2e9), default=0)
            calls.append((rel(at), round((max(x[0] for x in got) - at) / 1e9, 1) if got else None, round(sum(x[1] for x in got) / 1e9, 1), size))
    print('OXLINT (start, seconds, processor s, bytes of arguments)', name, len(calls), calls)


def children(name, begin, end, trace, events):
    starts, _, _ = trace
    pids = {pid for at, kind, cmd, pid in starts if begin < at <= end and kind == 'child'}
    for at, letter, pid, x in events:
        if letter == 'E' and begin < at <= end and pid in pids:
            print('CHILD', name, round((at - begin) / 1e9, 2), pid, ' '.join(x)[:230].replace('\n', ' '))


class Check(run.Check):
    def costs(self):
        marks = [(s['name'], s['marks'][0][0], s['marks'][1][0]) for s in self.steps if 'marks' in s]
        got = super().costs()
        path = self.out / 'processes.txt'
        trace, writes = processes.read(path, str(self.p.base)), list(rows.changes(self.out, self.state))
        events, raw = processes.events(path), []
        for line in path.read_text(errors='replace').splitlines():
            x = line.split(' ', 5)
            if x[0] == 'E' and len(x) == 6:
                raw.append((int(x[1]), int(x[2]), int(x[4])))
        for i, (name, begin, end) in enumerate(marks):
            if name in ('edit', 'lint', 'commit'):
                window(name, begin, end, writes, trace, raw)
            if name == 'lint':
                window('left over', end, marks[i + 1][1], writes, trace, raw)
            if name == 'commit':
                children(name, begin, end, trace, events)
        sys.stdout.flush()
        return got


if __name__ == '__main__':
    label, package, work, result = sys.argv[1], *(Path(x).resolve() for x in sys.argv[2:5])
    got = Check(label, package, work).main()
    result.write_text(json.dumps(got, indent=1) + '\n')
    for s in got['steps']:
        print('STEP', {k: v for k, v in s.items() if k not in ('told', 'missing', 'wrong')})
    print('ERROR', got['error'])

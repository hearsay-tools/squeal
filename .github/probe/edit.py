"""PROBE ONLY (032-1256): where the time of one normal edit goes, two versions taking turns.
edit.py <package a> <package b> <new work folder> <result.json>"""
import json, re, statistics, sys, time
from pathlib import Path
from pair import One, now

packages, work, result = [Path(x).resolve() for x in sys.argv[1:3]], Path(sys.argv[3]).resolve(), Path(sys.argv[4])
two = [One(name, p, work / name) for name, p in zip(('a', 'b'), packages)]
for c in two:
    c.p.make()
    c.rows = []
    print(c.label, 'ready', c.p.sq(c.p.donor, '--version', ok=False), flush=True)
trace = work / 'trace'
for n in range(28):
    for c in two if n % 2 else two[::-1]:
        d = c.p.donor
        c.idle(now() + 20)
        time.sleep(.5)
        (d / 'src/only.mjs').write_text(f'export const only = 1; // {n}\n')
        t = time.time()
        how = ['strace', '-f', '-ttt', '--seccomp-bpf', '-e', 'trace=connect,clock_nanosleep,openat,execve,exit_group', '-o', trace] if n >= 20 else []
        said = c.p.run(d, *how, *c.p.squeal, 'status', '--wait', '60000', 'src/only.mjs', ok=False)
        answer = time.time() - t
        time.sleep(1)
        rev = c.sql('store', 'select created_at from revisions order by number desc limit 1')[0][0]
        run = c.sql('store', 'select started_at,ended_at from runs order by started_at desc limit 1')[0]
        row = dict(n=n, answer=round(answer, 3), revision=round(rev / 1000 - t, 3), start=round(run[0] / 1000 - t, 3), end=round(run[1] / 1000 - t, 3))
        c.rows.append(row)
        print(c.label, json.dumps(row), flush=True)
        if how:
            for line in trace.read_text().splitlines():
                m = re.match(r'(\d+)\s+([\d.]+) (.*)', line)
                if m and re.search(r'store\.sqlite"|connect\(|nanosleep|execve|exit_group', m[3]):
                    print('  T', c.label, n, m[1], f'{float(m[2]) - t:7.4f}', m[3][:150].replace(str(work), 'W'), flush=True)
for what in ('revision', 'start', 'end', 'answer'):
    a, b = ([r[what] for r in c.rows[:20]] for c in two)
    print(f'{what:10} a {statistics.median(a):.3f} b {statistics.median(b):.3f} b-a {statistics.median(y - x for x, y in zip(a, b)):+.3f} slower {sum(y > x for x, y in zip(a, b))} of 20', flush=True)
result.write_text(json.dumps([c.rows for c in two]) + '\n')
for c in two:
    c.p.sq(c.p.donor, 'stop', ok=False)

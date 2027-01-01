"""PROBE BRANCH ONLY (032-706). statements.py <calls> <sql log>: medians of each statement in a prompt and a Stop."""
import collections
import json
import statistics as st
import sys

calls = [json.loads(line) for line in open(sys.argv[1])]
raw = open(sys.argv[2], 'rb').read()
FIELDS = ('us', 'rows', 'bytes', 'pages', 'vm')
seen = collections.defaultdict(lambda: collections.defaultdict(list))
count = collections.Counter()
for call in calls:
    if call['news']:
        continue
    where = call['step'], call['kind']
    count[where] += 1
    per = collections.defaultdict(lambda: [0] * 6)
    for line in raw[call['from']:call['to']].decode(errors='replace').splitlines():
        try:
            q = json.loads(line)
        except ValueError:
            continue
        v = per[q['db'], q['thread'], q['sql']]
        v[0] += 1
        for i, k in enumerate(FIELDS):
            v[i + 1] += q[k]
    for k, v in per.items():
        seen[where][k].append(v)
for where, by in sorted(seen.items()):
    n = count[where]
    rows = {k: [st.median([v[i] for v in vs] + [0] * (n - len(vs))) for i in range(6)] for k, vs in by.items()}
    total = [sum(v[i] for v in rows.values()) for i in range(6)]
    print(f'\n=== {where[0]} | {where[1]}: {total[0]:.0f} statements, {total[1] / 1000:.1f} ms, {total[2]:.0f} rows, '
          f'{total[3] / 1024:.0f} KiB, {total[4]:.0f} pages')
    print('  calls      ms     rows      KiB   pages  ksteps  thread, statement')
    for (db, thread, sql), v in sorted(rows.items(), key=lambda x: -x[1][1])[:16]:
        name = ('main', 'code', 'lint')[db]
        print(f'{v[0]:7.0f} {v[1] / 1000:7.1f} {v[2]:8.0f} {v[3] / 1024:8.0f} {v[4]:7.0f} {v[5] / 1000:7.0f}  '
              f'[{thread[:18]}] {name}: {sql[:210]}')

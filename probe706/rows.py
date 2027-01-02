"""PROBE BRANCH ONLY (032-1413). Each scene by version, in the order of the turns."""
import collections, json, statistics, sys
rows = collections.defaultdict(lambda: collections.defaultdict(list))
record = json.load(open(sys.argv[1]))
for n in record['notes']:
    if n.startswith('ROW '):
        r = json.loads(n[4:])
        rows[r['what']][r['v']].append(r['value'])
    else:
        print('note', n[:2500])
for w in record['wrong']:
    print('WRONG', w[:300])
for what, by in rows.items():
    for v in sorted(by):
        x = by[v]
        if isinstance(x[0], str):
            print(f'{what:46} {v}', collections.Counter(x).most_common(3))
        else:
            n = [a for a in x if a is not None]
            print(f'{what:46} {v}  median {statistics.median(n) if n else -1:8.1f}  ', ' '.join('-' if a is None else f'{a:.1f}' for a in x))

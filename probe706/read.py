"""PROBE BRANCH ONLY (032-706). read.py <folder>: the median of each round, by arm, and its notes."""
import collections
import json
import statistics
import sys
from pathlib import Path

cells = collections.defaultdict(lambda: collections.defaultdict(list))
for f in sorted(Path(sys.argv[1]).glob('*.json')):
    r = json.loads(f.read_text())
    for w in r['wrong']:
        print('WRONG', f.name, w[:250])
    for n in r['notes']:
        print('note', f.name, n[:420])
    for name, v in r['cells'].items():
        if ' | ' in name:
            cells[name][r['arm']].append((statistics.median(v), min(v), max(v), len(v)))
print('ms: median of the rounds, then each round: median [least-most, calls]')
for name, arms in sorted(cells.items()):
    stable = statistics.median([v[0] for v in arms['stable']]) if 'stable' in arms else None
    print(name)
    for arm, rounds in arms.items():
        m = statistics.median([v[0] for v in rounds])
        of = f'{m / stable:5.2f} of stable' if stable else ''
        print(f'  {arm:8} {m:7.1f} {of}  ', '  '.join(f'{v[0]:.1f} [{v[1]:.1f}-{v[2]:.1f}, {v[3]}]' for v in rounds))

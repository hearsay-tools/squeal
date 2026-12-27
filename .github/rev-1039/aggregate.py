"""Require the complete independent comparison matrix, including failed jobs."""
import collections
import json
import os
from pathlib import Path

phase = os.environ.get('PROBE_PHASE', 'full')
rows = []
complete = []
errors = []
for path in sorted(Path('collected').rglob('rows.jsonl')):
    for line in path.read_text().splitlines():
        value = json.loads(line)
        if value['type'] == 'complete':
            complete.append(value)
        elif value['type'] == 'probe_error':
            errors.append(value)
        else:
            rows.append(value)


def key(row):
    case = row.get('case', 'self')
    return row['version'], row['runner'], case, row['force'], row['round']


def expected_keys():
    for version in ['base', 'head']:
        for runner in (['node'] if phase == 'pilot' else ['node', 'vitest']):
            for case in (['source', 'ignored'] if phase == 'pilot' else ['source', 'ignored', 'listing', 'config', 'fast-config', 'self']):
                for force in ([True] if phase == 'pilot' or case == 'fast-config' else [True, False]):
                    for round in range(1, (2 if phase == 'pilot' else 30) + 1):
                        yield version, runner, case, force, round


expected = set(expected_keys())
counts = collections.Counter(key(row) for row in rows)
missing = expected - counts.keys()
extra = counts.keys() - expected
duplicate = {str(k): v for k, v in counts.items() if v != 1}
rejected = [key(row) for row in rows if not row['acceptable']]
refusals = {runner: sum(r.get('refusal', False) for r in rows
                       if r['version'] == 'base' and r['runner'] == runner
                       and r.get('case') in ['source', 'ignored'])
            for runner in (['node'] if phase == 'pilot' else ['node', 'vitest'])}

groups = collections.defaultdict(list)
for row in rows:
    groups[key(row)[:4]].append(row)
table = ['| Binary | Runner | Case | Force | Rows | CLI exit 0/1/3 | Null verdict | Matching verdict | Max seconds |',
         '|---|---|---|---|---:|---|---:|---:|---:|']
summary = []
for group, values in sorted(groups.items()):
    exits = collections.Counter(r['result']['exit'] for r in values)
    nulls = sum(r.get('null_verdict', r['result']['exit'] == 3) for r in values)
    matched = sum(r.get('verdict_matches', False) for r in values)
    max_s = max(r['result']['seconds'] for r in values)
    table.append('| ' + ' | '.join(map(str, [*group, len(values), '/'.join(str(exits[n]) for n in [0, 1, 3]), nulls, matched, f'{max_s:.3f}'])) + ' |')
    summary.append(dict(zip(['version', 'runner', 'case', 'force'], group),
                        rows=len(values), exits=dict(exits), null_verdicts=nulls,
                        matching_verdicts=matched, max_seconds=max_s))

report = {'phase': phase, 'expected': len(expected), 'actual': len(rows),
          'missing': sorted(missing), 'extra': sorted(extra), 'duplicates': duplicate,
          'rejected': rejected, 'errors': errors, 'shards_complete': len(complete),
          'base_refusals': refusals, 'table': summary}
Path('comparison.json').write_text(json.dumps(report, indent=2))
Path('comparison.md').write_text('\n'.join(table) + '\n')
print('\n'.join(table))
print(json.dumps({k: v for k, v in report.items() if k != 'table'}))
assert not missing and not extra and not duplicate and not rejected and not errors, report
assert len(complete) == 24, complete
assert all(n > 0 for n in refusals.values()), refusals

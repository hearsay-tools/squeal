"""The one change of the measured clone: a start runs what is missing (the repository's own setting looks up only). PILOT: a few folders of tests."""
import json, os
from pathlib import Path as P
f = P('squeal.config.json'); d = json.loads(f.read_text()); assert d['coverage']['enabled'] is False
d['baseline']['onStart'] = 'lookup-then-run-missing'
# Without an agent session stable ends itself after 60 minutes, in the middle of the full run (seen in three of four pairs).
d['daemon'] = {**d.get('daemon', {}), 'idleExitMinutes': 600}
if os.environ.get('PILOT'):
    keep = {'test/store', 'test/lint', 'test/harness', 'test/fixtures', 'test/helpers', 'test/e2e'}
    d['vitest']['exclude'] += ['test/*.test.ts', 'src/**', 'test/harness/*.test.ts', 'test/lint/*.test.ts'] + [f'{x}/**' for x in sorted(map(str, P('test').iterdir())) if P(x).is_dir() and x not in keep]
    d['vitest']['exclude'] += [f'{x}/**' for t in ('harness', 'lint') for x in map(str, P('test', t).iterdir()) if P(x).is_dir() and x not in ('test/harness/codex', 'test/harness/opencode', 'test/lint/provider')]
f.write_text(json.dumps(d, indent=2) + '\n')

"""The one change of the measured clone: a start runs what is missing (the repository's own setting looks up only)."""
import json
from pathlib import Path as P
f = P('squeal.config.json'); d = json.loads(f.read_text()); assert d['coverage']['enabled'] is False
d['baseline']['onStart'] = 'lookup-then-run-missing'
# Without an agent session stable ends itself after 60 minutes, in the middle of the full run (seen in three of four pairs).
d['daemon'] = {**d.get('daemon', {}), 'idleExitMinutes': 600}
f.write_text(json.dumps(d, indent=2) + '\n')

import json,sys
from pathlib import Path
mode,path=sys.argv[1:]
v=[json.loads(s) for s in Path(path).read_text().splitlines()]
starts=[x for x in v if 'start' in x]; assert starts and all(x['rc']==0 for x in starts), starts
mon=[x for x in v if x.get('monitor')]; assert any(x['rows']>=300 for x in mon), 'no nonzero listing'
if mode=='smoke':
 b=[x for x in v if 'burst' in x]; assert b and all(x['same'] for x in b), b
 print('SMOKE: real daemon, >=300 rows, fresh-list match')
elif mode in ('timing','cost-smoke'):
 edits=[x for x in v if 'edit' in x]; assert len(edits)==(1 if mode=='cost-smoke' else 30), len(edits)
 assert all(x['status']['json'].get('selection',{}).get('result')=='pass' for x in edits), 'an ordinary edit had no pass'
 print('TIMING: 30 current pass outcomes')

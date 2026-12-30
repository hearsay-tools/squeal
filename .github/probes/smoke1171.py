import review1171 as p
import json
rows=[]
for label in p.BINS:
 for phase in ['code-prepare','code-test','proof-red','proof-head','ci-endpoint-after']:
  rows.append(p.one_case((label,phase,'INT','alone',True,-2,'resistant')))
(p.OUT/'smoke.json').write_text(json.dumps(rows,indent=2));print(json.dumps(rows))

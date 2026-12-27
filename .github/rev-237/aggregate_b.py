"""Require every B measurement, report product comparisons separately."""
import collections
import json
import os
from pathlib import Path

rows=[json.loads(line) for p in Path('collected').rglob('rows.jsonl') for line in p.read_text().splitlines() if line]
mode=os.environ['PROBE_MODE'];expected=2 if mode=='pilot' else 60
counts=collections.Counter((r['runner'],r['version']) for r in rows)
missing={str((runner,version)):{'want':expected,'got':counts[(runner,version)]} for runner in ('node','vitest') for version in ('base','head') if counts[(runner,version)]!=expected}
errors=[];wrong=[];summaries=[]
for runner in ('node','vitest'):
 for version in ('base','head'):
  selected=[r for r in rows if (r['runner'],r['version'])==(runner,version)]
  if len({r['round'] for r in selected})!=len(selected):errors.append({'duplicate_round':(runner,version)})
  summary={'runner':runner,'version':version,'rows':len(selected),'settled':0,'calls':0,'plain_files':0}
  for r in selected:
   ident={k:r[k] for k in ('runner','version','round')}
   if r.get('error'):
    errors.append(ident|{'error':r['error']});continue
   c=r['comparison'];summary['settled']+=int(r['settled']);summary['calls']+=len(r['calls']);summary['plain_files']+=len(r['plain']['expected'])
   if len(r['plain']['expected'])!=120 or len(r['edits'])!=8 or len([x for x in r['calls'] if x['event']=='Stop'])!=1:errors.append(ident|{'incomplete_shape':True})
   if c['parse_ambiguities']:errors.append(ident|{'parse_ambiguities':c['parse_ambiguities']})
   if not c['missing_failures'] and len(c['latency'])<8:errors.append(ident|{'missing_delivery_measurements':len(c['latency'])})
   summary['delivery_measurements']=summary.get('delivery_measurements',0)+len(c['latency'])
   problems={k:c[k] for k in ('stored_differences','missing_failures','last_word_differences','duplicates','over_budget') if c[k]}
   if c['first_stop']['let_through_with_untold']:problems['first_stop']=c['first_stop']
   if not r['settled']:problems['settled']=r['settled']
   if problems:wrong.append(ident|problems)
   for field in ('stored_differences','missing_failures','last_word_differences','duplicates','over_budget'):
    summary[field]=summary.get(field,0)+len(c[field])
   summary['stop_let_through_with_untold']=summary.get('stop_let_through_with_untold',0)+int(c['first_stop']['let_through_with_untold'])
  summaries.append(summary)
report={'mode':mode,'rows':len(rows),'missing':missing,'probe_errors':errors,'counts':summaries,'wrong_rows':wrong}
Path('comparison.json').write_text(json.dumps(report,indent=2))
print(json.dumps(report))
if missing or errors:raise SystemExit(1)

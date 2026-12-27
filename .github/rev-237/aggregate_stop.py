import collections,json,os
from pathlib import Path
mode=os.environ['STOP_MODE'];rows=[json.loads(l) for p in Path('collected').rglob('rows.jsonl') for l in p.read_text().splitlines() if l]
counts=collections.Counter((r['arm'],r['version']) for r in rows)
missing={str((a,v)):{'want':n,'got':counts[(a,v)]} for a,n in [('trio',2 if mode=='pilot' else 30),('alone',2 if mode=='pilot' else 10)] for v in ['base','head','fixed','stable'] if counts[(a,v)]!=n}
errors=[{k:r.get(k) for k in ('arm','version','round','error')} for r in rows if r.get('error')]
summary=[];bad=[]
for arm in ('trio','alone'):
 for version in ('base','head','fixed','stable'):
  xs=[r for r in rows if r['arm']==arm and r['version']==version and not r.get('error')]
  out={'arm':arm,'version':version,'rows':len(xs),'opportunities':0,'missing_owed':0,'all_silent':0,'fast_silent':0,'waiter_after_sync':0}
  for r in xs:
   s=r['first_stop'];op=bool(s['owed_paths']);out['opportunities']+=op
   out['missing_owed']+=bool(s['untold_paths'])
   out['all_silent']+=op and all(not e['text'].strip() for e in s['entries'].values())
   out['fast_silent']+=not s['entries']['stop']['text'].strip()
   out['waiter_after_sync']+=s['waiter_after_sync_ms'] is not None and s['waiter_after_sync_ms']>0
   if s['untold_paths']:
    bad.append({'arm':arm,'version':version,'round':r['round'],'owed_paths':s['owed_paths'],'untold_paths':s['untold_paths'],
       'entries':s['entries'],'timing_lines':s['hook_timing_lines_final']})
  summary.append(out)
report={'mode':mode,'rows':len(rows),'missing':missing,'probe_errors':errors,'counts':summary,'wrong_rows':bad}
Path('comparison.json').write_text(json.dumps(report,indent=2));print(json.dumps(report))
if missing or errors:raise SystemExit(1)

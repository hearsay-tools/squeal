"""Join raw A/C/E/F rows, reject missing measurements, retain base differences."""
import collections
import json
import os
from pathlib import Path

mode = os.environ.get('PROBE_MODE', 'pilot')
rows = []
for path in Path('collected').rglob('rows.jsonl'):
    rows += [json.loads(s) for s in path.read_text().splitlines() if s]
want = {}
for case, runners in {'A':['node','pytest'], 'C':['node','vitest'],
                       'E':['node','vitest'], 'F':['node','vitest']}.items():
    if case not in os.environ.get('PROBE_CASES','A,C,E,F').split(','):continue
    for runner in runners:
        for version in ['base','head']:
            want[(case,runner,version)] = 1 if case=='F' else 2 if mode=='pilot' else 30 if case in ['A','C'] else 2
counts = collections.Counter((r['case'],r['runner'],r['version']) for r in rows)
missing = {str(k): {'expected':n,'actual':counts[k]} for k,n in want.items() if counts[k]!=n}
extra = {str(k):v for k,v in counts.items() if k not in want}
errors = []
observations = []
for r in rows:
    out = {k:r.get(k) for k in ['case','runner','version','round']}
    out['error'] = r.get('error')
    if r.get('error'):
        errors.append(out)
        observations.append(out)
        continue
    if r['case']=='E':
        if len(r.get('stages',[]))!=4:errors.append({'incomplete_stages':out})
        out['stages'] = [{k: s.get(k) for k in ['version','differences','pending']} |
                         {'start_exit':s['start']['exit'],'status_exit':s['status']['exit'],
                          'plain_exit':s['plain']['command']['exit']} for s in r['stages']]
    else:
        out.update(differences=r.get('differences'),pending=r.get('pending'))
        if 'differences' not in r:errors.append({'missing_comparison':out})
        if r['case']=='A':
            if len(r['plain']['expected'])!=60:errors.append({'plain_count':out})
            out.update(status_exit=r['status']['exit'],status_seconds=r['status']['seconds'],
                       plain_exit=r['plain']['command']['exit'])
        if r['case']=='C':
            if len(r.get('completion_comparisons',[]))!=1:errors.append({'retry_count':out})
            out.update(retries=r.get('completion_comparisons'),forced_exit=r['forced_command']['exit'],
                       retry_exit=r['retry_command']['exit'])
        if r['case']=='F':
            expected=2 if mode=='pilot' else 40
            if len(r.get('measurements',[]))!=expected:errors.append({'edit_count':out})
            out.update(median=r['median'],p95=r['p95'],missing_messages=r['missing_messages'],
                       edits=[{k:m[k] for k in ['edit','edit_to_message_seconds','tool_calls','right_at_message']} for m in r['measurements']])
    observations.append(out)
report={'mode':mode,'counts':{str(k):v for k,v in counts.items()},'missing':missing,'extra':extra,
        'probe_errors':errors,'observations':observations}
Path('comparison.json').write_text(json.dumps(report,indent=2))
for r in observations: print(json.dumps(r))
print(json.dumps({'mode':mode,'rows':len(rows),'missing':missing,'extra':extra,'probe_errors':len(errors)}))
# Product differences are deliberately not converted into probe success/failure here.
# A missing comparison or missing row always fails this evidence join.
if missing or extra or errors:raise SystemExit(1)

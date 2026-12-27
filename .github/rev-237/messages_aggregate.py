import json, pathlib
from collections import Counter

rows=[]
for path in pathlib.Path('collected').rglob('*.jsonl'):
    rows.extend(json.loads(line) for line in path.read_text().splitlines() if line.strip())
groups=Counter((r.get('case'),r.get('runner'),r.get('version')) for r in rows)
asked=int(__import__('os').environ.get('PROBE_EXPECTED_PER_VERSION',__import__('os').environ.get('PROBE_ROUNDS','1')))
group_jobs=Counter((r.get('case'),r.get('runner')) for r in rows)
errors=Counter((r.get('case'),r.get('runner'),r.get('version')) for r in rows if 'error' in r)
wrong=Counter()
for r in rows:
    c=r.get('computed',{})
    for key,value in c.items():
        if isinstance(value,bool) and not value: wrong[(r.get('case'),r.get('runner'),r.get('version'),key)] += 1
        if isinstance(value,(list,dict)) and len(value)>0 and key in ('untold_at_stop','duplicates','wrong_last_word','switch_untold_failures','repair_untold','back_untold'):
            if r.get('case')=='D' and r.get('version')=='base' and key in ('switch_untold_failures','repair_untold','back_untold','wrong_last_word'):
                continue
            wrong[(r.get('case'),r.get('runner'),r.get('version'),key)] += 1
missing=[(case,runner) for case,runner in [('D','node'),('D','vitest')] if group_jobs[(case,runner)]<asked or any(groups[(case,runner,v)]<asked for v in ('base','head'))]
report={'rows':len(rows),'groups':{str(k):v for k,v in sorted(groups.items())},'errors':{str(k):v for k,v in sorted(errors.items())},'wrong':{str(k):v for k,v in sorted(wrong.items())},'missing':missing}
pathlib.Path('comparison.json').write_text(json.dumps(report,indent=2,sort_keys=True))
print(json.dumps(report,sort_keys=True))
raise SystemExit(1 if errors or missing or wrong or not rows else 0)

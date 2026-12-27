import json, pathlib
from collections import Counter

rows=[]
for path in pathlib.Path('collected').rglob('*.jsonl'):
    rows.extend(json.loads(line) for line in path.read_text().splitlines() if line.strip())
groups=Counter((r.get('case'),r.get('runner'),r.get('version')) for r in rows)
errors=Counter((r.get('case'),r.get('runner'),r.get('version')) for r in rows if 'error' in r)
wrong=Counter()
for r in rows:
    c=r.get('computed',{})
    for key,value in c.items():
        if isinstance(value,bool) and not value: wrong[(r.get('case'),r.get('runner'),r.get('version'),key)] += 1
report={'rows':len(rows),'groups':{str(k):v for k,v in sorted(groups.items())},'errors':{str(k):v for k,v in sorted(errors.items())},'wrong':{str(k):v for k,v in sorted(wrong.items())}}
pathlib.Path('comparison.json').write_text(json.dumps(report,indent=2,sort_keys=True))
print(json.dumps(report,sort_keys=True))
raise SystemExit(1 if errors or not rows else 0)

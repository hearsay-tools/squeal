import json, pathlib, sys
root=pathlib.Path('collected'); rows=[]
for p in root.rglob('*.jsonl'):
  for line in p.read_text().splitlines():
    if line.strip(): rows.append(json.loads(line))
errors=[r for r in rows if 'error' in r]
(pathlib.Path('comparison.json')).write_text(json.dumps({'rows':len(rows),'errors':errors},indent=2))
print(json.dumps({'rows':len(rows),'errors':len(errors)}))
if errors or not rows: raise SystemExit(1)

import collections, json, pathlib, sys
rows=[]
for path in pathlib.Path(sys.argv[1]).rglob('*.jsonl'):
    if path.name=='build.jsonl': continue
    for line in path.read_text().splitlines():
        try: rows.append(json.loads(line))
        except ValueError: pass
summary=dict(counts=dict(collections.Counter((r.get('kind') for r in rows))))
summary['errors']=[r for r in rows if r.get('kind')=='error']
summary['parity_misses']=[r for r in rows if r.get('differences') or r.get('retained_differences')]
summary['false_passes']=[r for r in rows if r.get('false_passes') or r.get('intermediate_false_passes')]
summary['install_counts']={str(k):v for k,v in collections.Counter((r.get('manager'),r.get('case'),r.get('cut')) for r in rows if r.get('kind')=='install-change').items()}
print(json.dumps(summary,indent=2))

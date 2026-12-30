"""PROBE BRANCH ONLY (032-1226): what the runner host sends, by field and by repetition. wire_count.py <folder with *.out/*.in> <out folder>"""
import collections, hashlib, json, sys
from pathlib import Path
src, out = Path(sys.argv[1]), Path(sys.argv[2]); MARK = '\x01squeal-runner-host '
size = lambda v: len(json.dumps(v, separators=(',', ':'), ensure_ascii=False).encode())
for side in ('out', 'in'):
    total, count, seen, uniq = collections.Counter(), collections.Counter(), collections.defaultdict(set), collections.Counter()
    items, iu = collections.Counter(), collections.defaultdict(set)
    kinds, kb, other, wire, kept = collections.Counter(), collections.Counter(), 0, 0, {}
    def walk(path, v, depth):
        n = size(v); total[path] += n; count[path] += 1
        if n > 64:
            h = hashlib.blake2b(json.dumps(v, sort_keys=True).encode(), digest_size=12).digest()
            if h not in seen[path]: seen[path].add(h); uniq[path] += n
        else: uniq[path] += n
        if depth > 9: return
        if isinstance(v, dict):
            wild = len(v) > 24 or any('/' in k or '\\0' in k for k in v)
            for k, x in v.items():
                if wild: items[path + '{key}'] += size(k) + 1; iu[path + '{key}'].add(k)
                walk(f"{path}.{'*' if wild else k}", x, depth + 1)
        elif isinstance(v, list):
            for x in v:
                if isinstance(x, (dict, list)): walk(path + '[]', x, depth + 1)
                else:
                    items[path + '[]'] += size(x) + 1; iu[path + '[]'].add(x)
    for f in sorted(src.glob('*.' + side)):
        with open(f, 'rb') as h:
            for raw in h:
                wire += len(raw); line = raw.decode('utf8', 'replace'); at = line.find(MARK)
                if at < 0: other += len(raw); continue
                try: m = json.loads(line[at + len(MARK):])
                except ValueError: other += len(raw); continue
                kind = ' '.join(str(m.get(k)) for k in ('type', 'kind', 'method', 'event', 'name') if isinstance(m.get(k), str)) or ','.join(sorted(m))
                if isinstance(m.get('event'), dict): kind += ':' + str(m['event'].get('type') or m['event'].get('kind'))
                kinds[kind] += 1; kb[kind] += len(raw)
                if len(raw) > 2000 and len(kept.setdefault(kind, [])) < 2: kept[kind].append(m)
                walk(kind, m, 0)
    print(f'=== {side}: {wire / 1e6:.1f} MB, without marker {other / 1e6:.2f} MB')
    for k, n in kb.most_common(12): print(f'  {n / 1e6:9.2f} MB {kinds[k]:7} messages  {k}')
    print('  MB | distinct MB | count | field')
    for p, n in total.most_common(70):
        if n > 2e5: print(f'  {n / 1e6:9.2f} {uniq[p] / 1e6:9.2f} {count[p]:8}  {p}')
    print('  MB of single values | distinct values | list or keys')
    for p, n in items.most_common(25):
        if n > 2e5: print(f'  {n / 1e6:9.2f} {len(iu[p]):8}  {p}')
    (out / f'samples-{side}.json').write_text(json.dumps(kept))

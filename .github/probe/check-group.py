"""After a refused config call in a lint group only the edited file may still wait: the others' answers are known."""
import re, sys
seen = {}
for l in open(sys.argv[1]):
    m = re.match(r'(STUCK|LEFT|ORD) (\S+) (\S+) (\d) .*?refused True .*?\| (?:then|old config back) (\[.*?\])', l)
    if not m: continue
    what, v, kind, n, line = m.groups()
    left = re.findall(r"'([\d.]+)s (\d+) ?([^']*)'", line)[-1]
    ok = int(left[1]) <= 1
    after = re.search(r"after (?:the end of the turn and a commit of f03|Stop or the commit of f03|the commit) (\[.*?\]|\S+)", l)
    print('CHECK', what, v, kind, n, 'ok' if ok else 'LEFT WAITING', left, 'after', after and after[1])
    seen.setdefault(v, []).append(ok)
for v, x in seen.items(): print('CHECKED', v, sum(x), 'of', len(x))
if len(sys.argv) > 2:
    if all(seen['mid']): sys.exit('NOT RED')
    if not all(seen['head']) or len(seen['head']) < 8: sys.exit('NOT GREEN')

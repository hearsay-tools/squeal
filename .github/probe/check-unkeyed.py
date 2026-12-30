"""No answer for an old text or config may pass for a current one: neither in the rows nor in 'squeal lint' nor in 'squeal status'."""
import json, re, sys
seen, bad = {}, {}; rows = {}
for l in open(sys.argv[1]):
    m = re.match(r'UNKEYED (\S+) (other@\S+) (0\.4 s|14 s|22 s) (rows|status:) (.*)', l)
    if not m: continue
    v, kind, at, what, rest = m.groups(); key = (v, kind, at)
    if what == 'rows':
        read = json.JSONDecoder().raw_decode; have, i = read(rest); rest = rest[i:].split('fresh run ', 1)[1]; want, i = read(rest); lint = rest[i:]
        rows[key] = have != want; old = [f for f, o in have.items() if o in ('pass', 'fail') and o != want[f]]
        ok = not old and (have == want or bool(re.search('pending|unknown|[Ll]inting,|not linted yet', lint))); seen.setdefault((v, 'rows+lint'), []).append(ok); print('CHECK', *key, 'lint', 'ok' if ok else 'OLD', json.dumps(have), lint[:170].strip())
    else:
        text = rest.split('| wait:')[0]; lint = ' / '.join(x for x in text.split(' / ') if re.match(r' *Lint', x))
        ok = not rows[key] or bool(bool(re.search('pending|unknown|[Ll]inting,|not linted yet', lint))); seen.setdefault((v, 'status'), []).append(ok); print('CHECK', *key, 'status', 'ok' if ok else 'OLD', lint[:260])
for k, v in seen.items(): print('CHECKED', *k, sum(v), 'of', len(v))
for what in ('rows+lint', 'status'):
    if ('old', what) in seen and all(seen[('old', what)]): sys.exit('NOT RED: ' + what)
    if not all(seen[('head', what)]) or len(seen[('head', what)]) < 9: sys.exit('NOT GREEN: ' + what)

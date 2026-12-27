"""plain.py: each break of pairs.py must fail its test and only then counts; without PILOT also one plain Vitest run of everything Squeal runs."""
import json, os, subprocess as sp, sys, time
from pathlib import Path as P
sys.path.insert(0, str(P(__file__).parent))
from pairs import PAIRS
O = P('/home/user/P/out'); bad = 0
def vitest(name, *a):
    f = O / f'{name}.json'; t = time.time(); q = sp.run(['pnpm', 'exec', 'vitest', 'run', *a, '--reporter=json', f'--outputFile={f}'], capture_output=True, text=True); (O / f'{name}.log').write_text(q.stdout[-100000:] + q.stderr[-100000:])
    return json.loads(f.read_text()), round(time.time() - t, 1), q.returncode
for name, (f, good, broken, test, title, reach) in PAIRS.items():
    p = P(f); x = p.read_text(); assert x.count(good) == 1 and x.count(broken) - good.count(broken) == 0, (name, x.count(good), x.count(broken))
    before, _, _ = vitest('before', test); p.write_text(x.replace(good, broken)); d, t, _ = vitest('broken', test); p.write_text(x)
    failed = [a['fullName'] for r in d['testResults'] for a in r['assertionResults'] if a['status'] == 'failed']; ok = before['success'] and any(title in n for n in failed); bad |= not ok
    print(json.dumps(dict(pair=name, ok=ok, before=before['success'], failed=failed, seconds=t)), flush=True)
if not os.environ.get('PILOT'):
    d, t, rc = vitest('all', '--exclude', 'test/e2e/**')
    print(json.dumps(dict(all=t, rc=rc, files=len(d['testResults']), tests=d['numTotalTests'], passed=d['numPassedTests'], failed=d['numFailedTests'], failing={r['name'].split('/w/')[1]: [a['fullName'] for a in r['assertionResults'] if a['status'] == 'failed'] for r in d['testResults'] if r['status'] != 'passed'})), flush=True)
sys.exit(bad)

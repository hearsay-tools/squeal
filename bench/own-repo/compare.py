"""compare.py: the stored verdicts of both sides after the full run, test by test; every file that differs, fails or has none gets three plain Vitest runs of its own, in stable's clone."""
import collections, json, os, subprocess as sp, sys, time
from pathlib import Path as P
O = P('/home/user/compare'); O.mkdir(exist_ok=True); DEADLINE = float(os.environ['DEADLINE'])
def side(s):
    d = json.loads(P(f'/home/user/{s}/out/full.verdicts.json').read_text()); t = collections.defaultdict(dict); clean = lambda n: str(n).replace(f'/home/user/{s}/', '/home/user/X/')
    for project, path, kind, name, outcome in d['keyed']: t[path].setdefault(f'{kind} {clean(name)}', set()).add(outcome)
    known = collections.defaultdict(dict)
    for project, path, kind, name, outcome, validity in d['known']: known[path][f'{kind} {clean(name)}'] = f'{outcome} {validity}'
    return {f[1] for f in d['files']}, {p: {n: sorted(o) for n, o in x.items()} for p, x in t.items()}, known
(fs, ts, ks), (fb, tb, kb) = side('S'), side('B'); why = {}
for p in sorted(fs | fb):
    r = []
    if p not in fs or p not in fb: r.append('listed by one side only')
    if p not in ts: r.append('stable has no result')
    if p not in tb: r.append('beta has no result')
    if p in ts and p in tb and ts[p] != tb[p]: r.append('results differ')
    if ks.get(p) != kb.get(p): r.append('known states differ')
    if any(o != ['pass'] and 'skip' not in str(o) for t in (ts, tb) for o in t.get(p, {}).values()): r.append('a result that is not a pass')
    if r: why[p] = r
def diff(p): return {n: dict(stable=ts.get(p, {}).get(n), beta=tb.get(p, {}).get(n), stable_known=ks.get(p, {}).get(n), beta_known=kb.get(p, {}).get(n)) for n in sorted({*ts.get(p, {}), *tb.get(p, {}), *ks.get(p, {}), *kb.get(p, {})}) if ts.get(p, {}).get(n) != tb.get(p, {}).get(n) or ks.get(p, {}).get(n) != kb.get(p, {}).get(n) or 'fail' in str(ts.get(p, {}).get(n)) + str(tb.get(p, {}).get(n))}
print(json.dumps(dict(files_stable=len(fs), files_beta=len(fb), with_result_stable=len(ts), with_result_beta=len(tb), tests_stable=sum(map(len, ts.values())), tests_beta=sum(map(len, tb.values())), to_check=len(why), kinds=collections.Counter(x for r in why.values() for x in r))), flush=True)
rows = []
for p, r in why.items():
    row = dict(file=p, why=r, tests=diff(p), plain=[]); rows.append(row)
    for n in range(3):
        if time.time() > DEADLINE: row['plain'].append('no time'); continue
        f = O / 'one.json'; f.unlink(missing_ok=True); t = time.time()
        q = sp.run(['pnpm', 'exec', 'vitest', 'run', p, '--reporter=json', f'--outputFile={f}'], cwd='/home/user/S/w', capture_output=True, text=True, timeout=900)
        d = json.loads(f.read_text()) if f.exists() else {}
        row['plain'].append(dict(rc=q.returncode, seconds=round(time.time() - t, 1), tests=dict(collections.Counter(a['status'] for x in d.get('testResults', []) for a in x['assertionResults'])), failed=[a['fullName'] for x in d.get('testResults', []) for a in x['assertionResults'] if a['status'] == 'failed'], tail='' if q.returncode == 0 else (q.stdout + q.stderr)[-800:]))
    print(json.dumps(row)[:3000], flush=True)
(O / 'compare.json').write_text(json.dumps(rows, indent=1)); print('COMPARE-DONE')

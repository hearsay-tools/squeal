"""report.py <results>: one table per round (cells/<round>-<label>/), then the rounds side by side."""
import json, sys, statistics as st
from pathlib import Path
CL = [('1', 1, 1), ('2-7', 2, 7), ('8-25', 8, 25)]
rows = {}
for d in sorted(Path(sys.argv[1]).rglob('cell.json')):
    c = json.loads(d.read_text()); e = []
    for f in sorted(d.parent.glob('session-wt*.jsonl')):
        e += [j for j in map(json.loads, f.read_text().splitlines()) if j['kind'] == 'step' and j['type'] in ('benign', 'break', 'fix')]
    r = dict(n=len(e), wrong=sum(bool(x['wrong']) for x in e), late=sum(x['verdictMs'] > 60500 or bool(x['late']) for x in e), cut=sum(bool(x['late']) for x in e))
    for name, a, b in CL:
        v = [x['verdictMs'] / 1000 for x in e if a <= x['reach'] <= b]
        r[name] = (len(v), st.median(v), max(v)) if v else None
    p = [(x['pushMs'] or 9e9) / 1000 for x in e if x['type'] == 'break']; r['alert'] = (len(p), st.median(p), max(p)) if p else None
    git = ((c.get('exits') or {}).get('us:git') or 0) / 1e6
    r.update(cpu=c.get('cpu'), git=git, steal=c.get('steal'), idle=c.get('idle'), secs=c.get('sessionS'), full=c['phases'].get('runAllMs', 0) / 1000, err=c['errors'])
    rows[(d.parent.parent.name + '/' + d.parent.name.split('_')[0], c['label'])] = r
def t(x): return '-' if not x else f'{x[1]:.1f} / {x[2]:.0f} ({x[0]})'
print('| Round | Version | In 60 s | Wrong | 1 file | 2-7 | 8-25 | Alert | Daemon | Tests | Git | Steal | Idle | Sessions | Full run |\n' + '|---' * 15 + '|')
for (rd, l), r in rows.items():
    c = r['cpu'] or dict(daemonS=0, childrenS=0)
    print(f"| {rd} | {l} | {r['n'] - r['late']} of {r['n']} | {r['wrong']} | {t(r['1'])} | {t(r['2-7'])} | {t(r['8-25'])} | {t(r['alert'])} | {c['daemonS']:.0f} | {c['childrenS'] - r['git']:.0f} | {r['git']:.0f} | {100 * (r['steal'] or 0):.1f} % | {100 * (r['idle'] or 0):.1f} % | {r['secs'] or 0:.0f} | {r['full']:.0f} |")
    if r['err']: print('ERRORS', rd, l, r['err'])

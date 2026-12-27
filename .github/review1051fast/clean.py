"""50 unchanged linked-install starts per shipping binary, alternating sides."""
import json,statistics,traceback
from probe import *
fixtures=[];count=2 if PHASE=='pilot' else 50
try:
    fixtures=[Fixture(side) for side in ['base','head','stable']]
    for f in fixtures:f.clean_setup()
    for n in range(count):
        for f in fixtures if n%2==0 else list(reversed(fixtures)):f.clean_round(n)
except Exception as e:save(dict(type='error',error=str(e),error_trace=traceback.format_exc()))
finally:
    for f in fixtures:f.close()
rows=[r for r in ROWS if r['type']=='unchanged'];figures={}
for side in ['base','head','stable']:
    group=[r for r in rows if r['side']==side];times={}
    for name in ['start','status']:
        v=sorted(r[name]['seconds'] for r in group);times[name]=dict(n=len(v),median=statistics.median(v) if v else None,p95=v[min(len(v)-1,int(.95*len(v)))] if v else None)
    figures[side]=dict(n=len(group),unknown=sum(not r['match'] for r in group),reruns=sum(r['end_executions']!=r['expected_executions'] or r['end_snapshot']['runs']!=r['expected_runs'] for r in group),times=times)
ok=len(rows)==count*3 and not any(r['type']=='error' for r in ROWS) and figures['head']['unknown']==figures['head']['reruns']==0
save(dict(type='summary',expected=count*3,observed=len(rows),figures=figures,match=ok));raise SystemExit(0 if ok else 1)

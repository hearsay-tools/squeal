"""Summarize downloaded artifacts without preserving host paths or hook text."""
import csv,json,pathlib,statistics,sys
source=pathlib.Path(sys.argv[1])
output=pathlib.Path(sys.argv[2])
output.mkdir(parents=True,exist_ok=True)
samples=[];counters=[]
for p in source.glob('*/samples.jsonl'):
    for line in p.open():
        x=json.loads(line)
        x['artifact']=p.parent.name
        samples.append(x)
for p in source.glob('*/counter.jsonl'):
    counters.extend(json.loads(line) for line in p.open())

def upper(xs):
    xs=sorted(x for x in xs if x is not None)
    return xs[len(xs)//2] if xs else None

def midpoint(xs):
    xs=[x for x in xs if x is not None]
    return statistics.median(xs) if xs else None

fields=['group','runner','scenario','side','round','ok','ms','current_ms','failure_to_edit_ms','survivors','survivors_5s','restart_raced','change_phase','first_fail_messages','later_check_messages']
with (output/'timings.csv').open('w') as f:
    w=csv.DictWriter(f,fieldnames=fields,lineterminator='\n');w.writeheader()
    for x in sorted(samples,key=lambda x:(x['runner'],x['group'],x['scenario'],x['side'],x['round'])):
        row={k:x.get(k) for k in ['group','runner','scenario','side','round','ok','ms']}
        after=[m for m in x.get('messages',[]) if m['at']>=x.get('editAt',float('inf'))]
        row.update(current_ms=x.get('currentAt',x.get('editAt',0))-x.get('editAt',0),failure_to_edit_ms=x.get('editAt',0)-x.get('failureAt',0),survivors=len(x.get('survivors',[])),survivors_5s=len(x.get('survivorsAfterFiveSeconds',[])),restart_raced=bool(x.get('restartRace')),change_phase=x.get('changePhase'),first_fail_messages=sum('first-'+f"{x['group']}-{x['scenario']}-{x['round']}-{x['side']}" in m['text'] and m['at']<x.get('editAt',0) for m in x.get('messages',[])),later_check_messages=sum(sum(l.startswith(('PASS  ','FAIL  ','RESOLVED  ')) for l in m['text'].splitlines()) for m in after))
        w.writerow(row)

summary=[]
for runner in ['pytest','node-test','jest']:
    for group in ['A','B','C']:
        for scenario in sorted({s['scenario'] for s in samples if s['runner']==runner and s['group']==group}):
            cell={'runner':runner,'group':group,'scenario':scenario}
            xs=[s for s in samples if all(s.get(k)==v for k,v in cell.items())]
            for side in ['base','head']:
                ys=[s for s in xs if s['side']==side]
                cell[side]={'n':len(ys),'ok':sum(bool(s.get('ok')) for s in ys),'timed':sum(s.get('ms') is not None for s in ys),'upper_median_ms':upper([s.get('ms') for s in ys]),'midpoint_ms':midpoint([s.get('ms') for s in ys]),'restart_races':sum(bool(s.get('restartRace')) for s in ys),'changes_before':sum(s.get('changePhase')=='before' for s in ys),'changes_after':sum(s.get('changePhase')=='after' for s in ys)}
            cell['counter_hits']=sum(c['hits'] for c in counters if all(c.get(k)==v for k,v in cell.items() if k in ['runner','group','scenario']))
            cell['errors']=[{'side':s['side'],'round':s['round'],'error':(s.get('error') or '').splitlines()[0]} for s in xs if not s.get('ok')]
            summary.append(cell)
(output/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
lines=['| Runner | Case | Base n/ok | Head n/ok | Upper median, base/head ms | Midpoint, base/head ms | Hits |','| --- | --- | --- | --- | --- | --- | --- |']
for c in summary:
    b,h=c['base'],c['head']
    lines.append(f"| {c['runner']} | {c['group']}/{c['scenario']} | {b['n']}/{b['ok']} | {h['n']}/{h['ok']} | {b['upper_median_ms']} / {h['upper_median_ms']} | {b['midpoint_ms']} / {h['midpoint_ms']} | {c['counter_hits']} |")
(output/'table.md').write_text('\n'.join(lines)+'\n')
print(json.dumps({'cells':len(summary),'base':sum(c['base']['n'] for c in summary),'head':sum(c['head']['n'] for c in summary),'diagnostic':sum(s['side']=='counted' for s in samples),'failed_trials':sum(not s.get('ok') for s in samples),'counter_cells':len(counters)}))

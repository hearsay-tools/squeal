"""Hold the real runner host; change packages after startup's fingerprint."""
from probe import *
from installs import setup,install
from seams_common import held_host
fixtures=[]
try:
    fixtures=[(f,shared,held_host(f)) for f,shared in [setup(s) for s in ['base','head','stable']]]
    for n in range(2 if PHASE=='pilot' else 10):
        for f,shared,hold in fixtures if n%2==0 else list(reversed(fixtures)):
            try:
                install(shared,1);f.seed();time.sleep(1);f.stop();hold.touch()
                began=len(f.calls);start=f.cli('start');before=f.snapshot()
                install(shared,2+n);changed=time.monotonic();observed=[]
                for at in [0,.2,1,3,5]:
                    time.sleep(max(0,at-(time.monotonic()-changed)))
                    s=f.cli('status','--json');observed.append(dict(at=time.monotonic()-changed,call=s,wrong=stale_pass(s),snapshot=f.snapshot()))
                wait=f.cli('status','--wait','200','tests/t00.test.mjs','--json')
                stored=f.snapshot();count=f.counts();plain=f.plain()
                hold.unlink();released=time.monotonic()-changed
                settled=f.cli('status','--wait','20000','tests/t00.test.mjs','--json',timeout=30)
                time.sleep(max(0,35-(time.monotonic()-changed)))
                after35=f.cli('status','--json')
                save(dict(type='post-fingerprint-edit',side=f.side,round=n,start=start,before=before,observed=observed,wait=wait,wait_wrong=stale_pass(wait),stored=stored,executions_before_plain=count,plain=plain,oracle_ok=plain['valid'] and len(plain['failed'])==5,released_at=released,settled=settled,after35=after35,settled_wrong=settled['code']==0 or stale_pass(after35),calls=f.calls[began:]))
            except Exception as e:save(dict(type='error',side=f.side,round=n,error=str(e),error_trace=traceback.format_exc()))
            finally:
                if hold.exists():hold.unlink()
except Exception as e:save(dict(type='error',error=str(e),error_trace=traceback.format_exc()))
finally:
    for f,shared,hold in fixtures:
        if hold.exists():hold.unlink()
        f.close()
rows=[r for r in ROWS if r['type']=='post-fingerprint-edit'];head_only=[]
for r in rows:
    if r['side']=='head' and (r['wait_wrong'] or any(o['wrong'] for o in r['observed'])):
        peers=[p for p in rows if p['round']==r['round'] and p['side'] in ['base','stable']]
        if not any(p['wait_wrong'] or any(o['wrong'] for o in p['observed']) for p in peers):head_only.append(dict(case='post-fingerprint-edit',round=r['round']))
summary=dict(type='summary',n=len(rows),expected=3*(2 if PHASE=='pilot' else 10),errors=sum(r['type']=='error' for r in ROWS),head_only=head_only,figures=[dict(side=r['side'],round=r['round'],wrong=[x['at'] for x in r['observed'] if x['wrong']],wait_wrong=r['wait_wrong'],settled_wrong=r['settled_wrong'],oracle_ok=r['oracle_ok']) for r in rows])
summary['match']=summary['n']==summary['expected'] and not summary['errors'] and not head_only and all(r['oracle_ok'] and not r['settled_wrong'] for r in rows if r['side']=='head')
save(summary);raise SystemExit(0 if summary['match'] else 1)

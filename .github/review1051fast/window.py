"""Hold the real runner host; change packages after startup's fingerprint."""
import json,time,traceback
from probe import *
from installs import setup,install
fixtures=[]
try:
    for side in ['base','head','stable']:
        f,shared=setup(side);fixtures.append(f)
        hold=f.dir/'host.hold';host=f.dir/'host.mjs';real=f.host
        host.write_text("import fs from'node:fs';while(fs.existsSync("+json.dumps(str(hold))+"))await new Promise(r=>setTimeout(r,10));process.argv[1]="+json.dumps(str(real))+";await import("+json.dumps(str(real))+");")
        f.env['SQUEAL_RUNNER_HOST']=str(host)
        f.seed();time.sleep(1);f.stop();hold.touch()
        began=len(f.calls);start=f.cli('start');before=f.snapshot()
        install(shared,2);changed=time.monotonic();observed=[]
        for at in [0,.2,1,3,5]:
            time.sleep(max(0,at-(time.monotonic()-changed)))
            s=f.cli('status','--json');observed.append(dict(at=time.monotonic()-changed,call=s,wrong=stale_pass(s),snapshot=f.snapshot()))
        wait=f.cli('status','--wait','200','tests/t00.test.mjs','--json')
        stored=f.snapshot();count=f.counts();plain=f.plain()
        hold.unlink();settled=f.cli('status','--wait','20000','tests/t00.test.mjs','--json')
        save(dict(type='post-fingerprint-edit',side=side,start=start,before=before,observed=observed,wait=wait,wait_wrong=stale_pass(wait),stored=stored,executions_before_plain=count,plain=plain,oracle_ok=plain['valid'] and len(plain['failed'])==5,settled=settled,calls=f.calls[began:]))
except Exception as e:save(dict(type='error',error=str(e),error_trace=traceback.format_exc()))
finally:
    for f in fixtures:
        hold=f.dir/'host.hold'
        if hold.exists():hold.unlink()
        f.close()
rows=[r for r in ROWS if r['type']=='post-fingerprint-edit'];save(dict(type='summary',n=len(rows),errors=sum(r['type']=='error' for r in ROWS),figures=[dict(side=r['side'],wrong=[x['at'] for x in r['observed'] if x['wrong']],wait_wrong=r['wait_wrong'],oracle_ok=r['oracle_ok']) for r in rows]))

"""Bound the post-start package-edit window, including broken and hung hosts."""
from probe import *
from installs import setup,install
from seams_common import held_host,fake_vitest,both_runners

MODE=GROUP
if MODE=='large':os.environ['PROBE_FILLER']='1970'
cpus=sorted(os.sched_getaffinity(0));os.sched_setaffinity(0,cpus[:2])


def current_pass(r,total):
    d=parsed(r)
    return d.get('testFileCounts',{}).get('current')==total and d.get('knownFailureCounts',{}).get('current')==0




def checkpoint(f,target,changed,total):
    time.sleep(max(0,target-(time.monotonic()-changed)))
    payload=dict(cwd=str(f.root),session_id='r1051fast-'+f.side,tool_name='Edit',tool_input={'file_path':str(f.root/'node_modules/review-dep/index.js')},tool_response={'ok':True},source='resume')
    queries=[(['status'],None),(['status','--json'],None),(['status','--wait','200','tests/t00.test.mjs','--json'],None)]
    for phase,event in [('post-tool-use','PostToolUse'),('stop','Stop')]:
        queries.append((['hook','codex',phase],json.dumps(dict(payload,hook_event_name=event))))
    def read(q):
        if f.side=='stable' and q[0][0]=='hook':
            args=['node','--disable-warning=ExperimentalWarning',W/'stable/plugins/codex/seed/dist'/f'{q[0][-1]}.mjs']
            result=call(args,f.root,dict(f.env,PLUGIN_ROOT=str(W/'stable/plugins/codex/seed'),PLUGIN_DATA=str(f.dir/'plugin-data')),stdin=q[1],timeout=12)
            f.calls.append(result)
            return result
        return f.cli(*q[0],stdin=q[1],timeout=12)
    with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
        calls=list(pool.map(read,queries))
    return dict(target=target,at=time.monotonic()-changed,calls=calls,old_pass=current_pass(calls[1],total),wait_exit=calls[2]['code'],snapshot=f.snapshot())


fixtures=[]
try:
    for side in ['base','head','stable']:
        f,shared=setup(side);hold=held_host(f) if MODE in ['hang','hang-two'] else None
        runner=fake_vitest(f,shared) if MODE=='broken' else None
        if MODE=='hang-two':both_runners(f)
        fixtures.append((f,shared,hold,runner))
    count=2 if PHASE=='pilot' else 5
    shard=int(os.environ.get('PROBE_SHARD','0'))
    for n in range(shard*count,(shard+1)*count):
        for f,shared,hold,runner in fixtures if n%2==0 else list(reversed(fixtures)):
            try:
                install(shared,1)
                if runner:(runner[0]/'package.json').write_text(runner[1])
                f.seed();time.sleep(1);f.stop()
                if hold:hold.touch()
                began=len(f.calls);start=f.cli('start');before=f.snapshot()
                install(shared,2+n)
                if runner:
                    (runner[0]/'broken.mjs').write_text("throw Error('REVIEW_HALF_INSTALLED_VITEST');")
                    manifest=json.loads(runner[1]);manifest['version']='9999.0.0';manifest['exports']={'.':'./broken.mjs','./node':'./broken.mjs','./runners':'./broken.mjs','./config':'./broken.mjs'}
                    (runner[0]/'package.json').write_text(json.dumps(manifest))
                    (shared/'.package-lock.json').write_text(json.dumps(dict(packages={'node_modules/review-dep':{'version':f'{2+n}.0.0'},'node_modules/vitest':{'version':'9999.0.0'}})))
                changed=time.monotonic();observed=[];total=31 if MODE=='hang-two' or MODE=='broken' and RUNNER=='nodeTest' else 30
                if MODE in ['normal','large']:
                    while time.monotonic()-changed<36:
                        s=f.cli('status','--json',timeout=6);old=current_pass(s,total)
                        observed.append(dict(at=time.monotonic()-changed,call=s,old_pass=old))
                        if not old:break
                        time.sleep(.025)
                    no_old_at=observed[-1]['at'] if observed and not observed[-1]['old_pass'] else None
                else:
                    for target in ([5,35,60] if MODE=='broken' else [35,90]):observed.append(checkpoint(f,target,changed,total))
                    no_old_at=None
                snap=f.snapshot();count=f.counts();plain=f.plain()
                import_check=call(['node','--input-type=module','-e',"await import('vitest/node')"],f.root,f.env) if runner else None
                oracle=plain['command']['code']==1 and (bool(import_check and import_check['code']==1 and 'REVIEW_HALF_INSTALLED_VITEST' in import_check['err']) if runner else plain['valid'] and len(plain['failed'])==5)
                if hold:hold.unlink()
                if runner:(runner[0]/'package.json').write_text(runner[1])
                settled=f.cli('status','--wait','20000','tests/t00.test.mjs','--json',timeout=30)
                save(dict(type='lag',side=f.side,case=MODE,round=n,cpus=cpus[:2],tracked_files=len(f.git('ls-files')['out'].splitlines()),start=start,before=before,observed=observed,no_old_at=no_old_at,snapshot=snap,executions_before_plain=count,plain=plain,import_check=import_check,oracle_ok=oracle,settled=settled,calls=f.calls[began:]))
            except Exception as e:save(dict(type='error',side=f.side,case=MODE,round=n,error=str(e),error_trace=traceback.format_exc(),calls=f.calls))
            finally:
                if hold and hold.exists():hold.unlink()
                if runner:(runner[0]/'package.json').write_text(runner[1])
except Exception as e:save(dict(type='error',case=MODE,error=str(e),error_trace=traceback.format_exc()))
finally:
    for f,shared,hold,runner in fixtures:
        if hold and hold.exists():hold.unlink()
        if runner:(runner[0]/'package.json').write_text(runner[1])
        f.close()
rows=[r for r in ROWS if r['type']=='lag'];head_only=[];figures={}
for side in ['base','head','stable']:
    group=[r for r in rows if r['side']==side];v=[r['no_old_at'] for r in group if r['no_old_at'] is not None]
    figures[side]=dict(n=len(group),latency=dict(n=len(v),median=statistics.median(v) if v else None,maximum=max(v) if v else None),late=[dict(round=r['round'],at=o['at'],target=o.get('target')) for r in group for o in r['observed'] if o['at']>=35 and o['old_pass']])
for r in rows:
    if r['side']=='head':
        for o in r['observed']:
            if o['at']>=35 and o['old_pass']:
                base=next((p for p in rows if p['round']==r['round'] and p['side']=='base'),None)
                if base and not any(b['old_pass'] for b in base['observed'] if b.get('target')==o.get('target')):head_only.append(dict(case=MODE,round=r['round'],target=o.get('target'),at=o['at']))
summary=dict(type='summary',n=len(rows),expected=3*(2 if PHASE=='pilot' else 5),errors=sum(r['type']=='error' for r in ROWS),bad_oracles=sum(not r['oracle_ok'] for r in rows),head_only=head_only,figures=figures)
summary['match']=summary['n']==summary['expected'] and not summary['errors'] and not summary['bad_oracles'] and not head_only;save(summary);raise SystemExit(0 if summary['match'] else 1)

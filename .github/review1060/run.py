"""Alternate exact-source test executables; preserve base failures and raw exits."""
import json,os,pathlib,re,subprocess,time
W=pathlib.Path.cwd();OUT=W/'evidence'/'api';OUT.mkdir(parents=True,exist_ok=True)
ROUNDS=int(os.environ.get('REVIEW_ROUNDS','2'));GROUP=os.environ['REVIEW_GROUP'];ROWS=[]
def run(side,case,round,kind,test,ignored=False):
    env=dict(os.environ,SQUEAL_NODE=str(pathlib.Path(subprocess.check_output(['which','node'],text=True).strip())),REVIEW_ROUNDS='1',REVIEW_CASE=case)
    exe=W/'releases'/side/(kind+'-proof');args=[str(exe),test,'--exact','--nocapture','--test-threads=1']
    if ignored:args+=['--include-ignored']
    witness=None
    if case=='full-cache':
        path=pathlib.Path(os.environ['REVIEW_FULL_DISK'])/'independent-write-witness'
        try:
            with path.open('wb',buffering=0)as f:f.write(b'x'*4096)
            witness=dict(errno=None,unexpected_write=True)
        except OSError as e:witness=dict(errno=e.errno,error=str(e))
        assert witness['errno']==28,witness
    start=time.monotonic()
    try:
        p=subprocess.run(args,cwd=W/'subject/rust',env=env,capture_output=True,text=True,timeout=100)
        code,out,err=p.returncode,p.stdout,p.stderr
    except subprocess.TimeoutExpired as e:code,out,err=124,str(e.stdout or ''),str(e.stderr or '')
    values=[]
    for line in out.splitlines():
        if 'REVIEW_ROW=' in line:
            try:values.append(json.loads(line.split('REVIEW_ROW=',1)[1]))
            except ValueError:pass
    row=dict(full_disk_witness=witness,side=side,case=case,round=round,source=(W/'releases'/side/'source-sha.txt').read_text().strip(),args=args,code=code,seconds=time.monotonic()-start,out=out,err=err,rows=values)
    ROWS.append(row);(OUT/f'{len(ROWS):03d}.json').write_text(json.dumps(row,indent=2));print(json.dumps(row),flush=True)
    return row
for n in range(ROUNDS):
    for side in ['base','head'] if n%2==0 else ['head','base']:
        if GROUP=='engine':
            for case in ['two-lanes','one-connection']:run(side,case,n,'engine','remote::routing::lanes::review_proof::review_dropped_lanes',True)
        elif GROUP=='machine':
            run(side,'replacement',n,'remote','lane::daemon::review_proof::review_real_replacement_during_connect')
            run(side,'full-cache',n,'remote','lane::daemon::review_full_cache::review_full_machine_cache_never_runs')
summary=dict(expected=ROUNDS*2*2,rows=len(ROWS),head_bad=[dict(case=r['case'],round=r['round'],code=r['code'],rows=len(r['rows'])) for r in ROWS if r['side']=='head'and(r['code']!=0 or len(r['rows'])!=1)],base_bad=[dict(case=r['case'],round=r['round'],code=r['code'],rows=len(r['rows'])) for r in ROWS if r['side']=='base'and(r['code']!=0 or len(r['rows'])!=1)])
(OUT/'summary.json').write_text(json.dumps(summary,indent=2));print(json.dumps(summary),flush=True);raise SystemExit(bool(summary['head_bad'] or summary['rows']!=summary['expected']))

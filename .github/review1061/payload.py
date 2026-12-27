"""Kill an actual payload producer with a real, deliberately incomplete write on disk."""
from common import *
import base64,traceback
CPUS=sorted(os.sched_getaffinity(0))[:2];os.sched_setaffinity(0,CPUS)
ROUNDS=2 if os.environ.get('REVIEW_PHASE','pilot')=='pilot'else 5

def one(side,n):
 f=Fixture(side)
 try:
  source=SOURCE+'\n'.join('export function spare'+str(i)+'(x){if(x===0)return 0;if(x===1)return 1;if(x===2)return 2;return 3}\n[0,1,2,3].forEach(spare'+str(i)+');'for i in range(5000))+'\n';f.put('subject.js',source)
  config=json.loads((f.root/'squeal.config.json').read_text());config['complexity']['maxFileBytes']=5000000;f.put('squeal.config.json',json.dumps(config))
  gate=f.dir/'partial-write.json';f.env.update(LD_PRELOAD=str(W/'review-hold-write.so'),REVIEW_WRITE_GATE=str(gate),REVIEW_WRITE_SCOPE=str(f.dir))
  start=f.cli('start');assert start['code']==0,start
  (f.dir/'hold').unlink(missing_ok=True);f.full()
  found=f.until(lambda:gate.exists()and gate.stat().st_size>0,30);assert found,'no real coverage write reached the external gate'
  info=json.loads(gate.read_text());partial=pathlib.Path(info['path']).read_bytes();parse_error=None
  try:json.loads(partial)
  except (ValueError,UnicodeDecodeError)as e:parse_error=str(e)
  assert parse_error and info['written']<info['requested'],dict(info=info,bytes=len(partial),parse_error=parse_error)
  executions=f.executions();producers=[r for r in executions if r['pid']==info['pid']];assert producers,dict(info=info,executions=executions)
  before=f.snap();killed_at=int(time.time()*1000)
  os.kill(info['pid'],signal.SIGKILL);stop=f.cli('stop',timeout=20);checkpoint=f.collect();after=f.snap()
  killed_files=sorted(set(r['file']for r in producers));runids={r['id']for r in after['runs']if r['started_at']<=killed_at<=r['ended_at']and any(name in r['test_files']for name in killed_files)}
  killed_results=[r for r in after['results']if r['test_path']in killed_files and r['run_id']in runids and r['kind']=='file'and r['outcome']=='pass']
  saved={r['key']for r in after['results']};orphan=[r['key']for r in after['coverage']if r['key']not in saved]
  keys={r['key']for r in after['results']if r['test_path']in killed_files and r['run_id']in runids};records=[r for r in after['coverage']if r['key']in keys]
  crap_fail=[r for r in after['states']if r['measure']=='crap'and r['outcome']=='fail']
  bad=bool(killed_results or orphan or records or crap_fail)
  save(dict(type='payload-kill',side=side,round=n,source=(W/'releases'/side/'source-sha.txt').read_text().strip(),cpus=CPUS,start=start,gate=info,payload_bytes=len(partial),partial_base64=base64.b64encode(partial).decode(),parse_error=parse_error,killed_at=killed_at,killed_files=killed_files,running_ids=sorted(runids),before=before,after=after,executions=executions,stop=stop,checkpoint=checkpoint,killed_results=killed_results,orphan_records=orphan,killed_records=records,crap_failures=crap_fail,bad=bad,calls=f.calls))
 except Exception:save(dict(type='error',side=side,round=n,error=traceback.format_exc(),calls=f.calls))
 finally:f.close()
for n in range(ROUNDS):
 for side in ['base','head']if n%2==0 else['head','base']:one(side,n)
rows=[r for r in ROWS if r['type']=='payload-kill'];summary=dict(type='summary',n=len(rows),expected=2*ROUNDS,errors=sum(r['type']=='error'for r in ROWS),bad=sum(r['bad']for r in rows));summary['match']=summary['n']==summary['expected']and not summary['errors']and not summary['bad'];save(summary);raise SystemExit(not summary['match'])

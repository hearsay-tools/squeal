"""Run a two-file checkpoint; cut it after one file ends, then compare full evidence."""
from common import *
import traceback
PHASE=os.environ.get('REVIEW_PHASE','pilot');GROUP=os.environ.get('REVIEW_GROUP','edit')
CPUS=sorted(os.sched_getaffinity(0))[:2];os.sched_setaffinity(0,CPUS)
ROUNDS=(2 if PHASE=='pilot'else 20)if GROUP=='edit'else(2 if PHASE=='pilot'else 5)

def one(side,n):
 f=Fixture(side)
 try:
  (f.dir/'hold').unlink(missing_ok=True)
  start=f.cli('start');assert start['code']==0,start
  warm=f.cli('run','--all','--wait','60000',timeout=75);assert warm['code']==0,warm
  assert f.until(lambda:len(f.snap()['coverage'])>=2), 'warm coverage not saved'
  warm_state=f.snap()
  for name in ['a.test.mjs-end','a.test.mjs-open','b.test.mjs-end','b.test.mjs-open']:(f.dir/name).unlink(missing_ok=True)
  (f.dir/'hold').touch();f.put('subject.js',SOURCE)
  ready=f.until(lambda:(f.dir/'a.test.mjs-end').exists()and(f.dir/'b.test.mjs-open').exists());assert ready,'the two files did not overlap'
  active=f.snap();active_status=f.cli('status','--json');delay=[0,.025,.05,.1,.2][n%5];time.sleep(delay)
  moment=time.monotonic();changed_at=int(time.time()*1000)
  if GROUP=='own-source':f.put('subject.js',SOURCE.replace('OLD','NEW'))
  if GROUP in ['edit','own-source']:f.put('b.test.mjs',f.test('b',False)+'// edited after the other file ended\n')
  stop=None;pid=None
  if GROUP=='stop':stop=f.cli('stop')
  elif GROUP=='daemon-kill':
   pid=f.daemon_pid();assert pid,'no own daemon pid';os.kill(pid,signal.SIGKILL)
  else:
   changed_seen=f.until(lambda:current_key(f.snap(),'b.test.mjs')!=current_key(active,'b.test.mjs'),20)
   assert changed_seen,'edited key was not observed while the old run was held'
   if RUNNER=='vitest'and GROUP=='edit':
    cut_seen=f.until(lambda:any('a.test.mjs'in r['test_files']and'b.test.mjs'in r['test_files']and r['started_at']<=changed_at<=r['ended_at']for r in f.snap()['runs']),20)
    assert cut_seen,'the stale held Vitest file did not cause its old shared run to end'
   else:time.sleep(.15)
  (f.dir/'hold').unlink(missing_ok=True)
  checkpoint=f.collect()
  named=None
  if GROUP in ['edit','own-source']:named=f.cli('status','--wait','20000','a.test.mjs',timeout=25)
  before=f.snap();by=time.monotonic()+8
  while GROUP in ['edit','own-source','stop']and time.monotonic()<by:
   key=current_key(before,'a.test.mjs');covered=record(before,key)
   crap=[r for r in before['states']if r['path']=='subject.js'and r['measure']=='crap'and r['blob']==blob((f.root/'subject.js').read_text())]
   if covered and crap:break
   time.sleep(.05);before=f.snap()
  executions=f.executions();shared=[r for r in before['runs']if 'a.test.mjs'in r['test_files']and'b.test.mjs'in r['test_files']and r['started_at']<=changed_at and r['ended_at']>=changed_at];shared_run=bool(shared)
  if GROUP not in ['daemon-kill','stop']:assert shared_run,dict(reason='files did not share the cut run',active=active,before=before,executions=executions)
  else:assert json.loads(active_status['out'])['testFilesByPhase']['running']==2,active_status
  key=current_key(before,'a.test.mjs');covered=record(before,key)
  accepted=any(r['test_path']=='a.test.mjs'and r['key']==key and r['outcome']=='pass'for r in before['results'])
  faults=integrity(before,executions)
  run_logs=[]
  for run in shared:
   at=pathlib.Path(run['log_dir'])
   run_logs.append(dict(id=run['id'],files={str(q.relative_to(at)):q.read_text(errors='replace')for q in at.rglob('*')if q.is_file()and q.suffix in ['.json','.log']and q.stat().st_size<1000000}))
  captured=len(executions);plain=f.plain();plain_events=f.executions()[captured:]
  oracle_ok=plain['code']==0 and set(x['file']for x in plain_events if x['phase']=='end')=={'a.test.mjs','b.test.mjs'}and all(x['values']==[0,1,2,3]for x in plain_events)
  if GROUP in ['stop','daemon-kill']:f.cli('start')
  reference_run=f.cli('run','--all','--force','--wait','60000',timeout=75)
  reference=f.snap();by=time.monotonic()+8
  while time.monotonic()<by:
   reference=f.snap();refkey=current_key(reference,'a.test.mjs')
   if all(record(reference,current_key(reference,path))for path in ['a.test.mjs','b.test.mjs'])and any(r['measure']=='crap'and r['blob']==blob((f.root/'subject.js').read_text())for r in reference['states']):break
   time.sleep(.05)
  faults+=integrity(reference,f.executions())
  refkey=current_key(reference,'a.test.mjs');refrecord=record(reference,refkey)
  first_source=next((x for x in covered['sources']if x['path']=='subject.js'),None)if covered else None
  reference_source=next((x for x in refrecord['sources']if x['path']=='subject.js'),None)if refrecord else None
  same_coverage=first_source==reference_source if first_source is not None else False
  first_crap=[{k:r[k]for k in ['path','measure','outcome','value','threshold','blob']}for r in before['states']if r['path']=='subject.js'and r['measure']=='crap']
  reference_crap=[{k:r[k]for k in ['path','measure','outcome','value','threshold','blob']}for r in reference['states']if r['path']=='subject.js'and r['measure']=='crap']
  record_comparisons=[]
  for path in ['a.test.mjs','b.test.mjs']:
   kept=record(before,current_key(before,path));ref=record(reference,current_key(reference,path))
   if kept is None:continue
   old=next((src for src in kept['sources']if src['path']=='subject.js'),None)
   new=next((src for src in ref['sources']if src['path']=='subject.js'),None)if ref else None
   record_comparisons.append(dict(file=path,key=kept['key'],match=old is not None and old==new,source=old,reference=new))
  same_crap=first_crap==reference_crap
  missing=GROUP in ['edit','own-source']and accepted and covered is None
  head_bad=bool(any(not item['match']for item in record_comparisons)or faults or missing or not oracle_ok or not refrecord or reference_run['code']!=0 or (GROUP=='edit'and covered is not None and (not same_coverage or not same_crap)))
  save(dict(type='cut',side=side,case=GROUP,round=n,source=(W/'releases'/side/'source-sha.txt').read_text().strip(),cpus=CPUS,start=start,delay=delay,changed_at=changed_at,overlap=ready,shared_run=shared_run,shared_runs=shared,run_logs=run_logs,warm=warm,warm_state=warm_state,active=active,active_status=active_status,checkpoint=checkpoint,stop=stop,killed_pid=pid,named=named,seconds_until_snapshot=time.monotonic()-moment,before=before,executions=executions,key=key,accepted=accepted,has_record=covered is not None,integrity_faults=faults,plain=plain,plain_events=plain_events,oracle_ok=oracle_ok,reference_run=reference_run,reference=reference,reference_key=refkey,reference_has_record=refrecord is not None,same_coverage=same_coverage,same_crap=same_crap,record_comparisons=record_comparisons,first_crap=first_crap,reference_crap=reference_crap,head_bad=head_bad,calls=f.calls))
 except Exception:
  save(dict(type='error',side=side,case=GROUP,round=n,error=traceback.format_exc(),active=locals().get('active'),before=locals().get('before'),calls=f.calls))
 finally:f.close()
for n in range(ROUNDS):
 for side in ['base','head']if n%2==0 else['head','base']:one(side,n)
rows=[r for r in ROWS if r['type']=='cut'];summary=dict(type='summary',expected=2*ROUNDS,n=len(rows),errors=sum(r['type']=='error'for r in ROWS),figures={side:dict(n=sum(r['side']==side for r in rows),accepted=sum(r['side']==side and r['accepted']for r in rows),missing_records=sum(r['side']==side and r['accepted']and not r['has_record']for r in rows),bad_oracles=sum(r['side']==side and not r['oracle_ok']for r in rows),integrity_faults=sum(r['side']==side and bool(r['integrity_faults'])for r in rows),bad=sum(r['side']==side and r['head_bad']for r in rows))for side in ['base','head']})
summary['match']=summary['n']==summary['expected']and not summary['errors']and not summary['figures']['head']['bad'];save(summary);raise SystemExit(not summary['match'])

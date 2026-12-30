"""Independent SIGKILL around exact-proof ledger transactions."""
import os,pathlib,subprocess,select,time,signal,tempfile,re,json
out=pathlib.Path(os.environ['PROBE_RESULTS']);out.mkdir(parents=True,exist_ok=True)
binary=os.environ['PROBE_LEDGER_BIN']
with (out/'exact-kills.jsonl').open('w',buffering=1) as log, tempfile.TemporaryDirectory(prefix='review-exact-',dir=os.environ['TMPDIR']) as raw:
 for mode in ['edit','stat','head']:
  for cut in ['before-apply','uncommitted','after-commit','roundtrip']:
   for rep in range(5):
    path=pathlib.Path(raw)/f'{mode}-{cut}-{rep}.sqlite'
    env=dict(os.environ,PROBE_DB=str(path),PROBE_EXACT_MODE=mode,PROBE_EXACT_CUT=cut)
    child=subprocess.Popen([binary,'--exact','ledger::restart::review_exact_cut_child','--ignored','--nocapture'],env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,start_new_session=True)
    transcript='';end=time.monotonic()+70
    try:
     while time.monotonic()<end:
      if not select.select([child.stdout],[],[],max(0,end-time.monotonic()))[0]:break
      line=child.stdout.readline().decode();transcript+=line
      if 'REVIEW_EXACT_READY' in line:break
      if child.poll() is not None:break
     assert 'REVIEW_EXACT_READY' in transcript,transcript
     os.killpg(child.pid,signal.SIGKILL);child.wait(timeout=10)
     r=subprocess.run([binary,'--exact','ledger::restart::review_exact_inspect','--ignored','--nocapture'],env=env,capture_output=True,text=True,timeout=20)
     m=re.search(r'REVIEW_EXACT_INSPECT revision=(\d+) exact=(true|false) raw=(\d+)',r.stdout)
     assert r.returncode==0 and m,(r.stdout,r.stderr)
     seen=m[2]=='true';wanted=cut in ['before-apply','uncommitted']
     assert seen==wanted,(mode,cut,m.groups())
     log.write(json.dumps(dict(mode=mode,cut=cut,rep=rep,signal=child.returncode,revision=int(m[1]),exact=seen,expected_exact=wanted,raw=int(m[3])))+'\n')
    except Exception as error:
     log.write(json.dumps(dict(mode=mode,cut=cut,rep=rep,error=str(error),transcript=transcript))+'\n')
    finally:
     if child.poll() is None:os.killpg(child.pid,signal.SIGKILL);child.wait(timeout=10)

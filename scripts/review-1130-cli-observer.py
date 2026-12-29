#!/usr/bin/python3
"""Pass-through CLI: retain an originally red hook response while observing recovery."""
import hashlib,json,os,pathlib,sqlite3,subprocess,sys,time
context=json.loads(pathlib.Path('/tmp/review-observer-context.json').read_text())
actual=context['actual'];args=sys.argv[1:];cwd=pathlib.Path.cwd();request=sys.stdin.buffer.read() if 'hook' in args else None
trace=context['trace'];rootid=hashlib.sha256(str(cwd.resolve()).encode()).hexdigest()[:16]
def dbrows():
    try:
        common=subprocess.run(['git','rev-parse','--git-common-dir'],capture_output=True,text=True,timeout=2).stdout.strip()
        path=(cwd/common).resolve()/'squeal/store.sqlite'
        with sqlite3.connect(f'file:{path}?mode=ro',uri=True,timeout=.2) as db:
            keys=db.execute("SELECT path,key,revision,pending FROM test_file_keys WHERE worktree_id=? ORDER BY path",[rootid]).fetchall()
            known=db.execute("SELECT c.test_path,s.validity,s.pending_phase,s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.kind='file' ORDER BY c.test_path",[rootid]).fetchall()
            meta=db.execute("SELECT key,value FROM meta WHERE key=? OR key LIKE ? ORDER BY key",['refined.'+rootid,'ledger:'+rootid+'%']).fetchall()
        return dict(keys=keys,known=known,meta=meta)
    except Exception as e:return dict(error=repr(e))
def append(row):
    row.update(version=context['version'],node=context['node'],shard=context['shard'],iteration=context['iteration'])
    raw=(json.dumps(row,sort_keys=True)+'\n').encode();fd=os.open(trace,os.O_WRONLY|os.O_APPEND|os.O_CREAT,0o600)
    try:os.write(fd,raw)
    finally:os.close(fd)
# Existing tests intentionally expect recorded evidence with a stopped/failed runner.
body=(cwd/'z.spec.mjs').read_text() if (cwd/'z.spec.mjs').exists() else ''
kind='Rests' if 'Math.random()' in body else ('Fails' if '90000' in body else 'Other')
observed='hook' in args and ((kind!='Other' and (cwd/'node_modules/one').is_file()) or not body)
if 'hook' in args:append(dict(type='hook-call',kind=kind))
before=dbrows() if observed else None
reply=subprocess.run([actual,*args],input=request,capture_output=True)
text=reply.stdout.decode(errors='replace')
if observed and 'matched recorded inputs' in text and 'workspace not confirmed' in text:
    # Native status is observational. Do not query through this wrapper recursively.
    start=time.monotonic();samples=[];settled=False;live=False;initial=None;last=None
    while True:
        status=subprocess.run([actual,'status','--full'],capture_output=True,text=True,timeout=10)
        statusjson=subprocess.run([actual,'status','--json'],capture_output=True,text=True,timeout=10)
        try:snapshot=json.loads(statusjson.stdout)
        except ValueError:snapshot={}
        live=snapshot.get('daemon',{}).get('state')=='alive'
        if not live and not samples:break
        now=int((time.monotonic()-start)*1000)
        rows=dbrows();current=any(phrase in status.stdout for phrase in ['2 of 3 test files are current','all 2 test files are current','2 of 2 test files are current']) and 'workspace not confirmed' not in status.stdout
        sample=dict(at_ms=now,current=current,revision=snapshot.get('revision'),refined=snapshot.get('refinedRevision'),fileCounts=snapshot.get('testFileCounts'),runnerPartPending=snapshot.get('runnerPartPending'),rows=rows)
        if initial is None:initial=sample
        if last is None or any(sample[k]!=last[k] for k in sample if k!='at_ms'):samples.append(sample);last=sample
        if current:settled=True;break
        if now>=60000:break
        time.sleep(.2)
    if live or samples:
        config=json.loads((cwd/'squeal.config.json').read_text())
        append(dict(type='red-header',kind=kind,baseline=config.get('baseline'),hook=args,original=text,settled=settled,recovery_ms=int((time.monotonic()-start)*1000),before=before,samples=samples))
sys.stdout.buffer.write(reply.stdout);sys.stderr.buffer.write(reply.stderr);raise SystemExit(reply.returncode)

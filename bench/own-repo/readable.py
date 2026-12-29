"""One named status reader. Open only after the first small tier is saved.
Read the probe file and numeric return codes, never capture user text or paths.
"""
import json, time, threading, re
from pathlib import Path
clock=Path('/tmp/own-clocks')
now=lambda:time.time_ns()//1000000

def start(cli,run,test,dest,index,stamp):
    def monitor():
        rows=[]; after=None
        try:
            while now()-stamp<130000:
                reports=re.findall(r'^(\d+) saved ([1-4])$',clock.read_text(),re.M)
                after=next((int(at) for at,n in reports if int(at)>=stamp),None)
                if after: break
                time.sleep(.015)
            if not after: return
            for i in range(60):
                before=now(); p=run([*cli,'status','--json',test]); at=now()
                try: s=json.loads(p.stdout)
                except ValueError: s={}
                sel=s.get('selection') or {}; files=sel.get('testFiles') or []
                f=next((f for f in files if f.get('path')==test),{})
                def flag(key,options): return key if key in options else None
                result=flag(sel.get('result'),('pass','fail','none')); verdict=flag(f.get('verdict'),('pass','fail')); state=flag(f.get('state'),('current','pending','unknown','stale','running','queued'))
                rows.append(dict(start=before,end=at,rc=p.returncode,result=result,state=state,verdict=verdict,revision=s.get('revision'),n=len(files)))
                if state=='current' and verdict or result in ('pass','fail'):break
                time.sleep(.25)
        finally:
            (Path(dest)/f'status-{index}.json').write_text(json.dumps(dict(after=after,rows=rows)))
    t=threading.Thread(target=monitor,daemon=True); t.start(); return t

def logs(dest,git,start):
    # The only non-fixed fields of the extra lines are integer counts and times.
    raw=clock.read_text().splitlines(); valid=[r for r in raw if re.fullmatch(r'\d+ (?:[a-z_]+|write_[a-z_]+:\d+_[a-z]+_[a-z0-9]+_\d+_\d+) \d+',r)]
    (Path(dest)/'clocks.txt').write_text('\n'.join(valid)+'\n')
    timings=[]
    for p in (git/'logs').glob('daemon-*.log'):
        for l in p.read_text(errors='replace').splitlines():
            hook=re.search(r'slow hook, after a tool, (\d+) ms: (\d+) before the daemon, HEAD (\d+), turn (\d+), reads (\d+).*?, engine (\d+), stored (\d+), other (\d+)',l)
            write=re.search(r'write lock held (\d+) ms, (\d+) of them for the commit',l)
            if hook or write:timings.append(['hook' if hook else 'write',*map(int,(hook or write).groups())])
    (Path(dest)/'slow.json').write_text(json.dumps(timings))

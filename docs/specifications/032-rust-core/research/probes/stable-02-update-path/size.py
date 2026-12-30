"""Read-only companion on the disposable beta-check machine. Output aggregates only."""
from pathlib import Path
import time, subprocess, sys, json

trial = Path.home()/'bc/w/p'
g = trial/'a/.git/squeal'
answer = Path.home()/'bc/FINISHED'
query = '''
import sqlite3,sys,time,json
c = sqlite3.connect('file:store.sqlite?mode=ro', uri=True, timeout=.2)
q=lambda x:c.execute(x).fetchone()[0]
old = int(time.time()*1000)-7*86400000
print(json.dumps([q('pragma freelist_count'), q('select count(*) from worktrees'), q('select count(*) from results'),q('select count(*) from results where last_used_at<'+str(old)), q("select max(cast(value as integer)) from meta where key='prune:last-at'")]))
'''

def sizes(d):
    files = [d/(name+'.sqlite') for name in ['store','code','lint']]
    return [p.stat().st_size if p.exists() else 0 for p in files]+[sum(p.stat().st_size for p in d.glob('*.sqlite-wal') if p.exists())]

print('before-copy',sizes(Path.home()/'beta-store'),flush=True)
t = time.monotonic(); last = None; sample = 0
while time.monotonic()-t < 3000:
    done = answer.exists()
    try:
        if (g/'store.sqlite').exists():
            clock = round(time.monotonic()-t,1)
            binpath = trial/'data/squeal/native/current'
            active = int(binpath.is_symlink())
            info = sizes(g)
            counts=None
            if (trial/'home/.local/bin/squeal').exists() and (active or last is not None) and (last != active or done or clock>=sample):
                sample=clock+45; last=active
                p=subprocess.run([sys.executable,'-c',query],cwd=g,timeout=4,capture_output=True,text=True)
                if p.returncode==0: counts=json.loads(p.stdout)
            print('size',clock,int(time.time()*1000),active,info,counts,flush=True)
    except (OSError,subprocess.TimeoutExpired): pass
    if done: break
    time.sleep(2)

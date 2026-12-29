"""Round two live reader/lifecycle controls. Every raw row is printed."""
import argparse
import json
import os
from pathlib import Path
import signal
import sqlite3
import time
import traceback
from probe import Scene


def store(s, root):
    g = root/'.git'
    if g.is_file():
        link=Path(g.read_text().strip().split(': ',1)[1])
        common=Path((link/'commondir').read_text().strip())
        g=(link/common).resolve()
    return g/'squeal/store.sqlite'


def facts(s, root):
    path=store(s,root)
    if not path.exists(): return {'missing_store':True}
    with sqlite3.connect(path) as db:
        return {'keys':db.execute('select worktree_id,project,path,key,pending from test_file_keys').fetchall(),
                'meta':db.execute("select key,value from meta where key like '%tier:%' or key like 'slot-queue:%'").fetchall()}


def snapshot(s, root):
    row={'status':s.cli(root,'status','--json'), 'status_text':s.cli(root,'status'),
         'before':facts(s,root),'ps':s.cli(root,'ps','--json'),
         'ps_text':s.cli(root,'ps','--repo','--full'),'after':facts(s,root)}
    try:
        data=json.loads(row['ps']['out'])
        common=str(store(s,root).parent.parent)
        ds=[d for repo in data['repositories'] if repo.get('commonDir')==common for d in repo['daemons']]
        row['work']=[d.get('work') for d in ds]
        row['daemon_pids']=[d['pid'] for d in ds]
        status=json.loads(row['status']['out'])
        row['status_pending']=status.get('testFileCounts',{}).get('pending')
        row['status_queued']=status.get('testFilesByPhase',{}).get('queued')
    except Exception:
        row['reader_error']=traceback.format_exc()
    return row


def run(variant,case,seed):
    s=Scene('head' if variant=='stable' else variant,2,seed,mixed=False)
    row=dict(variant=variant,case=case,seed=seed)
    try:
        if variant=='stable':
            s.cmds={r:s.stable for r in s.roots}
        for root in s.roots:
            p=json.loads((root/'squeal.config.json').read_text());p['runner']['timeoutMs']=120000
            (root/'squeal.config.json').write_text(json.dumps(p))
            (root/'x.test.mjs').write_text((root/'x.test.mjs').read_text().replace('Date.now()+20000','Date.now()+120000'))
        first,peer=s.roots
        s.submit(first,'start')
        assert s.until(lambda:bool(s.starts(first))), 'holder not started'
        s.submit(peer,'start')
        s.until(lambda:bool(s.starts(peer)),seconds=1.3)
        row['waiting']=snapshot(s,peer)
        row['held_overlap']=bool(s.starts(peer))
        if case in ['edit','undo']:
            original=(peer/'x.test.mjs').read_text()
            s.write(peer,1)
            if case=='undo':
                s.until(lambda:False,seconds=1.3)
                (peer/'x.test.mjs').write_text(original)
            s.until(lambda:False,seconds=1.3)
            row['edited_waiting']=snapshot(s,peer)
        if case=='stop':
            row['action']=s.cli(peer,'stop')
            s.release()
        elif case=='kill':
            pids=row['waiting'].get('daemon_pids',[])
            assert len(pids)==1,pids
            os.kill(pids[0],signal.SIGKILL)
            row['killed']=pids[0]
            s.release()
        elif case=='cancel':
            s.release(first)
            assert s.until(lambda:bool(s.starts(peer)),seconds=45),'cancel target not started'
            s.write(peer,1)
            s.until(lambda:False,seconds=.5)
            s.release(peer)
        else:
            s.release()
        if case not in ['stop','kill']:
            expected=1 if case in ['edit','cancel'] else 0
            row['completed']=s.until(lambda:any(e['version']==expected for e in s.starts(peer)) and not s.active,seconds=60)
            row['settle']=s.cli(peer,'status','--wait','30000','x.test.mjs','--json')
        else:
            row['completed']=s.until(lambda:not s.active,seconds=20)
        row['after']=snapshot(s,peer)
        if case in ['stop','kill']:
            before=len(s.starts(peer))
            s.cmds[peer]=s.stable
            row['stable_recover_start']=s.cli(peer,'start')
            row['stable_recover_settle']=s.cli(peer,'status','--wait','30000','x.test.mjs','--json')
            s.until(lambda:False,seconds=.2)
            row['stable_recovery_starts']=len(s.starts(peer))-before
            row['stable_recovery_snapshot']=snapshot(s,peer)
            row['native_observer']=s.cli(peer,'ps','--repo','--json',stable=False)
        row['events']=s.events;row['overlaps']=s.overlaps
        row['longest_wait_ms']=max((e['at']-s.requested[e['root']] for e in s.starts()),default=0)
        if case not in ['stop','kill']:
            # Replace normally, without touching the result or queue tables.
            before=len(s.starts(peer))
            row['native_stop']=s.cli(peer,'stop')
            s.cmds[peer]=s.stable
            row['stable_start']=s.cli(peer,'start')
            row['stable_settle']=s.cli(peer,'status','--wait','30000','x.test.mjs','--json')
            s.until(lambda:False,seconds=.2)
            row['stable_extra_starts']=len(s.starts(peer))-before
            row['stable_facts']=facts(s,peer)
    except Exception:
        row['probe_error']=traceback.format_exc()
    finally:
        s.close();row['command_errors']=s.errors
    return row

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--variant');p.add_argument('--case');p.add_argument('--series',type=int,default=20);p.add_argument('--out',default='logs/lifecycle.jsonl');a=p.parse_args()
    Path(a.out).parent.mkdir(exist_ok=True)
    for i in range(a.series):
        x=run(a.variant,a.case,i);line=json.dumps(x)
        with open(a.out,'a') as f:f.write(line+'\n')
        print(line,flush=True)

"""Read-only samples of what the daemon is doing, one JSON line per change. Usage: sampler.py <store.sqlite> <out> <stop-file>"""
import hashlib, json, os, sqlite3, sys, time
store, out, stop = sys.argv[1:4]; last = {}
def look(con):
    found = {}
    for wt, project, path, key, pending in con.execute("select worktree_id,project,path,key,pending from test_file_keys where project!='e2e' order by 1,2,3"):
        x = found.setdefault(wt, dict(files=0, unkeyed=0, pending={}, h=hashlib.sha1()))
        x['files'] += 1; x['unkeyed'] += key is None; x['h'].update(f'{path}{key}'.encode())
        if pending:
            x['pending'][pending] = x['pending'].get(pending, 0) + 1
    observed = con.execute("select coalesce(sum(length(value)),0) from meta where key like 'observed.%'").fetchone()[0]
    return {w: dict(files=x['files'], unkeyed=x['unkeyed'], pending=x['pending'], keys=x['h'].hexdigest()[:10], observed=observed) for w, x in found.items()}
with open(out, 'a') as f:
    while not os.path.exists(stop):
        t = time.time()
        try:
            con = sqlite3.connect(f'file:{store}?mode=ro', uri=True, timeout=.2); now = look(con); con.close()
            for w, x in now.items():
                if last.get(w) != x:
                    f.write(json.dumps(dict(at=round(t * 1000), worktree=w, **x)) + '\n'); f.flush(); last[w] = x
        except sqlite3.Error:
            pass
        time.sleep(max(.05, .5 - (time.time() - t)))

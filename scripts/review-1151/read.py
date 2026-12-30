"""One short read-only process per snapshot; never a long-lived SQLite reader."""
import json, sqlite3, sys
db = sqlite3.connect('file:' + sys.argv[1] + '?mode=ro', uri=True, timeout=5)
try:
    keys = db.execute('select worktree_id, project, path, key, pending from test_file_keys order by worktree_id,project,path').fetchall()
    check_states = db.execute("select s.worktree_id,c.test_path,c.kind,s.outcome,s.validity from known_states s join checks c on s.check_id=c.id order by 1,2,3").fetchall()
    states = db.execute("select s.worktree_id,c.test_path,case when min(s.outcome='pass') then 'pass' else 'fail' end,case when min(s.validity='current') then 'current' else 'stale' end from known_states s join checks c on s.check_id=c.id group by 1,2 order by 1,2").fetchall()
    revision = db.execute('select coalesce(max(number),0) from revisions').fetchone()[0]
    runs = db.execute('select count(*) from runs').fetchone()[0]
    print(json.dumps(dict(keys=keys, states=states, check_states=check_states, runs=runs, revision=revision)))
finally:
    db.close()

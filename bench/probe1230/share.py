"""PROBE BRANCH ONLY (032-1230): three worktrees with equal contents check out another commit, w2 and w3 some seconds after w1. How often is each file run at its new key?
share.py <remote|local> <package> <out folder> <delay>..."""
import sys
from pathlib import Path
place, me, out_name, *delays = sys.argv[1:]
text = (Path(__file__).parents[1] / 'probe1223/trace.py').read_text()
sys.argv = ['trace.py', place + '-same', me, me, out_name]
exec(text.split("beta, stable = Path(beta)")[0])
cli = Path(me).resolve() / 'bin/squeal'
for n, d in enumerate(delays):
    for t in trees:
        run(t, 'git', 'checkout', '-q', '-b', f'{t.name}-{d}')
        (t / 'src/common.mjs').write_text(f'export const common = {90 + n};\n')
        run(t, 'git', 'commit', '-qam', d); run(t, 'git', 'checkout', '-q', '-')
for t in trees: say('start', t.name, run(t, cli, 'start', ok=False)[-120:].replace('\n', ' | '))
for t in trees: say('run --all', t.name, run(t, cli, 'run', '--all', '--wait', '200000', ok=False)[-120:].replace('\n', ' | '))
say(classes())
names = {r[0]: Path(r[1]).name for r in sql('select id,root from worktrees')}
def counts():
    return {names[r[0]]: r[1:] for r in sql("""select k.worktree_id,count(*),sum(k.key is not null),count(distinct k.key),sum(k.pending='running'),sum(k.pending='queued'),
        sum(exists(select 1 from results r join checks d on d.id=r.check_id where r.key=k.key and d.test_path=k.path)) from test_file_keys k group by 1""")}
for d in delays:
    d = int(d); time.sleep(8)
    say(f'===== {place} {label} w2 and w3 follow after {d} s')
    old = {r[0] for r in sql('select id from runs')}; before = {(r[0], r[1]): r[2] for r in sql('select worktree_id,path,key from test_file_keys')}
    zero = time.monotonic(); wall = time.time() * 1000; done = {}; was = None; late = trees[1:]
    run(one, 'git', 'checkout', '-q', f'w1-{d}')
    while time.monotonic() - zero < d + 270 and len(done) < TREES:
        if late and time.monotonic() - zero >= d:
            for t in late: run(t, 'git', 'checkout', '-q', f'{t.name}-{d}')
            say(f'  +{time.monotonic() - zero:5.1f} the others follow'); late = []
        now = classes(); c = counts()
        moved = {names[w]: 0 for w in names}
        for w, p, k in sql('select worktree_id,path,key from test_file_keys'): moved[names[w]] += k is not None and k != before.get((w, p))
        for t in trees:
            if t.name not in done and moved[t.name] == FILES and now[t.name] == {'current': FILES}: done[t.name] = round(time.monotonic() - zero, 1)
        if now != was: say(f'  +{time.monotonic() - zero:5.1f}', now); was = now
        time.sleep(.5)
    time.sleep(4)
    rows = [r for r in sql('select worktree_id,id,started_at,ended_at,end_state,test_files from runs order by started_at') if r[1] not in old]
    per, each = collections.Counter(), collections.defaultdict(collections.Counter)
    for w, i, a, b, end, files in rows:
        files = [f['path'] for f in json.loads(files)]
        each[names[w]][end] += len(files)
        if end == 'completed': per.update(files)
        say(f"    run {names[w]} {len(files):4} files, from {(a - wall) / 1000:6.1f} to {((b or a) - wall) / 1000:6.1f} s, {end}, f0001 {'yes' if F in files else 'no'}")
    for t in trees: say('    keys', t.name, counts()[t.name], 'keys that differ from w1:', sql("select count(*) from test_file_keys a join test_file_keys b using(project,path) where a.worktree_id=? and b.worktree_id=? and a.key is not b.key",
        *[next(i for i, n in names.items() if n == x) for x in ('w1', t.name)])[0][0], 'origin', dict(sql("select coalesce(origin_kind,'none'),count(distinct c.test_path) from known_states s join checks c on c.id=s.check_id where s.worktree_id=? group by 1", next(i for i, n in names.items() if n == t.name))))
    say('SHARE', json.dumps(dict(place=place, delay=d, files=FILES, seconds_until_current=done, file_runs=sum(per.values()), run_times={n: sum(v == n for v in per.values()) for n in sorted(set(per.values()))},
        by_tree={k: dict(v) for k, v in each.items()})))
for l in sorted((state / 'logs').glob('daemon-*.log')): say(l.name, l.read_text()[-700:])
for t in trees: run(t, cli, 'stop', ok=False)

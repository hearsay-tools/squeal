"""PROBE BRANCH ONLY (032-1230): three worktrees with equal contents check out another commit, w2 and w3 some seconds after w1.
How often is each file run at its new key, when is all current, when is the first failure known, and how long does a named file in a started batch take?
share.py <remote|local> <package> <out folder> <side> <repeat>"""
import sys
from pathlib import Path
place, me, out_name, side, repeat = sys.argv[1:]
text = Path(__file__).with_name('trace.py').read_text()
sys.argv = ['trace.py', place + '-same', me, me, out_name]
exec(text.split("beta, stable = Path(beta)")[0])
cli = Path(me).resolve() / 'bin/squeal'
BAD = 'test/f0100.test.mjs'
# name, seconds until w2 and w3 follow, value of the shared source, sources beside it, what is asked
cells = [('equal', 0, 91, 0, None), ('equal', 5, 92, 0, None), ('fails', 0, 501, 0, None), ('equal', 0, 93, 0, None), ('fails', 5, 502, 0, None),
         ('named-own', None, 94, 0, 'w1'), ('named-elsewhere', 0, 95, 0, 'w2'), ('twelve', 0, 96, 12, None)]
for n, (_, _, value, more, _) in enumerate(cells):
    for t in trees:
        run(t, 'git', 'checkout', '-q', '-b', f'{t.name}-{n}')
        (t / 'src/common.mjs').write_text(f'export const common = {value};\n')
        for i in range(more):
            with open(t / part(i), 'a') as f: f.write('export const more = 1;\n')
        run(t, 'git', 'commit', '-qam', str(n)); run(t, 'git', 'checkout', '-q', '-')
for t in trees: run(t, cli, 'start', ok=False)
for t in trees: say('run --all', t.name, run(t, cli, 'run', '--all', '--wait', '200000', ok=False)[-120:].replace('\n', ' | '))
say(classes())
names = {r[0]: Path(r[1]).name for r in sql('select id,root from worktrees')}
def failing(): return {names[r[0]] for r in sql("select s.worktree_id from known_states s join checks c on c.id=s.check_id where c.test_path=? and s.outcome='fail'", BAD) if r[0] in names}
for n, (kind, delay, value, more, ask_in) in enumerate(cells):
    time.sleep(8)
    busy = trees[:1] if delay is None else trees
    say(f'===== {side} {place} {kind} delay {delay}')
    old = {r[0] for r in sql('select id from runs')}; before = {(r[0], r[1]): r[2] for r in sql('select worktree_id,path,key from test_file_keys')}
    zero = time.monotonic(); wall = time.time() * 1000; done, fails, changed, was, late, named, p, asked_at = {}, {}, {'w1': 0.0}, None, busy[1:], None, None, 0
    run(one, 'git', 'checkout', '-q', f'w1-{n}')
    while time.monotonic() - zero < 200 and (len(done) < len(busy) or late or p):
        at = time.monotonic() - zero
        if late and at >= delay:
            for t in late: run(t, 'git', 'checkout', '-q', f'{t.name}-{n}'); changed[t.name] = round(time.monotonic() - zero, 1)
            late = []
        if ask_in and not named:
            # The last file of a batch that w1 has just started.
            for files in sql("select r.test_files from runs r join worktrees w on w.id=r.worktree_id where w.root=? and r.ended_at is null and r.started_at>=?", str(one), wall):
                files = [f['path'] for f in json.loads(files[0])] if files[0] != 'error' else []
                if len(files) > 20:
                    named = files[-1]; asked_at = time.monotonic()
                    say('    asks in', ask_in, 'for', named, 'of', len(files), 'at', round(asked_at - zero, 1), one_file(one))
                    p = sp.Popen([str(cli), 'status', '--wait', '100000', named], cwd=B / ask_in, env=env, stdout=sp.PIPE, stderr=sp.STDOUT, text=True)
        if p and p.poll() is not None:
            say('NAMED', json.dumps(dict(side=side, place=place, repeat=repeat, kind=kind, seconds=round(time.monotonic() - asked_at, 1), exit=p.returncode)), p.stdout.read()[:300].replace('\n', ' | ')); p = None
        if value >= 500:
            for w in failing():
                if w in changed and w not in fails: fails[w] = round(time.monotonic() - zero - changed[w], 1)
        now = classes()
        moved = {names[w]: 0 for w in names}
        for w, q, k in sql('select worktree_id,path,key from test_file_keys'):
            if w in names: moved[names[w]] += k is not None and k != before.get((w, q))
        for t in busy:
            if t.name not in done and moved[t.name] == FILES and now[t.name] == {'current': FILES}: done[t.name] = round(time.monotonic() - zero, 1)
        if now != was: say(f'  +{time.monotonic() - zero:5.1f}', {t.name: now[t.name] for t in busy}); was = now
        time.sleep(.2 if ask_in or value >= 500 else .5)
    time.sleep(4)
    rows = [r for r in sql('select worktree_id,id,started_at,ended_at,end_state,test_files from runs order by started_at') if r[1] not in old]
    per, own = collections.Counter(), collections.Counter()
    for w, i, a, b, end, files in rows:
        files = [f['path'] for f in json.loads(files)]
        per.update(files); own[names[w]] += len(files)
        say(f"    run {names[w]} {len(files):4} files, from {(a - wall) / 1000:6.1f} to {((b or a) - wall) / 1000:6.1f} s, {end}, f0100 {'yes' if BAD in files else 'no'}{', named' if named in files else ''}")
    say('SHARE', json.dumps(dict(side=side, place=place, repeat=repeat, kind=kind, delay=delay, file_runs=sum(per.values()), distinct=len(per), by_tree=dict(own), until_current=done,
        first_failure_after_own_change=fails, run_times={n: sum(v == n for v in per.values()) for n in sorted(set(per.values()))})))
for l in sorted((state / 'logs').glob('daemon-*.log')): say(l.name, l.read_text()[-700:])
for t in trees: run(t, cli, 'stop', ok=False)

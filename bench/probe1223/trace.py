"""PROBE BRANCH ONLY (032-1223): beta, stable, beta (or the reverse) on one store, with every file run once in each worktree.
trace.py <variant> <beta package> <stable package> <out folder>"""
import collections, sys
from pathlib import Path
variant, beta, stable, out_name = sys.argv[1:5]
sys.argv = ['run2.py', variant, beta, '0', out_name]
code = Path(__file__).with_name('run2.py').read_text()
head, rest = code.split('# --- engine\n')
if 'same' in variant:
    a = "f'export const common = {n}; // {t.name}\\n'"
    assert head.count(a) == 1 and head.count('if n % 2:') == 1
    head = head.replace(a, "'export const common = 2;\\n'").replace('if n % 2:', 'if False:')
if 'missing' in variant:
    a = "json.dumps(dict(coverage=dict(enabled=False)))"
    assert head.count(a) == 1
    head = head.replace(a, "json.dumps(dict(coverage=dict(enabled=False),baseline=dict(onStart='lookup-then-run-missing')))")
if 'local' in variant: rest = rest.replace("(H / '.config/squeal/pools.json')", "(H / '.config/squeal/unused.json')")
exec(head)
exec(rest.split('def keys()')[0])
F = 'test/f0001.test.mjs'
def ask(cli, t, path, wait):
    at = time.monotonic()
    p = sp.run([str(cli), 'status', '--wait', str(wait), path], cwd=t, env=env, capture_output=True, text=True, timeout=300)
    return p.returncode, round(time.monotonic() - at, 1), p.stdout + p.stderr
short = lambda v: v[:10] if isinstance(v, str) and len(v) > 24 else v
def asked():
    got = {}
    for name in ('retries', 'retries-asked'):
        rows = sql('select value from meta where key=?', name)
        got[name] = [(r[1][-14:], r[2][:10], r[3]) if isinstance(r, list) else (r['testFile']['path'][-14:], r['key'][:10], r['reason'], r['askedIn'][:6], (r['end'] or {}).get('outcome')) for r in json.loads(rows[0][0])] if rows else []
    return got
def classes():
    """Every file of a worktree: current, stale, never run, queued or running; and how many of the not current ones have rows at their key."""
    r = {}
    for t in trees:
        c = collections.Counter()
        for path, key, pending, states, current, own, any_ in sql("""select k.path,k.key,k.pending,count(s.check_id),sum(s.validity='current'),
            exists(select 1 from results r join checks d on d.id=r.check_id where r.key=k.key and d.test_path=k.path and r.worktree_id=k.worktree_id),
            exists(select 1 from results r join checks d on d.id=r.check_id where r.key=k.key and d.test_path=k.path)
            from test_file_keys k join worktrees w on w.id=k.worktree_id left join checks c on c.project=k.project and c.test_path=k.path
            left join known_states s on s.check_id=c.id and s.worktree_id=k.worktree_id where w.root=? group by k.project,k.path""", str(t)):
            now = pending or ('no key' if not key else 'never run' if not states else 'current' if states == current else 'stale')
            c[now if now == 'current' else f"{now}{', own result at key' if own else ', result of another at key' if any_ else ''}"] += 1
        r[t.name] = dict(c)
    return r
def one_file(t): return sql("select substr(k.key,1,10),k.pending,k.revision,(select group_concat(distinct s.validity) from known_states s join checks c on c.id=s.check_id where s.worktree_id=k.worktree_id and c.test_path=k.path) from test_file_keys k join worktrees w on w.id=k.worktree_id where w.root=? and k.path=?", str(t), F)
def everything(): return [(Path(r[0]).name, *r[1:]) for r in sql("select w.root,count(*),count(k.key),sum(k.pending is not null) from test_file_keys k join worktrees w on w.id=k.worktree_id group by 1")]
def stage(name, package, last):
    cli = Path(package) / 'bin/squeal'; zero = time.monotonic()
    for t in trees: say(name, 'start', t.name, run(t, cli, 'start', ok=False)[-160:].replace('\n', ' | '))
    if last and 'later' in variant: time.sleep(60)
    for t in trees:
        rc, took, text = ask(cli, t, F, 100000)
        say(name, 'NAMED', t.name, 'exit', rc, 'after', took, 's', one_file(t), text[:500].replace('\n', ' | ') if rc else '')
        say('    asked', asked())
    end = time.monotonic() + 100
    while time.monotonic() < end and not all(r[1] == r[2] == FILES for r in everything()): time.sleep(1)
    say(name, 'CLASSES after the question', classes())
    if not last:
        if 'only-one' not in variant:
            for t in trees:
                at = time.monotonic(); text = run(t, cli, 'run', '--all', '--wait', '200000', ok=False)
                say(name, 'run --all', t.name, round(time.monotonic() - at, 1), text[-160:].replace('\n', ' | '))
    else:
        was = None
        while time.monotonic() - zero < 185:
            now = classes()
            if now != was: say(f'  +{time.monotonic() - zero:5.1f}', now); was = now
            time.sleep(2)
        for t in trees: say(name, 'SECOND', t.name, ask(cli, t, F, 60000)[:2], one_file(t))
        at = time.monotonic(); ended = sql('select count(*) from runs')
        for t in trees: say(name, 'run --all', t.name, run(t, cli, 'run', '--all', '--wait', '100000', ok=False)[-160:].replace('\n', ' | '))
        say('  took', round(time.monotonic() - at, 1), 's, runs before and after', ended, sql('select count(*) from runs'), classes())
    say(name, 'CLASSES at the end', classes()); say('    asked', {k: len(v) for k, v in asked().items()})
    for t in trees: run(t, cli, 'stop', ok=False)
    time.sleep(2)
beta, stable = Path(beta).resolve(), Path(stable).resolve()
steps = [('stable', stable), ('beta', beta), ('stable', stable)] if 'reverse' in variant else [('beta', beta)] * 2 if 'control' in variant else [('stable', stable), ('beta', beta)] if 'first' in variant else [('beta', beta), ('stable', stable), ('beta', beta)]
for i, (name, package) in enumerate(steps): say('=====', i + 1, name); stage(f'{i + 1} {name}', package, i == len(steps) - 1)
for l in sorted((state / 'logs').glob('daemon-*.log')): say(l.name, l.read_text()[-1500:])

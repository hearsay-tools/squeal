"""PROBE BRANCH ONLY (for row 032-1223): beta, stable, beta on one store; then follow one named file in each worktree.
back.py <variant> <beta package> <stable package> <out folder>"""
import sys
from pathlib import Path
variant, me, stable, out_name = sys.argv[1:5]
sys.argv = ['run2.py', variant, me, '0', out_name]
code = Path(__file__).with_name('run2.py').read_text()
head, rest = code.split('# --- engine\n')
if variant == 'same':                          # the same content in every worktree, so the same keys
    a = "f'export const common = {n}; // {t.name}\\n'"
    assert head.count(a) == 1 and head.count('if n % 2:') == 1
    head = head.replace(a, "'export const common = 2;\\n'").replace('if n % 2:', 'if False:')
exec(head)
state = one / '.git/squeal'
exec('def sql(' + rest.split('def sql(')[1].split('def keys()')[0])
import threading
F = 'test/f0001.test.mjs'
def ask(cli, t, path, wait):
    at = time.monotonic()
    p = sp.run([str(cli), 'status', '--wait', str(wait), path], cwd=t, env=env, capture_output=True, text=True, timeout=300)
    return p.returncode, round(time.monotonic() - at, 1), p.stdout + p.stderr
short = lambda v: v[:10] if isinstance(v, str) and len(v) > 24 else v
def look(t):
    r = dict(key=[tuple(map(short, x)) for x in sql('select k.key,k.pending,k.revision from test_file_keys k join worktrees w on w.id=k.worktree_id where w.root=? and k.path=?', str(t), F)],
             known=[tuple(map(short, x)) for x in sql('select s.* from known_states s join worktrees w on w.id=s.worktree_id join checks c on c.id=s.check_id where w.root=? and c.test_path=?', str(t), F)],
             results_at_key=[tuple(map(short, x)) for x in sql('select r.outcome,v.root,r.key from results r join checks c on c.id=r.check_id join test_file_keys k on k.path=c.test_path and k.key=r.key join worktrees w on w.id=k.worktree_id left join worktrees v on v.id=r.worktree_id where w.root=? and c.test_path=?', str(t), F)],
             ran=sql("select count(*),max(r.ended_at) from runs r join worktrees w on w.id=r.worktree_id where w.root=? and r.test_files like ?", str(t), f'%{F}%')[0][0])
    return r
def everything(): return [(Path(r[0]).name, *r[1:]) for r in sql("select w.root,count(*),count(k.key),sum(k.pending is not null) from test_file_keys k join worktrees w on w.id=k.worktree_id group by 1")]
def edits(cli, n):
    for i, t in enumerate(trees):
        test, data = f'test/f{n + i:04}.test.mjs', t / f'test/data/d{n + i:04}.json'
        was = data.read_text(); data.write_text('{"n":-1}\n'); a = ask(cli, t, test, 60000)[0]
        data.write_text(was + ' ' * (n % 7 + 1)); b = ask(cli, t, test, 60000)[0]; say('  edit', t.name, a, b)
order = trees[::-1] if variant == 'reversed' else trees
between = me if variant == 'control' else stable
for name, package, n in ((('stable only', stable, 40),) if variant.startswith('stable') else (('beta 1', me, 20), ('between', between, 40))):
    cli = Path(package) / 'bin/squeal'
    for t in order: run(t, cli, 'start', ok=False)
    for t in order: say(name, t.name, *ask(cli, t, F, 100000)[:2])
    end = time.monotonic() + 100
    while time.monotonic() < end and not all(r[1] == r[2] == FILES for r in everything()): time.sleep(1)
    if variant not in ('plain', 'late'): edits(cli, n)
    for t in trees: say('  ', t.name, json.dumps(look(t)))
    for t in trees: run(t, cli, 'stop', ok=False)
    time.sleep(2)
cli = Path(me) / 'bin/squeal'; zero = time.monotonic(); stop = False
def follow():
    last = {}
    while not stop:
        for t in trees:
            now = look(t)
            if now != last.get(t): last[t] = now; say(f'   +{time.monotonic() - zero:5.1f}', t.name, json.dumps(now))
        now = everything()
        if now != last.get('all'): last['all'] = now; say(f'   +{time.monotonic() - zero:5.1f} files,keys,pending', now)
        time.sleep(1)
w = threading.Thread(target=follow); w.start()
for t in order: run(t, cli, 'start', ok=False)
first = {}
if variant.endswith('late'): time.sleep(60)
for t in order:
    rc, took, text = ask(cli, t, F, 100000); first[t.name] = rc; say('BACK first question', t.name, 'exit', rc, 'after', took, 's', text[-420:] if rc else '')
time.sleep(max(0, 170 - (time.monotonic() - zero)))
later = {t.name: ask(cli, t, F, 0)[0] for t in trees}; say('BACK by itself after 170 s, exit codes', later)
again = {t.name: ask(cli, t, F, 60000)[:2] for t in trees}; say('BACK second question', again)
if any(r[0] for r in again.values()):
    for t in trees: say('BACK after retry', t.name, run(t, cli, 'retry', F, ok=False)[-200:], ask(cli, t, F, 60000)[:2])
stop = True; w.join()
for l in sorted((state / 'logs').glob('*.log')) if (state / 'logs').exists() else []: say(l.name, l.read_text()[-3500:])
say('RESULT', variant, 'first', first, 'by itself', later, 'second', again)
for t in trees: run(t, cli, 'stop', ok=False)

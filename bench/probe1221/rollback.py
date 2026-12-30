"""PROBE BRANCH ONLY (032-1221): this build, then stable, then this build on one store. After each step a result has to be
that of the files, and no worktree may trust a list of another one's content.
rollback.py <this package> <stable package> <out folder>"""
import sys, os
from pathlib import Path
me, stable, out_name = sys.argv[1:4]
sys.argv = ['run2.py', 'rollback', me, '0', out_name]
code = Path(__file__).with_name('run2.py').read_text()
head, rest = code.split('# --- engine\n')
exec(head)
state = one / '.git/squeal'
exec('def sql(' + rest.split('def sql(')[1].split('def keys()')[0])
exec('def proof():' + rest.split('def proof():')[1].split('def told(')[0])
bad = []
def check(ok, what, more=''):
    say('ok ' if ok else 'BAD', what, more if not ok else '')
    if not ok: bad.append(what)
def lists(what, every=False):
    p = proof(); check(all(v[2] == 0 for v in p.values()), f'{what}: no list of another content is trusted', p)
    say('   files, proven, wrong:', p, 'writers', sql('select w.root,count(*) from test_files t left join worktrees w on w.id=t.updated_by group by 1'))
    return p
def ask(cli, t, path, wait=90000):
    p = sp.run([str(cli), 'status', '--wait', str(wait), path], cwd=t, env=env, capture_output=True, text=True, timeout=200)
    return p.returncode, (p.stdout + p.stderr)
def stage(name, package, n):
    """An edit of a shared module's value in each worktree makes one test fail there, then pass again."""
    cli = Path(package) / 'bin/squeal'
    for t in trees: say(run(t, cli, 'start', ok=False)[-160:])
    for t in trees:
        rc, said = ask(cli, t, 'test/f0001.test.mjs', 100000); check(rc == 0, f'{name}: {t.name} settles', said[-500:])
    end = time.monotonic() + 120
    while time.monotonic() < end and any(v[0] < FILES for v in proof().values()): time.sleep(1)
    lists(name + ' at the start')
    for i, t in enumerate(trees):
        test, data = f'test/f{n + i:04}.test.mjs', t / f'test/data/d{n + i:04}.json'
        was = data.read_text(); data.write_text('{"n":-1}\n')
        rc, said = ask(cli, t, test); check(rc != 0 and 'FAIL' in said.upper(), f'{name}: {t.name} fails after its edit', (rc, said[-500:]))
        other = trees[(i + 1) % len(trees)]
        rc, said = ask(cli, other, test); check(rc == 0, f'{name}: {other.name} still passes that file', (rc, said[-500:]))
        lists(f'{name}: {t.name} edited')
        data.write_text(was + ' ' * (n % 7 + 1))
        rc, said = ask(cli, t, test); check(rc == 0, f'{name}: {t.name} passes again', (rc, said[-500:]))
        # Another list: a new import in one worktree only.
        (t / f'src/new{n}{i}.mjs').write_text('export const x = 1;\n')
        text = (t / test).read_text(); (t / test).write_text(f"import '../src/new{n}{i}.mjs';\n" + text)
        rc, said = ask(cli, t, test); check(rc == 0, f'{name}: {t.name} passes with another import', (rc, said[-500:]))
        (t / f'src/new{n}{i}.mjs').write_text('throw new Error("new");\n')
        rc, said = ask(cli, t, f'src/new{n}{i}.mjs'); check(rc != 0 and 'FAIL' in said.upper(), f'{name}: {t.name} fails by its new import', (rc, said[-500:]))
        (t / test).write_text(text)
        rc, said = ask(cli, t, test); check(rc == 0, f'{name}: {t.name} passes without it', (rc, said[-500:]))
    lists(name + ' at the end')
    for t in trees: run(t, cli, 'stop', ok=False)
    time.sleep(2)
    with contextlib.closing(sqlite3.connect(f'file:{state}/store.sqlite?mode=ro', uri=True, timeout=10)) as db:
        q = db.execute('pragma quick_check').fetchone()[0]; check(q == 'ok', f'{name}: store', q)
for name, package, n in (('head 1', me, 20), ('stable', stable, 40), ('head 2', me, 60)): stage(name, package, n)
say('RESULT', len(bad), bad); raise SystemExit(bool(bad))

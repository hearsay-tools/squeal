"""PROBE BRANCH ONLY (032-1223): one version only; the keys of every file go A, B, A in three worktrees at once.
aba.py <variant> <package> <out folder>"""
import sys
from pathlib import Path
variant, me, out_name = sys.argv[1:4]
text = Path(__file__).with_name('trace.py').read_text()
sys.argv = ['trace.py', variant, me, me, out_name]
exec(text.split("beta, stable = Path(beta)")[0].replace("head, rest = code.split('# --- engine\\n')", "head, rest = code.split('# --- engine\\n')\nhead = head.replace(\"include: [\\\"test/*.test.mjs\\\"]\", \"setupFiles: [\\\"./setup.mjs\\\"], include: [\\\"test/*.test.mjs\\\"]\").replace(\"'src/extra.mjs': \", \"'setup.mjs': 'globalThis.setup = 1;\\\\n', '.env.test': 'VITE_A=1\\\\n', 'src/extra.mjs': \")\nassert 'setup.mjs' in head and 'setupFiles' in head and '.env.test' in head"))
cli = Path(me).resolve() / 'bin/squeal'
bad = []
runs = lambda: sql('select count(*),coalesce(sum(json_array_length(test_files)),0) from runs')[0]
def named(what, files=(F,), want=0):
    for f in files:
        for t in trees:
            rc, took, said = ask(cli, t, f, 60000)
            ok = rc == want
            if not ok: bad.append((what, t.name, f, rc))
            say('  ', 'ok ' if ok else 'BAD', what, t.name, f[5:10], 'exit', rc, 'after', took, one_file(t) if f == F else '', '' if ok else said[-600:].replace('\n', ' | '))
def settle(what, secs):
    was = None; end = time.monotonic() + secs
    while time.monotonic() < end:
        now = classes()
        if now != was: say('     ', what, now, 'runs, files', runs()); was = now
        time.sleep(1)
def all_(what):
    for t in trees: say('  ', what, t.name, run(t, cli, 'run', '--all', '--wait', '200000', ok=False)[-120:].replace('\n', ' | '))
    say('     ', classes(), 'runs, files', runs())
# A: the content of the worktree. Each scenario is (name, to B, back to A).
def edit(path, change):
    keep = {}
    def there():
        for t in trees: keep[t] = (t / path).read_bytes(); (t / path).write_bytes(change(keep[t]))
    def back():
        for t in trees: (t / path).write_bytes(keep[t])
    return there, back
def branch():
    for t in trees:
        run(t, 'git', 'checkout', '-q', '-b', t.name + '-other'); (t / 'src/common.mjs').write_text(f'export const common = 77; // {t.name if "same" not in variant else ""}\n')
        run(t, 'git', 'commit', '-qam', 'other'); run(t, 'git', 'checkout', '-q', '-')
branch(); base = {t: run(t, 'git', 'branch', '--show-current') for t in trees}
def switch(other):
    for t in trees: run(t, 'git', 'checkout', '-q', t.name + '-other' if other else base[t])
more = lambda b: b + b'// B\n'
scenarios = [('checkout', lambda: switch(True), lambda: switch(False)), ('revert', *edit('src/common.mjs', more)), ('setup', *edit('setup.mjs', lambda b: b'globalThis.setup = 2;\n')),
             ('config', *edit('vitest.config.mjs', more)), ('env', *edit('.env.test', lambda b: b'VITE_A=2\n'))]
G = 'test/f0002.test.mjs'       # never asked by name before the way back
for t in trees: say('start', t.name, run(t, cli, 'start', ok=False)[-120:].replace('\n', ' | '))
named('first'); all_('A run --all')
for k, (name, there, back) in enumerate(scenarios):
    for mode in ('named', 'all', 'restart'):
        say(f'===== {name} {mode}')
        if mode == 'restart':
            for t in trees: run(t, cli, 'stop', ok=False)
        there()
        if mode == 'restart':
            for t in trees: run(t, cli, 'start', ok=False)
        named(f'{name} {mode} at B')
        if mode == 'all': all_('B run --all')
        if mode == 'restart':
            for t in trees: run(t, cli, 'stop', ok=False)
        n = runs(); back()
        if mode == 'restart':
            for t in trees: run(t, cli, 'start', ok=False)
        named(f'{name} {mode} back at A', (F, G)); settle('back', 8 if mode != 'restart' else 20)
        say('     ', 'runs, files on the way back', [y - x for x, y in zip(n, runs())], 'asked', {k: len(v) for k, v in asked().items()})
say('===== a failure at B')
data = [(t / 'test/data/d0001.json') for t in trees]; was = [d.read_bytes() for d in data]
for d in data: d.write_text('{"n":-1}\n')
named('failure at B', want=1)
for d, b in zip(data, was): d.write_bytes(b)
named('failure back at A'); settle('back', 5)
for l in sorted((state / 'logs').glob('daemon-*.log')): say(l.name, l.read_text()[-1500:])
say('RESULT', variant, len(bad), bad)
for t in trees: run(t, cli, 'stop', ok=False)

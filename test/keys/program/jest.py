"""The cases of jest_cases.py through both programs. After each step Jest also
runs by hand, without its cache: that is the right answer, so a fault both
programs share is seen too. And the stores are compared as in corpus.py."""
import json
import re
import subprocess

from compare import differences, planted
from jest_cases import CASES, conf
from known import JEST
from side import OFF, WAIT, Side, write
from starts import verdict

JEST_NAMES = list(CASES)
KEPT = 'as before'
LOCK = 'node_modules/.package-lock.json'


def steps(side, s, test, facts):
    """Every step: its name and the answer of the program. Fills `facts`."""
    bad = s.get('bad', {})
    if 'bad_config' in s:
        bad = {'squeal.config.json': json.dumps(configured(s, s['bad_config']))}
    good = {p: (side.root / p).read_text() if (side.root / p).is_file() else None for p in bad}
    shells = [side.bare | s.get(which, {}) for which in ('shell', 'bad_shell')]

    def turn(to):
        """Everything good (0) or bad (1). A shell with other variables needs a new start."""
        write(side.root, [good, bad][to])
        register(side.root, [good, bad][to])
        side.shell = shells[to]
        if 'bad_shell' in s:
            side.stop()
            side.cli('start')

    def look(moment):
        found = side.moved()
        facts.update({f'{moment}: {k}': v for k, v in found.items()})
        return {k.split(' key')[0].split(':')[1]: v for k, v in found.items() if k.endswith(' key')}

    side.cli('start')
    side.cli('run', '--all', '--wait', WAIT)
    yield 'first run', side.status([test])
    look('first')
    turn(1)
    yield 'the edit', side.status([test])
    keys = look('the edit')
    turn(0)
    yield 'the repair', side.status([test])
    look('the repair')
    if 'keep' in s:
        yield 'the edit does not touch ' + s['keep'], keys.get(s['keep'])
    # What must not make a result invalid.
    write(side.root, {'notes.md': 'More.\n', 'src/unused.js': 'module.exports = 3;\n', s['b']: second(2)})
    side.status([s['b']])
    keys = look('an edit elsewhere')
    yield 'an edit elsewhere', side.status([test])
    yield 'an edit elsewhere keeps the key', keys.get(test)
    side.stop()
    turn(1)
    side.cli('start')
    yield 'edited while stopped', side.status([test])
    turn(0)
    yield 'repaired', side.status([test])
    look('repaired')


def register(root, files, links=()):
    """What npm writes for the packages among `files`, after them."""
    versions = {p[:-13]: json.loads(t)['version'] for p, t in files.items() if t and re.fullmatch(r'node_modules/\w+/package.json', p)}
    if versions or links:
        lock = json.loads((root / LOCK).read_text())
        for path, version in versions.items():
            lock['packages'][path] = {'version': version, 'integrity': f'sha512-{path}-{version}'}
        for path in links:
            target = (root / path).resolve().relative_to(root).as_posix()
            lock['packages'] |= {path: {'resolved': target, 'link': True}, target: {'name': path.split('/')[-1]}}
        write(root, {LOCK: json.dumps(lock)})


def second(value):
    return f'test("b", () => expect({value}).toBe({value}));\n'


def configured(s, more):
    entries = s.get('entries') or [{'name': 'app', 'config': 'jest.config.js'} | more]
    return OFF | {'jest': entries} | s.get('more', {})


def jest_case(name, major, sides, place, install, plant):
    s = {'b': 'test/b.test.js', 'tests': ['test/a.test.js']} | CASES[name]
    test, entry = s['tests'][0], configured(s, s.get('config', {}))['jest'][0]
    files = {'package.json': '{"name":"app","private":true}', s['b']: second(1)} | conf() | s['files']
    files = {p: t for p, t in files.items() if t is not None}
    answers, facts, truth, proof, logs = {}, {}, [], [], []
    for which, command in sides.items():
        side = Side(which, command, place, files, configured(s, s.get('config', {})), s.get('shell', {}), s.get('links'),
                    ignored='node_modules\n' + s.get('ignored', ''))
        # No hard links: another case would change the times of the files.
        subprocess.run(['cp', '-a', f'{install}/node_modules/.', side.root / 'node_modules'], check=True)
        register(side.root, files, s.get('links', ()))

        def hand(cache, root=side.root, side=side):
            own = json.loads((root / 'squeal.config.json').read_text())['jest'][0].get('env', {})
            argv = ['node', 'node_modules/jest/bin/jest.js', '--ci', f'--cache={cache}', '--cacheDirectory',
                    str(place / f'hand-{cache}'), '--watchman=false', '-c', entry['config'], *s.get('argv', []), '--runTestsByPath', test]
            out = subprocess.run(argv, cwd=root, env=side.shell | own, capture_output=True, text=True, timeout=120)
            side.log.append(f'by hand -> {out.returncode}: {out.stderr.strip()[-500:]}')
            return 0 if out.returncode == 0 else 1

        answers[which], facts[which] = [], {}
        try:
            for i, (step, said) in enumerate(steps(side, s, test, facts[which])):
                if i == len(truth):  # Both programs get the same files, so once is enough.
                    asked = not (isinstance(said, str) or said is None)
                    proof.append(hand('false') if asked else KEPT)
                    truth.append(hand('true') if asked and s.get('cached') else proof[-1])
                answers[which].append((step, said, truth[i]))
            extra = planted(side) if plant and which == 'rust' else []
        finally:
            side.stop()
        logs += side.log
    said = verdict(f'jest {major} {name}', answers, JEST, logs, proof)
    bad, more = differences(f'jest {major}: {name}', facts['stable'], facts['rust'])
    said.insert(1, f'    {len(facts["rust"])} facts, {len(bad)} differ, {more} inputs only in Rust')
    said += [f'  {"RED: " if i == 0 else ""}{d}' for i, d in enumerate(bad[:40])]
    return said + extra

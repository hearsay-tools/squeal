"""Starts from a shell whose variables change what a test loads. After each step
the test is also run by hand in that shell: that is the right answer, so a
fault both programs share is seen too."""
import subprocess

from side import WAIT, Side, write

CONFIG = {'nodeTest': [{'name': 'app', 'include': ['test/*.test.*']}]}
PACKAGE = '{"name":"start","type":"module"}'
VALUE = 'import assert from "node:assert/strict";\nimport { test } from "node:test";\n'


def js(first, check, name='test/a.test.mjs'):
    return {'package.json': PACKAGE, name: f'{first}\n{VALUE}test("a", () => assert.equal({check}, 1));\n'}


def preload(option):
    good = {'../boot.cjs': 'globalThis.booted = 1;\n', '../boot.mjs': 'globalThis.booted = 1;\n'}
    file = '../boot.cjs' if 'require' in option else '../boot.mjs'
    return dict(shell={'NODE_OPTIONS': option}, files=js('', 'globalThis.booted') | good,
                bad={file: 'globalThis.booted = 2;\n'})


def git_hook(first, check):
    return dict(shell={'GIT_DIR': '<root>/.git', 'GIT_INDEX_FILE': '<root>/.git/next-index-1.lock'}, hand={},
                files=js(first + '\nimport { v } from "../src/v.mjs";', check) | {'src/v.mjs': 'export const v = 1;\n'},
                bad={'src/v.mjs': 'export const v = 2;\n'})


ELSEWHERE = '''import { execFileSync } from "node:child_process";
import { mkdtempSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
const at = realpathSync(mkdtempSync(tmpdir() + "/own-"));
const git = (...args) => execFileSync("git", ["-C", at, ...args], { encoding: "utf8" }).trim();
git("init", "-q");
const own = git("rev-parse", "--absolute-git-dir") === at + "/.git" ? 1 : 0;'''

# shell: what the session has; files; bad: the edit that makes the test fail;
# hand: the variables of the run by hand, when not those of the shell.
STARTS = {
    '1 NODE_OPTIONS --require, a file outside': preload('--require <root>/../boot.cjs'),
    '1 NODE_OPTIONS --import, a file URL outside': preload('--import=file://<place>/boot.mjs'),
    '2 NODE_OPTIONS --conditions': dict(
        shell={'NODE_OPTIONS': '--conditions=own'},
        files=js('import { v } from "#v";', 'v') | {
            'package.json': '{"type":"module","imports":{"#v":{"own":"./src/own.mjs","default":"./src/other.mjs"}}}',
            'src/own.mjs': 'export const v = 1;\n', 'src/other.mjs': 'export const v = 3;\n'},
        bad={'src/own.mjs': 'export const v = 2;\n'}),
    '3 NODE_OPTIONS --preserve-symlinks': dict(
        shell={'NODE_OPTIONS': '--preserve-symlinks'}, links={'app/link': '../real/deep/folder'},
        files=js('import { v } from "../app/link/x.mjs";', 'v') | {
            'real/deep/folder/x.mjs': 'export { v } from "../beside.mjs";\n',
            'real/deep/beside.mjs': 'export const v = 3;\n', 'app/beside.mjs': 'export const v = 1;\n'},
        bad={'app/beside.mjs': 'export const v = 2;\n'}),
    '4 NODE_PATH': dict(
        shell={'NODE_PATH': '<root>/lib'},
        files={'package.json': '{"name":"start"}', 'lib/helper.js': 'exports.v = 1;\n',
               'test/a.test.cjs': 'const { v } = require("helper");\nconst assert = require("node:assert/strict");\n'
                                  'require("node:test").test("a", () => assert.equal(v, 1));\n'},
        bad={'lib/helper.js': 'exports.v = 2;\n'}),
    '5 TSX_TSCONFIG_PATH': dict(
        shell={'TSX_TSCONFIG_PATH': 'run/tsconfig.json'}, case="TSX_TSCONFIG_PATH keys its tsconfig",
        config={'nodeTest': [{'name': 'app', 'include': ['test/*.test.ts'], 'argv': ['--import', 'tsx']}]},
        files={'src/y.ts': 'export const y = 7;\n'}, bad={'run/mapped/y.ts': 'export const y = 5;\n'}),
    '6 PYTHONPATH': dict(
        shell={'PYTHONPATH': '<root>/lib'},
        files={'lib/helper.py': 'V = 1\n', 'tests/test_a.py': 'from helper import V\n\n\ndef test_a():\n    assert V == 1\n'},
        bad={'lib/helper.py': 'V = 2\n'}),
    '7 PYTEST_ADDOPTS -p': dict(
        shell={'PYTEST_ADDOPTS': '-p extra'},
        files={'extra.py': 'V = 1\n', 'tests/test_a.py':
               'import sys\n\n\ndef test_a():\n    assert getattr(sys.modules.get("extra"), "V", 0) == 1\n'},
        bad={'extra.py': 'V = 2\n'}),
    '7 PYTEST_ADDOPTS -c': dict(
        shell={'PYTEST_ADDOPTS': '-c other.ini'},
        files={'other.ini': '[pytest]\npythonpath = good\n', 'good/helper.py': 'V = 1\n', 'wrong/helper.py': 'V = 2\n',
               'tests/test_a.py': 'from helper import V\n\n\ndef test_a():\n    assert V == 1\n'},
        bad={'other.ini': '[pytest]\npythonpath = wrong\n'}),
    '9 GIT_DIR and GIT_INDEX_FILE of a hook': git_hook('', 'v'),
    '9 the same, the test uses git elsewhere': git_hook(ELSEWHERE, 'own * v'),
}
START_NAMES = list(STARTS)
WORD = {0: 'pass', 1: 'fail'}
# Wrong answers that are known: part of the start's name, steps, row or reason. One
# that turns right ends the run red too, so that its entry is taken out.
ELSE = 'started from a shell without'
GOOD = ('first run', 'the repair', 'the repair, asked from a shell without', 'repaired', 'started with it again')
KNOWN = [
    ('--preserve-symlinks', (ELSE,), '032-1291: the variable is not in the key'),
    ('NODE_PATH', (ELSE,), '032-1291: the variable is not in the key'),
    ('--conditions', ('started with it again',), '032-1291: the variable is not in the key'),
    ('the test uses git elsewhere', (*GOOD, ELSE), '032-1292: the daemon keeps the variables of the hook'),
    ('PYTEST_ADDOPTS -c', GOOD, 'Squeal passes -c with the config that it found itself (007 D6), and the last -c wins'),
]


def steps(side, s, tests, hand):
    """Every step: its name, the answer of the program, the right one."""
    good = {p: t for p, t in s['files'].items() if p in s['bad']}
    bare = side.bare

    def ask(name, env=None, truth=None):
        return name, side.status(tests, env), hand() if truth is None else truth

    side.cli('start')
    side.cli('run', '--all', '--wait', WAIT)
    yield ask('first run')
    for who, env in [('', None), (', asked from a shell without', bare)]:
        write(side.root, s['bad'])
        yield ask('the edit' + who, env)
        write(side.root, good)
        yield ask('the repair' + who, env)
    side.stop()
    write(side.root, s['bad'])
    side.cli('start')
    yield ask('edited while stopped')
    write(side.root, good)
    yield ask('repaired')
    # The same files, another shell: a stored pass must not be taken over when it is none here.
    side.stop()
    side.cli('start', env=bare)
    yield ask('started from a shell without', bare, hand(bare))
    side.stop()
    side.cli('start')
    yield ask('started with it again')
    side.stop()


def verdict(name, answers, table, logs, proof=None):
    """The answers of both programs beside the right ones. Red: a wrong one of Rust that is not known, or a known
    one that is right. `proof`: what the edit does by hand, when that is not the right answer."""
    said, wrong = [], 0
    for (step, stable, truth), (_, rust, again) in zip(answers['stable'], answers['rust'], strict=True):
        right = rust == truth == again
        known = next((why for part, at, why in table if part in name and step in at), None)
        wrong += right == bool(known)
        words = [WORD.get(x, x if isinstance(x, str) else f'exit {x}') for x in (truth, stable, rust)]
        note = '' if right and not known else f'  known, {known}' if not right and known else \
            f'  <- RIGHT now, take it out of KNOWN: {known}' if known else '  <- WRONG'
        said.append('    %-42s right %-6s stable %-6s rust %-6s%s' % (step, *words, note))
    truths = proof or [t for _, _, t in answers['rust']]
    if truths[:3] != [0, 1, 0]:
        said.append('  RED: by hand the edit does not fail and pass, so this proves nothing')
    return [f'{"RED" if wrong else "as known"}: {name}', *said, *([f'    | {x}' for x in logs] if wrong else [])]


def start(name, sides, place, python, cases):
    s = dict(STARTS[name])
    if 'case' in s:
        s['files'] = next(f for n, f in cases.items() if s['case'] in n) | s['files']
    config = s.get('config', CONFIG)
    test = next(p for p in s['files'] if p.startswith(('test/', 'tests/')))
    argv = ['node', *config['nodeTest'][0].get('argv', []), '--test', test]
    if test.endswith('.py'):
        config = {'pytest': [{'name': 'app', 'include': ['tests/test_*.py'], 'python': python}]}
        argv = [python, '-B', '-m', 'pytest', '-q', '-p', 'no:cacheprovider', test]
    fill = {k: v.replace('<root>', str(place / 'worktree')).replace('<place>', str(place)) for k, v in s['shell'].items()}
    answers, logs = {}, []
    for which, command in sides.items():
        side = Side(which, command, place, s['files'], config, fill, links=s.get('links'))
        env = side.bare | s.get('hand', fill)

        def hand(env=env, root=side.root):
            out = subprocess.run(argv, cwd=root, env=env, capture_output=True, timeout=60)
            return 0 if out.returncode == 0 else 1

        try:
            answers[which] = list(steps(side, s, [test], hand))
        finally:
            side.stop()
        logs += side.log
    return verdict(f'start {name}', answers, KNOWN, logs)

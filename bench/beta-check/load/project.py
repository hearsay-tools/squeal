"""The generated project: 256 test files with 20 tests each, a linter whose plugin imports files of the repository,
a remote with CI results, and a second home folder that stands for the machine that runs the tests."""
import contextlib, json, sqlite3, subprocess as sp, time

FILES, TESTS, MODULES, SHARED = 256, 20, 32, 20
CHECKS = FILES * TESTS
BROKEN = f'f{FILES - 1:03}'                     # the only test file that imports src/only.mjs
TITLE = f'{BROKEN} reads only'
SSH = '''#!/bin/sh
set -eu
HOME="${0%/*}/there"
export HOME
cd "$HOME"
for cmd; do :; done
exec sh -c "$cmd"
'''
# A plugin with real rules takes a while to load: about a processor second for each start in Squeal's own repository.
PLUGIN = '''
const until = process.cpuUsage().user + 300_000;
let n = 0; while (process.cpuUsage().user < until) n += 1;
const sum = [%s].reduce((a, b) => a + b, 0);
export default { meta: { name: 'local' }, rules: { 'no-marker': { create: (c) => ({
  Identifier(node) { if (node.name === 'marker') c.report({ node, message: 'marker ' + sum }); } }) } } };
'''


class Project:
    def __init__(self, base, tools, squeal, node):
        self.base, self.tools, self.squeal = base, tools, [str(x) for x in squeal]
        self.home, self.donor, self.remote = base / 'home', base / 'ci', base / 'remote.git'
        self.trees = [base / 'w1', base / 'w2', base / 'w3']
        for d in (self.home / '.config/squeal', self.home / 'there', base / 'tmp', base / 'run'):
            d.mkdir(parents=True)
        (base / 'run').chmod(0o700)
        ssh = self.home / 'ssh'
        ssh.write_text(SSH)
        ssh.chmod(0o755)
        who = {f'GIT_{a}_{b}': v for a in ('AUTHOR', 'COMMITTER') for b, v in (('NAME', 'load'), ('EMAIL', 'load@example.org'))}
        self.env = dict(who, HOME=str(self.home), PATH=f'{self.home}:{node}:/usr/bin:/bin', TMPDIR=str(base / 'tmp'),
                        XDG_RUNTIME_DIR=str(base / 'run'), LANG='C.UTF-8', GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1')

    def run(self, cwd, *args, ok=True, wait=200):
        p = sp.run([str(a) for a in args], cwd=cwd, env=self.env, capture_output=True, text=True, timeout=wait)
        if ok and p.returncode:
            raise RuntimeError(f'{args[:4]} exited {p.returncode}: {p.stdout[-600:]} {p.stderr[-900:]}')
        return (p.stdout + p.stderr).strip()

    def git(self, cwd, *args):
        return self.run(cwd, 'git', *args)

    def sq(self, cwd, *args, **more):
        return self.run(cwd, *self.squeal, *args, **more)

    def packages(self, tree):
        (tree / 'node_modules').mkdir(parents=True)
        for name in ('vitest', 'vite', 'oxlint'):
            (tree / 'node_modules' / name).symlink_to((self.tools / 'node_modules' / name).resolve())

    def write(self):
        root = self.donor
        for d in ('src', 'shared', 'tools', 'test'):
            (root / d).mkdir(parents=True)
        files = {
            '.gitignore': 'node_modules/\n',
            'package.json': json.dumps(dict(name='load-fixture', private=True, type='module', devDependencies=dict(vitest='5.0.3', vite='8.4.0', oxlint='1.90.0'))),
            'vitest.config.mjs': 'export default { test: { include: ["test/*.test.mjs"], maxWorkers: 4 } };\n',
            'squeal.config.json': json.dumps(dict(
                shared=dict(ref='refs/squeal', lookAgain=dict(everySeconds=2, forSeconds=900)), coverage=dict(enabled=False),
                lint=dict(enabled=True, tools=['oxlint'], include=['**']))),
            '.oxlintrc.json': json.dumps(dict(jsPlugins=['./tools/plugin.mjs'], rules={'no-debugger': 'error', 'local/no-marker': 'error'})),
            'src/only.mjs': 'export const only = 1;\n',
            'tools/plugin.mjs': ''.join(f"import {{ s{i} }} from '../shared/s{i:02}.mjs';\n" for i in range(SHARED)) + PLUGIN % ', '.join(f's{i}' for i in range(SHARED)),
            **{f'shared/s{i:02}.mjs': f'export const s{i} = {i};\n' for i in range(SHARED)},
            **{f'src/m{i:02}.mjs': f'export const value = {i};\n' for i in range(MODULES)},
        }
        for i in range(FILES):
            name = f'f{i:03}'
            body = f"import {{ expect, it }} from 'vitest';\nimport {{ value }} from '../src/m{i % MODULES:02}.mjs';\n"
            if name == BROKEN:
                body += "import { only } from '../src/only.mjs';\n"
            body += f"for (let i = 0; i < {TESTS - 1}; i++) it(`{name} case ${{i}}`, () => {{}});\n"
            body += f"it('{TITLE}', () => expect(only).toBe(1));\n" if name == BROKEN else f"it('{name} reads its module', () => expect(value).toBe({i % MODULES}));\n"
            files[f'test/{name}.test.mjs'] = body
        for path, text in files.items():
            (root / path).write_text(text)

    def listed(self, store):
        try:
            with contextlib.closing(sqlite3.connect(f'file:{store}?mode=ro', uri=True, timeout=5)) as db:
                return db.execute('select count(key) from test_file_keys').fetchone()[0]
        except sqlite3.OperationalError:
            return 0

    def ci(self, out):
        """All tests at the donor's commit, as the results a CI job shares."""
        # A full run that starts before the test files are listed covers none of them and is given up.
        store, end = self.donor / '.git/squeal/store.sqlite', time.monotonic() + 120
        while time.monotonic() < end:
            time.sleep(2)
            if self.listed(store) < FILES:
                continue
            said = self.sq(self.donor, 'run', '--all', '--wait', '100000', ok=False)
            if f'{FILES} test files,' in said and 'completed' in said:
                break
        else:
            raise RuntimeError(f'the CI job has no complete run, {self.listed(store)} files listed: {self.sq(self.donor, "status", "--full", ok=False)[-1500:]}')
        return self.sq(self.donor, 'export', '--out', out)

    def make(self):
        d, g = self.donor, self.git
        self.write()
        self.packages(d)
        self.packages(self.home / 'there')
        g(d, 'init', '-q', '-b', 'main')
        g(d, 'add', '.')
        g(d, 'commit', '-qm', 'first')
        g(self.base, 'clone', '-q', '--bare', d, self.remote)
        g(d, 'remote', 'add', 'origin', self.remote)
        g(d, 'fetch', '-q', 'origin')
        g(d, 'remote', 'set-head', 'origin', '--auto')
        said = []
        time.sleep(3)                           # files written in the last two seconds count as still changing
        try:
            self.sq(d, 'start')
            said.append(self.ci(self.base / 'first.json.gz'))
            said.append(self.sq(d, 'ci', 'publish', self.base / 'first.json.gz'))
            m = d / 'src/m09.mjs'               # what a colleague merges during the check
            m.write_text(m.read_text() + 'export const more = 1;\n')
            g(d, 'commit', '-qam', 'second')
            said.append(self.ci(self.base / 'second.json.gz'))
        finally:
            self.sq(d, 'stop', ok=False)
        first = self.trees[0]
        g(self.base, 'clone', '-q', self.remote, first)
        for t in self.trees[1:]:
            g(first, 'worktree', 'add', '-q', '-b', t.name, t)
            for i in range(10):
                f = t / f'test/f{i:03}.test.mjs'
                f.write_text(f.read_text() + f'// {t.name}\n')
            g(t, 'commit', '-qam', t.name)
        for t in self.trees:
            self.packages(t)
        (self.home / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(first): dict(
            target='fake', runners=['vitest'], lanes='all', start='eager', planning='remote', environmentMode='remote-key',
            whenLost='not-run', diskCheck=dict(enabled=False))})))
        return said

    def merge_from_main(self):
        """The colleague's commit and its CI results arrive, and the first worktree takes them."""
        d, first = self.donor, self.trees[0]
        self.git(d, 'push', '-q', 'origin', 'main')
        self.sq(d, 'ci', 'publish', self.base / 'second.json.gz')
        self.git(first, 'fetch', '-q', 'origin')
        self.git(first, 'merge', '-q', '-m', 'merge main', 'origin/main')

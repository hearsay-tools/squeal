"""Which edited files a hook calls 'read by no test', per runner. argv: side command..."""
import json, os, subprocess as sp, sys, time
from pathlib import Path as P

side, plugin = sys.argv[1], sys.argv[2]
tmp = P(os.environ['TMPDIR']) / side
tmp.mkdir(mode=0o700, parents=True)
JS = "import {it} from 'vitest';import {a} from './lib.mjs';it('x',()=>{if(a!==1)throw 1});\n"
OTHER = {'other.mjs': 'export default 1;\n'}
CASES = {
    'vitest': dict(
        npm=['vitest@5.0.3'],
        config={},
        files={
            'package.json': '{"type":"module"}', 'tsconfig.json': '{}', 'a.test.mjs': JS, 'lib.mjs': 'export const a=1;\n',
            'vitest.config.mjs': "import {include} from './shared.config.mjs';export default {test:{include,setupFiles:['./setup.mjs'],globalSetup:['./global.mjs']}};\n",
            'shared.config.mjs': "export const include=['*.test.mjs'];\n",
            'setup.mjs': "import './setup-lib.mjs';\n", 'setup-lib.mjs': 'export {};\n',
            'global.mjs': 'export default ()=>{};\n', **OTHER}),
    'jest': dict(
        npm=['jest@30'],
        config={'jest': [{'name': 'j', 'config': 'jest.config.js'}]},
        files={
            'package.json': '{}', 'tsconfig.json': '{}',
            'a.test.js': "const {a}=require('./lib.js');test('x',()=>{expect(a).toBe(1)});\n", 'lib.js': 'exports.a=1;\n',
            'jest.config.js': "module.exports={...require('./jest.shared.js'),setupFiles:['./jest.setup.js'],globalSetup:'./jest.global.js'};\n",
            'jest.shared.js': "module.exports={testMatch:['**/*.test.js']};\n", 'jest.setup.js': '\n',
            'jest.global.js': 'module.exports=async()=>{};\n', 'babel.config.js': 'module.exports={};\n', 'other.js': '\n'}),
    'node-test': dict(
        npm=[],
        config={'nodeTest': [{'name': 'n', 'include': ['*.test.mjs'], 'argv': ['--import', './pre.mjs']}]},
        files={
            'package.json': '{"type":"module"}', 'tsconfig.json': '{}',
            'a.test.mjs': "import test from 'node:test';import {a} from './lib.mjs';test('x',()=>{if(a!==1)throw 1});\n",
            'lib.mjs': 'export const a=1;\n', 'pre.mjs': "import './pre-lib.mjs';\n", 'pre-lib.mjs': 'export {};\n', **OTHER}),
    'pytest': dict(
        npm=[], venv=True,
        config={'pytest': [{'name': 'p', 'include': ['test_*.py'], 'python': '.venv/bin/python'}]},
        files={
            'pytest.ini': '[pytest]\npythonpath = .\n',
            'conftest.py': 'pytest_plugins = ["plug"]\n', 'plug.py': '\n',
            'test_a.py': 'import lib\ndef test_x():\n    assert lib.A == 1\n', 'lib.py': 'A = 1\n', 'other.py': '\n'}),
    'lint': dict(
        npm=['eslint@10.13.0', 'oxlint@1.90.0'],
        config={'nodeTest': [{'name': 'n', 'include': ['*.test.mjs']}],
                'lint': {'enabled': True, 'tools': ['eslint', 'oxlint'], 'include': ['**/*.mjs']}},
        files={
            'package.json': '{"type":"module"}', 'tsconfig.json': '{}', '.oxlintrc.json': '{}',
            'eslint.config.mjs': "import rules from './eslint.rules.mjs';export default [{rules}];\n", 'eslint.rules.mjs': 'export default {};\n',
            'a.test.mjs': "import test from 'node:test';test('x',()=>{});\n", **OTHER}),
}


class Repo:
    def __init__(self, name, case):
        self.home = tmp / name
        self.root = self.home / 'r'
        self.root.mkdir(parents=True)
        self.home.chmod(0o700)
        self.env = dict(HOME=str(self.home), TMPDIR=str(self.home), XDG_RUNTIME_DIR=str(self.home),
                        PATH=os.environ['PATH'], CLAUDE_CODE_SESSION_ATTENDED='1')
        for path, text in case['files'].items():
            (self.root / path).write_text(text)
        (self.root / '.gitignore').write_text('node_modules/\n.venv/\n__pycache__/\n.pytest_cache/\n')
        config = {'coverage': {'enabled': False}, 'complexity': {'enabled': False}, **case['config']}
        (self.root / 'squeal.config.json').write_text(json.dumps(config))
        if case['npm']:
            self.do('npm', 'install', '--no-audit', '--no-fund', '--silent', *case['npm'])
        else:
            (self.root / 'node_modules').mkdir()
        if case.get('venv'):
            self.do('python3', '-m', 'venv', '.venv')
            self.do('.venv/bin/pip', 'install', '-q', 'pytest')
        self.do('git', 'init', '-qb', 'main')
        self.do('git', 'add', '-A')
        self.do('git', '-c', 'user.name=T', '-c', 'user.email=t@example.org', 'commit', '-qm', 'init')

    def do(self, *args, **more):
        out = sp.run(args, cwd=self.root, env=self.env, text=True, capture_output=True, timeout=300, **more)
        if out.returncode and not more:
            print('  EXIT', out.returncode, args, (out.stdout + out.stderr)[-600:])
        return out.returncode, out.stdout

    def cli(self, *args):
        return self.do(*([plugin] if side == 'rust' else [plugin + '/bin/squeal']), *args)

    def hook(self, name, event):
        payload = json.dumps(dict(cwd=str(self.root), session_id='s', hook_event_name=event, source='startup',
                                  tool_calls=[{'tool_name': 'Edit'}]))
        if side == 'rust':
            cmd = [plugin, 'hook', 'claude-code', name]
        else:
            cmd = ['node', '--disable-warning=ExperimentalWarning', f'{plugin}/dist/{name}.mjs']
        code, out = self.do(*cmd, input=payload)
        try:
            return json.loads(out)['hookSpecificOutput']['additionalContext'] if out.strip() else ''
        except (ValueError, KeyError):
            return out


for name, case in CASES.items():
    r = Repo(name, case)
    r.hook('session-start', 'SessionStart')
    tests = [f for f in case['files'] if 'test' in f and f.endswith(('.mjs', '.js', '.py'))]
    code, out = r.cli('status', '--wait', '60000', tests[0])
    print('CASE', side, name, 'first wait', code, out.strip().splitlines()[-1][:160] if out.strip() else '')
    r.hook('post-tool-batch', 'PostToolBatch')
    for path in [*case['files'], 'squeal.config.json']:
        file = r.root / path
        text = file.read_text()
        note = '\n' if path.endswith('.json') else '\n; x\n' if path.endswith('.ini') else '\n# x\n' if path.endswith('.py') else '\n// x\n'
        file.write_text(text + note)
        time.sleep(.6)
        code, _ = r.cli('status', '--wait', '60000', tests[0])
        said = ''
        for _ in range(4):
            said += r.hook('post-tool-batch', 'PostToolBatch') + '\n'
            time.sleep(.4)
        hint = [line for line in said.splitlines() if 'No result for' in line]
        print('EDIT', side, name, path, 'wait', code, 'HINT ' + hint[0] if hint else '-')
    r.cli('stop')

"""Small Jest projects: what has to make a stored result invalid (row 032-1301).
In each one `bad` makes the test fail; the text it has before is the repair.

files; bad: path to its text then, None while it is not there. Of the first run: absent.
tests: the test files asked for. keep: a test file that `bad` must not touch.
b: a second test file, which the project always has.
config: more fields of the entry in squeal.config.json, bad_config: those of the edit.
shell, bad_shell: variables of the session. argv: options of the run by hand.
ignored: what Git ignores. entries: the whole list of projects.
cached: Jest itself keeps its old output here, so its answer with a cache is the right one."""
import json

ONE, TWO = 'module.exports = 1;\n', 'module.exports = 2;\n'
NODE = {'testEnvironment': 'node'}


def check(value, first='', name='test/a.test.js'):
    return {name: f'{first}\ntest("a", () => expect({value}).toBe(1));\n'}


def conf(**more):
    return {'jest.config.js': f'module.exports = {json.dumps(NODE | more)};\n'}


def raw(fields, first=''):
    return {'jest.config.js': f'{first}\nmodule.exports = {{ testEnvironment: "node", {fields} }};\n'}


def package(name, version, text):
    return {f'node_modules/{name}/package.json': json.dumps({'name': name, 'version': version, 'main': 'index.js'}),
            f'node_modules/{name}/index.js': text,
            'package-lock.json': json.dumps({'lockfileVersion': 3, 'packages': {f'node_modules/{name}': {'version': version}}})}


def transform(to, key=True):
    # A transformer of one's own puts what its output depends on into its cache key.
    own = ''', getCacheKey: (text, file, options) => crypto.createHash("sha1")
  .update([text, file, options.configString, String(to), fs.readFileSync(__filename)].join("\\n")).digest("hex")'''
    return f'''const crypto = require("crypto"), fs = require("fs");
const to = {to};
module.exports = {{ process: (text) => ({{ code: text.replaceAll("VALUE", to) }}){own if key else ""} }};
'''


def babel(to):
    return 'module.exports = %s;\n' % json.dumps({'plugins': [['./plugin.js', {'to': to}]]})


def plugin(to):
    return ('module.exports = ({ types: t }, options) => ({ visitor: { Identifier(at) {\n'
            f'  if (at.node.name === "VALUE") at.replaceWith(t.numericLiteral({to}));\n}} }} }});\n')


def environment(value):
    return ('const { TestEnvironment } = require("jest-environment-node");\n'
            'module.exports = class extends TestEnvironment {\n'
            f'  constructor(...given) {{ super(...given); this.global.v = {value}; }}\n}};\n')


def snapshot(value):
    return f'// Jest Snapshot v1, https://jestjs.io/docs/snapshot-testing\n\nexports[`a 1`] = `{value}`;\n'


SNAPSHOT = {'test/a.test.js': 'test("a", () => expect(1).toMatchSnapshot());\n'}
REQUIRED = check('require("../src/v")')
GLOBAL = check('v')
SET = check('Number(process.env.V)')
B = 'test/b.test.js'
READ = 'const fs = require("fs"), path = require("path");\nconst data = path.join(__dirname, "../data");'
RESOLVER = '''module.exports = {
  resolveSnapshotPath: (test, ending) => test.replace("/test/", "/snaps/") + ending,
  resolveTestPath: (snap, ending) => snap.slice(0, -ending.length).replace("/snaps/", "/test/"),
  testPathForConsistencyCheck: "x/test/a.test.js",
};
'''
DOTENV = '''const fs = require("fs"), path = require("path");
for (const name of [".env", ".env.local"]) {
  const file = path.join(__dirname, name);
  if (fs.existsSync(file)) process.env.V = fs.readFileSync(file, "utf8").trim().split("=")[1];
}
'''
LISTED = {'coverage': {'enabled': True}, 'complexity': {'enabled': True}}

CASES = {
    # Modules
    'the source': dict(files=REQUIRED | {'src/v.js': ONE}, bad={'src/v.js': TWO}, keep=B),
    'an import of an import': dict(
        files=REQUIRED | {'src/v.js': 'module.exports = require("./deep/w");\n', 'src/deep/w.js': ONE},
        bad={'src/deep/w.js': TWO}, keep=B),
    'a JSON file that is required': dict(
        files=check('require("../data/v.json").v') | {'data/v.json': '{"v":1}'}, bad={'data/v.json': '{"v":2}'}, keep=B),
    'a native ES module': dict(
        files=conf(testMatch=['**/test/*.test.?(m)js']) | {'src/v.mjs': 'export default 1;\n'}
        | check('v', 'import v from "../src/v.mjs";', 'test/a.test.mjs'),
        bad={'src/v.mjs': 'export default 2;\n'}, tests=['test/a.test.mjs'], keep=B,
        config={'env': {'NODE_OPTIONS': '--experimental-vm-modules'}}),
    'a package of the workspace': dict(
        files=check('require("lib")') | {'packages/lib/package.json': '{"name":"lib","main":"v.js"}', 'packages/lib/v.js': ONE},
        links={'node_modules/lib': '../packages/lib'}, bad={'packages/lib/v.js': TWO}, keep=B),
    'an installed package and the lockfile': dict(
        files=check('require("dep")') | package('dep', '1.0.0', ONE), bad=package('dep', '2.0.0', TWO)),  # With Jest the whole install is in the key of each test file.
    'a new file that takes over an import': dict(
        files=REQUIRED | {'src/v.json': '1'}, bad={'src/v.js': TWO}, keep=B),
    'a new file in moduleDirectories': dict(
        files=conf(moduleDirectories=['own', 'node_modules']) | check('require("dep")') | package('dep', '1.0.0', ONE),
        bad={'own/dep.js': TWO}),
    'a computed require that is there later': dict(
        files=check('v', 'let v = 1;\ntry { v = require(require("path").join(__dirname, "gen/x.cjs")); } catch {}'),
        bad={'test/gen/x.cjs': TWO}),
    # The configuration
    'a value of the configuration': dict(files=conf(globals={'v': 1}) | GLOBAL, bad=conf(globals={'v': 2})),
    'the configuration in package.json': dict(
        files={'jest.config.js': None, 'package.json': '{"name":"app","jest":{"globals":{"v":1}}}'} | GLOBAL,
        bad={'package.json': '{"name":"app","jest":{"globals":{"v":2}}}'}, config={'config': 'package.json'}),
    'a file that the configuration imports': dict(
        files=raw('globals: { v: require("./config/v") }') | GLOBAL | {'config/v.js': ONE}, bad={'config/v.js': TWO}),
    'a file that the configuration reads': dict(
        files=raw('globals: JSON.parse(require("fs").readFileSync(__dirname + "/v.json", "utf8"))') | GLOBAL | {'v.json': '{"v":1}'},
        bad={'v.json': '{"v":2}'}),
    'what a local preset imports': dict(
        files=conf(preset='./preset/jest-preset.js') | GLOBAL | {'preset/v.js': ONE,
                                                  'preset/jest-preset.js': 'module.exports = { globals: { v: require("./v") } };\n'},
        bad={'preset/v.js': TWO}),
    'the version of an installed preset': dict(
        files=conf(preset='own') | GLOBAL | package('own', '1.0.0', '')
        | {'node_modules/own/jest-preset.js': 'module.exports = { globals: { v: 1 } };\n'},
        bad=package('own', '2.0.0', '') | {'node_modules/own/jest-preset.js': 'module.exports = { globals: { v: 2 } };\n'}),
    'projects with roots of their own': dict(
        files=raw('projects: ["one", "two"].map((name) => ({ displayName: name, testEnvironment: "node", rootDir: __dirname + "/" + name }))')
        | check('require("../src/v")', name='one/test/a.test.js') | {'one/src/v.js': ONE},
        bad={'one/src/v.js': TWO}, tests=['one/test/a.test.js'], b='two/test/b.test.js', keep='two/test/b.test.js',
        entries=[{'name': name, 'config': 'jest.config.js', 'project': name} for name in ('one', 'two')],
        argv=['--selectProjects', 'one']),
    'a source outside of roots': dict(
        files=conf(roots=['<rootDir>/pkg/test']) | check('require("../../lib/v")', name='pkg/test/a.test.js') | {'lib/v.js': ONE},
        bad={'lib/v.js': TWO}, tests=['pkg/test/a.test.js'], b='pkg/test/b.test.js', keep='pkg/test/b.test.js'),
    # Setup
    'a setup file': dict(
        files=conf(setupFiles=['<rootDir>/setup.js']) | GLOBAL | {'setup.js': 'globalThis.v = 1;\n'},
        bad={'setup.js': 'globalThis.v = 2;\n'}),
    'what a setup file after the environment imports': dict(
        files=conf(setupFilesAfterEnv=['<rootDir>/setup.js']) | GLOBAL
        | {'setup.js': 'globalThis.v = require("./lib/v");\n', 'lib/v.js': ONE}, bad={'lib/v.js': TWO}),
    'the global setup': dict(
        files=conf(globalSetup='<rootDir>/setup.js') | SET | {'setup.js': 'module.exports = () => { process.env.V = "1"; };\n'},
        bad={'setup.js': 'module.exports = () => { process.env.V = "2"; };\n'}),
    'what the global setup imports': dict(
        files=conf(globalSetup='<rootDir>/setup.js') | SET
        | {'setup.js': 'module.exports = () => { process.env.V = String(require("./lib/v")); };\n', 'lib/v.js': ONE},
        bad={'lib/v.js': TWO}),
    'a test environment of its own': dict(
        files=conf(testEnvironment='<rootDir>/env.js') | GLOBAL | {'env.js': environment(1)}, bad={'env.js': environment(2)}),
    'what the test environment imports': dict(
        files=conf(testEnvironment='<rootDir>/env.js') | GLOBAL | {'env.js': environment('require("./lib/v")'), 'lib/v.js': ONE},
        bad={'lib/v.js': TWO}),
    'the environment that a test file names': dict(
        files=check('v', '/** @jest-environment ./env.js */') | {'env.js': environment(1)}, bad={'env.js': environment(2)}),
    # Transforms; Jest's own cache stays between the runs
    'a transformer': dict(
        files=conf(transform={r'\.js$': '<rootDir>/transform.js'}) | check('VALUE') | {'transform.js': transform(1)},
        bad={'transform.js': transform(2)}),
    'a transformer without a cache key': dict(
        files=conf(transform={r'\.js$': '<rootDir>/transform.js'}) | check('VALUE') | {'transform.js': transform(1, key=False)},
        bad={'transform.js': transform(2, key=False)}, cached=True),
    'what the transformer imports': dict(
        files=conf(transform={r'\.js$': '<rootDir>/transform.js'}) | check('VALUE')
        | {'transform.js': transform('require("./lib/v")'), 'lib/v.js': ONE}, bad={'lib/v.js': TWO}),
    'the Babel configuration': dict(
        files=check('VALUE') | {'plugin.js': plugin('options.to'), 'babel.config.js': babel(1)}, bad={'babel.config.js': babel(2)}),
    'the plugin of the Babel configuration': dict(
        files=check('VALUE') | {'plugin.js': plugin(1), 'babel.config.js': babel(0)}, bad={'plugin.js': plugin(2)}, cached=True),
    'a .babelrc.json that appears': dict(
        files=check('typeof VALUE === "undefined" ? 1 : VALUE') | {'plugin.js': plugin('options.to')},
        bad={'.babelrc.json': '{"plugins":[["./plugin.js",{"to":2}]]}'}),
    # Resolution and mocks
    'the target of moduleNameMapper': dict(
        files=conf(moduleNameMapper={'^lib$': '<rootDir>/src/v.js'}) | check('require("lib")') | {'src/v.js': ONE},
        bad={'src/v.js': TWO}),  # The configuration names the file, so it is in the key of each test file.
    'a new file for an earlier target of moduleNameMapper': dict(
        files=conf(moduleNameMapper={'^lib/(.*)$': ['<rootDir>/over/$1', '<rootDir>/src/$1']}) | check('require("lib/v")')
        | {'src/v.js': ONE}, bad={'over/v.js': TWO}, keep=B),
    'a resolver of its own': dict(
        files=conf(resolver='<rootDir>/resolver.js') | check('require("lib")') | {
            'src/v.js': ONE, 'src/w.js': TWO,
            'resolver.js': 'module.exports = (name, o) => o.defaultResolver(name === "lib" ? __dirname + "/src/v.js" : name, o);\n'},
        bad={'resolver.js': 'module.exports = (name, o) => o.defaultResolver(name === "lib" ? __dirname + "/src/w.js" : name, o);\n'}),
    'a file in __mocks__': dict(
        files=check('require("../src/v")', 'jest.mock("../src/v");') | {'src/v.js': 'module.exports = 3;\n', 'src/__mocks__/v.js': ONE},
        bad={'src/__mocks__/v.js': TWO}, keep=B),
    'a file in __mocks__ that appears': dict(
        files=check('require("../src/v").f() ?? 1', 'jest.mock("../src/v");') | {'src/v.js': 'exports.f = () => 3;\n'},
        bad={'src/__mocks__/v.js': 'exports.f = () => 2;\n'}),
    'a mock of a package that appears': dict(
        files=check('require("dep")') | package('dep', '1.0.0', ONE), bad={'__mocks__/dep.js': TWO}),
    # Files that a test reads
    'a snapshot file': dict(
        files=SNAPSHOT | {'test/__snapshots__/a.test.js.snap': snapshot(1)}, bad={'test/__snapshots__/a.test.js.snap': snapshot(2)}, keep=B),
    'a snapshot where a resolver puts it': dict(
        files=conf(snapshotResolver='<rootDir>/snaps.js') | SNAPSHOT | {'snaps.js': RESOLVER, 'snaps/a.test.js.snap': snapshot(1)},
        bad={'snaps/a.test.js.snap': snapshot(2)}, keep=B),
    'a file that a test reads': dict(
        files=check('Number(fs.readFileSync(data + "/v.txt", "utf8"))', READ) | {'data/v.txt': '1\n'}, bad={'data/v.txt': '2\n'}, keep=B),
    'a file that a test looks for and that appears': dict(
        files=check('fs.existsSync(data + "/v.txt") ? 2 : 1', READ), bad={'data/v.txt': ''}, keep=B),
    'a new file in a folder that a test lists': dict(
        files=check('fs.readdirSync(data).length', READ) | {'data/v.txt': ''}, bad={'data/w.txt': ''}, keep=B),
    'an env file that Git ignores': dict(
        files=conf(setupFiles=['<rootDir>/setup.js']) | SET | {'setup.js': DOTENV, '.env': 'V=1\n'}, bad={'.env': 'V=2\n'}, ignored='.env*\n'),
    'an env file that Git ignores and that appears': dict(
        files=conf(setupFiles=['<rootDir>/setup.js']) | SET | {'setup.js': DOTENV, '.env': 'V=1\n'}, bad={'.env.local': 'V=2\n'}, ignored='.env*\n'),
    # Variables and coverage
    'a variable of the project': dict(files=SET, config={'env': {'V': '1'}}, bad_config={'env': {'V': '2'}}),
    'the time zone of the shell': dict(files=check('new Date(0).getHours() + 1'), shell={'TZ': 'UTC'}, bad_shell={'TZ': 'Asia/Tokyo'}),
    'a variable of the shell': dict(files=SET, shell={'V': '1'}, bad_shell={'V': '2'}),
    'the source, with coverage': dict(files=REQUIRED | {'src/v.js': ONE}, bad={'src/v.js': TWO}, keep=B, more=LISTED),
}

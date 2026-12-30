"""outside.py <runner>: a preload outside the worktree in the NODE_OPTIONS that the daemon inherits. 0.1.812, then a published beta."""
import sqlite3, glob; from probe import *
V = os.environ['BETA']; KIND = sys.argv[1]
NT = 'import test from "node:test"; import {a} from "./a.mjs"; test("t",()=>{ if (a!==1||!globalThis.booted) throw Error("NOT BOOTED"); });\n'
KINDS = {
  'node-test': ({'nodeTest': [{'name': 'app', 'include': ['*.test.mjs']}]}, 'a.test.mjs', NT),
  'vitest': ({}, 'a.test.mjs', 'import {test} from "vitest"; import {a} from "./a.mjs"; test("t",()=>{ if (a!==1) throw Error("NO"); });\n'),
  'jest': ({'jest': [{'name': 'app', 'config': 'jest.config.cjs'}]}, 'a.test.js', 'const {a}=require("./a.cjs"); test("t",()=>{ if (a!==1) throw Error("NO"); });\n'),
  'pytest': ({'pytest': [{'name': 'app', 'include': ['test_*.py'], 'python': '.venv/bin/python'}]}, 'test_a.py', 'def test_t(): assert True\n'),
}
CONFIG, TEST, TEXT = KINDS[KIND]
def project(w, name):
    w.p = p = f'{w.dir}/{name}'; os.mkdir(p); w.sh('git', 'init', '-q', cwd=p)
    pkg = '{"name":"probe","private":true%s}' % (',"type":"module"' if KIND in ('node-test', 'vitest') else '')
    w.put('package.json', pkg)
    if KIND in ('vitest', 'jest'):
        d = f'{RT}/{KIND}'
        if not os.path.isdir(d):
            os.mkdir(d); open(d + '/package.json', 'w').write(pkg); w.sh('npm', 'install', '--ignore-scripts', '--no-audit', '--no-fund', {'vitest': 'vitest@5.0.3', 'jest': 'jest@30.0.5'}[KIND], cwd=d)
        for f in ('package.json', 'package-lock.json'): shutil.copy(f'{d}/{f}', p)
        shutil.copytree(d + '/node_modules', p + '/node_modules', symlinks=True)
    elif KIND == 'node-test': os.mkdir(p + '/node_modules')
    else:
        if not os.path.isdir(f'{RT}/venv'): w.sh('python3', '-m', 'venv', f'{RT}/venv'); w.sh(f'{RT}/venv/bin/pip', 'install', '-q', 'pytest==8.4.2')
        os.symlink(f'{RT}/venv', p + '/.venv')
    w.put('.gitignore', 'node_modules\n.venv\n__pycache__\n'); w.put('squeal.config.json', json.dumps({**CONFIG, 'baseline': {'onStart': 'lookup-then-run-missing'}, 'coverage': {'enabled': False}}))
    w.put('a.mjs', 'export const a = 1;\n'); w.put('a.cjs', 'exports.a = 1;\n'); w.put(TEST, TEXT)
    if KIND == 'jest': w.put('jest.config.cjs', 'module.exports={testEnvironment:"node"};\n')
    if KIND == 'vitest': w.put('vitest.config.mjs', 'export default {test:{include:["*.test.mjs"]}};\n')
    w.sh('git', 'add', '.'); w.sh('git', 'commit', '-qm', 'fixture')
def ask(w, what, options, *cmd):
    env = {'NODE_OPTIONS': options} if options else {}
    t = time.time(); r = w.sh('squeal', *(cmd or ('status', '--wait', '12000', TEST)), env=env, check=False)
    last = [l for l in r.stdout.strip().splitlines() if l.strip()]
    say(f'   {what}: rc={r.returncode} in {time.time()-t:.1f}s |', ' / '.join(last[:4])[:420]); return r
def logs(w):
    for f in sorted(glob.glob(w.p + '/.git/squeal/logs/*')):
        if os.path.isfile(f):
            for l in open(f, errors='replace').read().splitlines()[-400:]:
                if any(x in l for x in ('relative git name', 'runner lost', 'dropped', 'Cannot find module')): say('   LOG', os.path.basename(f), l[:330]); break
def outside_rows(w):
    for f in glob.glob(w.p + '/.git/squeal/*.sqlite'):
        db = sqlite3.connect(f'file:{f}?mode=ro', uri=True); db.text_factory = lambda b: b.decode(errors='replace')
        for (t,) in db.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall():
            hit = [r for r in db.execute(f'SELECT * FROM "{t}"').fetchall() if '"../' in repr(r) or "'../" in repr(r)]
            for r in hit[:3]: x = repr(r); at = x.find('../'); say('   ROW', t, len(hit), x[max(0, at-160):at+160])
def case(w, name, options, boot, edit):
    print(f'::group::{name}', flush=True); say('CASE', V if w.beta else '0.1.812', name, options)
    if w.beta: w.p = f'{w.dir}/s-{name}'; say(' the project that 0.1.812 left')
    else: project(w, 's-' + name)
    for again in ((0, 1) if w.beta else (0,)):
        if again: project(w, 'f-' + name); say(' a fresh project')
        ask(w, 'start', options, 'start'); ask(w, 'first', options); outside_rows(w); logs(w)
        if edit:
            old = open(boot).read(); open(boot, 'w').write('// edited\n' + old); time.sleep(1); ask(w, 'after an edit of the outside file', options)
            print(''.join(f'      {l}\n' for l in w.sh('squeal', 'why', TEST, env={'NODE_OPTIONS': options}, check=False).stdout.splitlines()[:14]), flush=True); open(boot, 'w').write(old); time.sleep(1); ask(w, 'taken back', options)
        ask(w, 'stop', options, 'stop'); ask(w, 'start from the same shell', options, 'start'); ask(w, 'again from the same shell', options); logs(w); ask(w, 'stop', None, 'stop'); ask(w, 'start from a shell without it', None, 'start')
        r = ask(w, 'from a shell without it', None); expect(r.returncode == (1 if KIND == 'node-test' else 0), 'the control has a result'); ask(w, 'stop', None, 'stop')
    print('::endgroup::', flush=True)
w = World('outside ' + KIND); w.beta = False; w.install_old(); o = w.dir + '/out dir'; os.mkdir(o); q = w.dir + '/out'; os.mkdir(q)
for d in (o, q):
    for f, x in (('boot.cjs', 'globalThis.booted = 1;\n'), ('boot.mjs', 'globalThis.booted = 1;\n'), ('two.cjs', 'require("./three.cjs"); globalThis.booted = 1;\n'), ('three.cjs', 'exports.x = 1;\n')): open(f'{d}/{f}', 'w').write(x)
CASES = [('equals', f'--require={q}/boot.cjs', q + '/boot.cjs', True)]
if KIND == 'node-test': CASES += [
    ('quoted', f'--require "{o}/boot.cjs"', o + '/boot.cjs', False), ('import', f'--import=file://{q}/boot.mjs', q + '/boot.mjs', False), ('short', f'-r {q}/boot.cjs', q + '/boot.cjs', False),
    ('second', f'--require={q}/two.cjs', q + '/three.cjs', True), ('device', '--require /dev/null', '/dev/null', False), ('missing', f'--require={q}/none.cjs', q + '/none.cjs', False)]
for c in CASES: case(w, *c)
old = f'{SRC}/old/{V}'
w.sh('sh', old + '/install.sh', '--native', '--version', V, '--yes', '--claude', '--codex', env=dict(SQUEAL_RELEASE_SOURCE=old), show=True); say('NOW', w.version()); w.beta = True
for c in CASES: case(w, *c)
w.close()
sys.exit(bool(FAILS))

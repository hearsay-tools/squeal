"""Independent CLI driver. Runs only in the GitHub runner's private scratch."""
import argparse, json, os, pathlib, random, shutil, signal, sqlite3, subprocess, tempfile, time, traceback

P = pathlib.Path
parser = argparse.ArgumentParser()
parser.add_argument('--source', required=True)
parser.add_argument('--steps', type=int, default=50)
parser.add_argument('--seed', type=int, default=1)
parser.add_argument('--variant', default='head')
parser.add_argument('--interruptions', action='store_true')
parser.add_argument('--barriers', action='store_true')
parser.add_argument('--old-bin')
args = parser.parse_args()
source = P(args.source).resolve()
out = P(os.environ['RUNNER_TEMP']) / 'probe-results'
out.mkdir(exist_ok=True)
log = (out / f'{args.variant}-{args.seed}.jsonl').open('w', buffering=1)
def record(**v):
    log.write(json.dumps(v, default=str) + '\n')
    print(json.dumps(v, default=str), flush=True)

def command(cmd, root, env=None, timeout=90):
    p = subprocess.run([str(s) for s in cmd], cwd=root, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
    return p

def put(root, name, text):
    p = root / name
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text)

def git(root, *argv):
    p = command(['git', '-c', 'user.name=Review', '-c', 'user.email=review@example.invalid', *argv], root)
    assert p.returncode == 0, (argv, p.stderr)

def fixture(root):
    put(root, '.gitignore', 'node_modules/\n.hidden/\n__pycache__/\n.pytest_cache/\n')
    put(root, 'package.json', '{"type":"module","private":true}')
    put(root, 'squeal.config.json', json.dumps({'coverage': {'enabled': False}, 'inputs': {'n/read.test.mjs': ['.hidden/data', '.hidden/absent', '.hidden/switch'], 'py/test_read.py': ['.hidden/data', '.hidden/absent'], 'py/test_list.py': ['listed/**/*.val']}, 'baseline': {'onStart': 'lookup-then-run-missing'}, 'nodeTest': [{'name': 'nt', 'include': ['n/*.test.mjs']}], 'pytest': [{'name': 'py', 'python': os.environ['REVIEW_PYTHON'], 'include': ['py/test_*.py']}]}))
    put(root, 'vitest.config.mjs', "export default {test:{include:['v/*.test.mjs'],cache:false,maxWorkers:1}};")
    put(root, 'pyproject.toml', '[project]\nname="review"\nversion="0.0.0"\n[tool.pytest.ini_options]\ntestpaths=["py"]\n')
    put(root, 'v/parts/a.mjs', 'export default 1;')
    put(root, 'v/parts/skip-b.mjs', 'export default 2;')
    put(root, 'v/glob.test.mjs', "import {test,expect} from 'vitest';const found=import.meta.glob(['./parts/**/*.mjs','!./parts/**/skip-*.mjs'],{eager:true,import:'default'});test('glob',()=>{expect(Object.values(found).every(x=>x===1)).toBe(true)});")
    put(root, 'v/read.test.mjs', "import {test,expect} from 'vitest';import fs from 'node:fs';test('read',async()=>{await new Promise(r=>setTimeout(r,220));expect(fs.readFileSync('.hidden/data','utf8').trim()).toBe('1');const names=fs.readdirSync('listed');for(const n of names)if(n.endsWith('.val'))expect(fs.readFileSync('listed/'+n,'utf8').trim()).toBe('1');});")
    put(root, 'n/read.test.mjs', "import test from 'node:test';import assert from 'node:assert/strict';import fs from 'node:fs';test('read',async()=>{await new Promise(r=>setTimeout(r,220));assert.equal(fs.readFileSync('.hidden/data','utf8').trim(),'1');if(fs.existsSync('.hidden/absent'))assert.equal(fs.readFileSync('.hidden/absent','utf8').trim(),'1');if(fs.readFileSync('.hidden/switch','utf8').trim()==='1'){const m=await eval('imp'+'ort(\"../src/dynamic.cjs\")');assert.equal(m.default,1)}});")
    put(root, 'n/link.test.mjs', "import test from 'node:test';import assert from 'node:assert/strict';import n from '../src/link.mjs';test('link',()=>assert.equal(n,1));")
    put(root, 'src/one.mjs', 'export default 1;')
    put(root, 'src/two.mjs', 'export default 2;')
    put(root, 'src/dynamic.cjs', 'module.exports=1;')
    (root / 'src/link.mjs').symlink_to('one.mjs')
    put(root, 'listed/a.val', '1')
    put(root, 'py/test_read.py', "from pathlib import Path\nimport time\ndef test_read():\n time.sleep(.22)\n assert Path('.hidden/data').read_text().strip()=='1'\n p=Path('.hidden/absent')\n assert not p.exists() or p.read_text().strip()=='1'\n")
    put(root, 'py/test_list.py', "from pathlib import Path\ndef test_list():\n assert all(p.read_text().strip()=='1' for p in Path('listed').glob('**/*.val'))\n")
    put(root, 'unrelated.mts', 'export default 1;')
    if args.seed % 4 in (1, 2):
        policy = json.loads((root / 'squeal.config.json').read_text())
        del policy['pytest']
        put(root, 'squeal.config.json', json.dumps(policy))
        shutil.rmtree(root / 'py')
        (root / 'pyproject.toml').unlink()
    hidden(root)

def hidden(root):
    put(root, '.hidden/data', '1')
    put(root, '.hidden/switch', '0')
    nm = root / 'node_modules'
    if not nm.exists():
        nm.symlink_to(source / 'node_modules', target_is_directory=True)

TESTS = ['v/glob.test.mjs', 'v/read.test.mjs', 'n/read.test.mjs', 'n/link.test.mjs', 'py/test_read.py', 'py/test_list.py']

if args.seed % 4 in (1, 2):
    TESTS = TESTS[:4]

class Leg:
    def __init__(self, base):
        self.base = base
        self.home = base / 'home'
        self.home.mkdir(mode=0o700)
        self.env = {k: os.environ[k] for k in ('PATH', 'LANG') if k in os.environ}
        self.env.update(HOME=str(self.home), TMPDIR=str(base), XDG_RUNTIME_DIR=str(self.home), GIT_NO_REPLACE_OBJECTS='1', SQUEAL_RUNNER_HOST=str(source / 'plugins/claude-code/dist/cli/squeal.mjs'))
        self.cli = [str(source / 'rust/target/debug/squeal')]
        if args.variant == 'stable':
            self.cli = ['node', str(source / 'stable-bundle/plugins/claude-code/dist/cli/squeal.mjs')]
        self.root = base / 'repo'
        self.root.mkdir()
        git(self.root, 'init', '-q')
        fixture(self.root)
        git(self.root, 'add', '-A')
        git(self.root, 'commit', '-qm', 'initial')
        git(self.root, 'branch', 'original')
        git(self.root, 'checkout', '-qb', 'alternate')
        put(self.root, 'src/dynamic.cjs', 'module.exports=2;')
        git(self.root, 'commit', '-qam', 'alternate')
        git(self.root, 'checkout', '-q', 'original')
        self.roots = [self.root]
        if args.seed % 2 == 0:
            for i in (1, 2):
                peer = base / f'peer-{i}'
                git(self.root, 'worktree', 'add', '-q', '--detach', str(peer), 'original')
                hidden(peer)
                self.roots.append(peer)
        self.pid = None

    def call(self, root, *argv, timeout=90):
        return command([*self.cli, *argv], root, self.env, timeout)

    def status(self, root, wait=False):
        opts = ['status', '--json', *TESTS]
        if wait:
            opts.extend(['--wait', '60000'])
        p = self.call(root, *opts)
        try:
            value = json.loads(p.stdout)
        except Exception:
            raise AssertionError(('status parse', p.returncode, p.stdout, p.stderr))
        assert 'selection' in value, value
        return value

    def settle(self, root):
        end = time.monotonic() + 240
        last = None
        waited = False
        began = time.monotonic()
        while time.monotonic() < end:
            if not waited and time.monotonic()-began>40:
                last = self.status(root, wait=True)
                waited = True
            else:
                last = self.status(root)
            rows = last['selection'].get('testFiles', [])
            if len(rows) == len(TESTS) and all(f.get('state') == 'current' for f in rows):
                return last
            time.sleep(.2)
        raise AssertionError(('did not settle', root.name, last))

    def fresh(self, root):
        fresh = self.base / 'fresh'
        if fresh.exists():
            shutil.rmtree(fresh)
        shutil.copytree(root, fresh, symlinks=True, ignore=shutil.ignore_patterns('.git', 'node_modules', '__pycache__', '.pytest_cache'))
        (fresh / 'node_modules').symlink_to(source / 'node_modules', target_is_directory=True)
        values = {}
        for path in TESTS:
            if path.startswith('v/'):
                cmd = ['node', source / 'node_modules/vitest/vitest.mjs', 'run', path, '--maxWorkers=1']
            elif path.startswith('n/'):
                cmd = ['node', '--test', path]
            else:
                cmd = [os.environ['REVIEW_PYTHON'], '-m', 'pytest', '-q', path]
            p = command(cmd, fresh, self.env)
            assert p.returncode in (0, 1), ('fresh setup', path, p.returncode, p.stdout, p.stderr)
            values[path] = 'pass' if p.returncode == 0 else 'fail'
            if p.returncode: record(event='fresh-failure', path=path, output=(p.stdout+p.stderr)[-2500:])
        shutil.rmtree(fresh)
        return values

    def compare(self, root, state, step):
        actual = self.fresh(root)
        rows = state['selection']['testFiles']
        shown = {f['path']: f.get('verdict') for f in rows if f.get('state') == 'current'}
        wrong = {path: {'shown': verdict, 'fresh': actual.get(path)} for path, verdict in shown.items() if verdict == 'pass' and actual.get(path) != 'pass'}
        record(variant=args.variant, seed=args.seed, step=step, tree=root.name, revision=state.get('revision'), shown=shown, fresh=actual, wrong=wrong)
        # Keep the identical sequence running on all controls. A mismatch is
        # attributed only after comparing the same seed/step on base and stable.
        if wrong: record(event='MISMATCH', seed=args.seed, step=step, tree=root.name, wrong=wrong)
        assert len(shown) == len(TESTS), ('incomplete comparison', shown)

    def close(self):
        for root in self.roots:
            self.call(root, 'stop', timeout=30)


def mutate(root, kind, value, step):
    if kind == 0:
        put(root, 'unrelated.mts', f'export default {step};')
    elif kind == 1:
        put(root, 'v/parts/a.mjs', f'export default {value};')
    elif kind == 2:
        put(root, f'v/parts/new-{step % 4}.mjs', f'export default {value};')
    elif kind == 3:
        choices = sorted((root / 'v/parts').glob('new-*.mjs'))
        if choices: choices[0].unlink()
        else: put(root, 'v/parts/new-0.mjs', 'export default 2;')
    elif kind == 4:
        choices = sorted((root / 'v/parts').glob('new-*.mjs'))
        if choices: choices[0].rename(root / f'v/parts/new-{step + 100}.mjs')
    elif kind == 5:
        put(root, 'v/parts/skip-b.mjs', f'export default {value};')
    elif kind == 6:
        put(root, '.hidden/data', str(value))
    elif kind == 7:
        p = root / '.hidden/absent'
        if p.exists(): p.unlink()
        else: put(root, '.hidden/absent', str(value))
    elif kind == 8:
        p = root / 'src/link.mjs'
        p.unlink()
        p.symlink_to('two.mjs' if value == 2 else 'one.mjs')
    elif kind == 9:
        put(root, 'src/one.mjs', f'export default {value};')
    elif kind == 10:
        (root / 'src/one.mjs').chmod(0o755 if value == 2 else 0o644)
    elif kind == 11:
        put(root, f'listed/sub{step % 3}/a.val', str(value))
    elif kind == 12:
        put(root, 'vitest.config.mjs', "export default {test:{include:['v/*.test.mjs'],cache:false,maxWorkers:1}};\n" + f'// {step}\n')
    elif kind == 13:
        put(root, 'package.json', json.dumps({'type': 'module', 'private': True, 'review': step}))
    elif kind == 14:
        put(root, 'package-lock.json', json.dumps({'name': 'review', 'lockfileVersion': 3, 'packages': {'': {'name': 'review', 'version': '1.0.0'}}, 'review': step}))
    elif kind == 15:
        put(root, 'v/parts/a.gen.mjs', f'export default {value};')
        put(root, '.gitignore', 'node_modules/\n.hidden/\n__pycache__/\n.pytest_cache/\n*.gen.mjs\n')
    elif kind == 16:
        git(root, 'add', '-A')
        git(root, 'commit', '-qm', f'save-{step}', '--allow-empty')
        git(root, 'checkout', '-q', '--detach', 'alternate' if step % 2 else 'original')
    elif kind == 17:
        put(root, '.hidden/switch', '1')
        put(root, 'src/dynamic.cjs', f'module.exports={value};')
    elif kind == 18:
        put(root, 'listed/a.val', str(value))

rng = random.Random(args.seed)
base = P(tempfile.mkdtemp(prefix='independent-', dir=os.environ['RUNNER_TEMP']))
leg = None
try:
    leg = Leg(base)
    for root in leg.roots:
        p = leg.call(root, 'start')
        record(event='start', tree=root.name, code=p.returncode, stdout=p.stdout, stderr=p.stderr)
        assert p.returncode == 0
        p = leg.call(root, 'run', '--all', '--wait', '60000')
        record(event='initial', tree=root.name, code=p.returncode, stdout=p.stdout[-1500:], stderr=p.stderr[-1500:])
        leg.compare(root, leg.settle(root), -1)
    for step in range(args.steps):
        root = rng.choice(leg.roots)
        kind = step % 19 if step < 19 else rng.randrange(19)
        value = rng.choice([1, 2])
        record(event='edit', step=step, kind=kind, tree=root.name, value=value)
        mutate(root, kind, value, step)
        # Saves spaced 0.2--2 seconds. Every fifth edit overlaps a running read.
        time.sleep(rng.uniform(.2, 2))
        if step % 5 == 4:
            put(root, '.hidden/data', str(value))
            time.sleep(.2)
            put(root, '.hidden/data', str(3-value))
        for tree in leg.roots:
            leg.compare(tree, leg.settle(tree), step)
    if args.interruptions:
        # A foreground daemon gives this driver an exact process handle.
        leg.close()
        daemons = []
        def start_owned(root):
            target = (out / f'daemon-{args.variant}-{args.seed}-{root.name}.log').open('a')
            proc = subprocess.Popen([*leg.cli, 'daemon', str(root)], cwd=root, env=leg.env, stdout=target, stderr=target)
            daemons.append((proc, target))
            time.sleep(.25)
            p = leg.call(root, 'start')
            assert p.returncode == 0, (p.stdout, p.stderr)
            assert proc.poll() is None, ('foreground daemon died', proc.returncode)
            return proc
        owner = start_owned(leg.root)
        for tree in leg.roots:
            if tree != leg.root: leg.call(tree, 'start')
            leg.settle(tree)
        def pause_before_commit():
            # External ptrace only: the candidate binary and sources stay exact.
            writer = source / 'rust/crates/squeal-daemon/src/journal/batch.rs'
            line = next(i+1 for i,l in enumerate(writer.read_text().splitlines()) if 'cursor: Some(cursor),' in l)
            markers = [base / n for n in ('gdb-armed', 'gdb-stopped', 'gdb-release')]
            for marker in markers: marker.unlink(missing_ok=True)
            armed, stopped, release = markers
            transcript = open(out / f'gdb-{args.variant}-{args.seed}.log', 'a')
            cmds = ['set pagination off', 'set auto-load off', 'handle SIGCHLD nostop noprint pass',
                    'handle SIGPIPE nostop noprint pass', f'tbreak {writer}:{line}',
                    f'shell touch {armed}', 'continue', 'bt 5',
                    f'shell touch {stopped}',
                    f'shell while test ! -f {release}; do sleep 0.02; done', 'detach']
            debugger = subprocess.Popen(['sudo','-n','gdb','--batch','--quiet','--nx','-p',str(owner.pid),
                                        *[x for c in cmds for x in ('-ex',c)]], stdout=transcript, stderr=transcript)
            def wait_for(marker):
                end=time.monotonic()+30
                while time.monotonic()<end:
                    if marker.exists(): return
                    assert debugger.poll() is None, ('gdb ended before barrier', debugger.returncode)
                    time.sleep(.02)
                raise AssertionError(('gdb barrier timeout', marker.name))
            wait_for(armed)
            return debugger, transcript, stopped, release, wait_for
        db_path = leg.root / '.git/squeal/store.sqlite' 
        for cycle in range(13):
            target = rng.choice(leg.roots)
            if args.barriers:
                debugger, transcript, stopped, release, wait_for = pause_before_commit()
                put(target, '.hidden/data', str(1 + cycle % 2))
                # Always force a real first edit, even when data was equal.
                put(target, 'unrelated.mts', f'export default {cycle+100};')
                wait_for(stopped)
                put(target, '.hidden/data', str(2 - cycle % 2))
            else:
                db = sqlite3.connect(db_path, timeout=30)
                db.execute('BEGIN IMMEDIATE')
                put(target, '.hidden/data', str(1 + cycle % 2))
                time.sleep(.2 + rng.random() * .2)
            owner.kill()
            if args.barriers:
                # A ptracer must resume/detach before the kernel reaps SIGKILL.
                release.touch(); debugger.wait(timeout=15); transcript.close()
            else:
                db.rollback(); db.close()
            owner.wait(timeout=10)
            record(event='kill', cycle=cycle, tree=target.name, sql='after SQL before COMMIT via external debugger' if args.barriers else 'writer excluded by BEGIN IMMEDIATE')
            owner = start_owned(leg.root)
            for tree in leg.roots:
                leg.call(tree, 'start')
                leg.compare(tree, leg.settle(tree), f'kill-{cycle}')
        for cycle in range(7):
            target = rng.choice(leg.roots)
            if args.barriers:
                debugger, transcript, stopped, release, wait_for = pause_before_commit()
                put(target, '.hidden/data', str(1 + cycle % 2))
                put(target, 'unrelated.mts', f'export default {cycle+200};')
                wait_for(stopped)
            else:
                db = sqlite3.connect(db_path, timeout=30)
                db.execute('BEGIN IMMEDIATE')
                put(target, '.hidden/data', str(1 + cycle % 2))
                time.sleep(.3)
            # Keep the writer barred while a second save supersedes its look.
            put(target, '.hidden/data', str(2 - cycle % 2))
            time.sleep(.2)
            if args.barriers:
                release.touch(); debugger.wait(timeout=15); transcript.close()
            else:
                db.rollback(); db.close()
            record(event='stall', cycle=cycle, tree=target.name, sql='edit after SQL before COMMIT via external debugger' if args.barriers else 'two edits while writer excluded')
            for tree in leg.roots:
                leg.compare(tree, leg.settle(tree), f'stall-{cycle}')
        leg.close()
        for proc, target in daemons:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)
            target.close()
    if args.variant == 'head' and args.old_bin:
        leg.close()
        for name, cli in [('stable', ['node', str(source / 'stable-bundle/plugins/claude-code/dist/cli/squeal.mjs')]), ('beta255', [args.old_bin]), ('head-again', [str(source / 'rust/target/debug/squeal')])]:
            leg.cli = cli
            for tree in leg.roots:
                p = leg.call(tree, 'start')
                assert p.returncode == 0, (name, p.stdout, p.stderr)
                leg.compare(tree, leg.settle(tree), 'reopen-' + name)
            leg.close()
            record(event='reopen-PASS', version=name)
    record(event='COMPLETED', steps=args.steps, trees=len(leg.roots), seed=args.seed, variant=args.variant)
except Exception:
    record(event='FAIL', error=traceback.format_exc())
    raise
finally:
    if leg:
        try: leg.close()
        except Exception: record(event='cleanup-error', error=traceback.format_exc())
    shutil.rmtree(base)

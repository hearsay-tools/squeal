"""032-1425, run from a pnpm checkout: python3 waits.py BASE MERGE [scenes|measure|repair].
Use an isolated machine. Each of BASE and MERGE is an absolute CLI path. The
fixture repositories and their separate homes stay in TMPDIR for inspection.
"""
import concurrent.futures as cf
import json
import os
from pathlib import Path
import select
import shutil
import signal
import sqlite3
import statistics
import subprocess as sp
import sys
import tempfile
import time

BASE, MERGE = sys.argv[1:3]
MODE = sys.argv[3] if len(sys.argv) > 3 else 'both'
TEST = 'tests/invoice.test.mjs'
BRIDGE = 'src/amount.mjs'
NEW = 'src/promo.mjs'
MISSING = 'src/unused.mjs'
# The fixture has a transitive import. A generated setting outside the tree
# switches the inner edge. The runner signals the parent on its first lookup,
# and in the stop scene it never answers. No daemon log polling.
VITE = '''import fs from 'node:fs';
const home=process.env.HOME, root=import.meta.dirname;
const mode=fs.readFileSync(home+'/route','utf8');
let signalled=false;
export default {test:{include:['tests/*.test.mjs'],maxWorkers:1,cache:false},
 plugins:[{name:'price-book',configResolved(config){
   const plugin=config.plugins.find(p=>p.name==='alias');
   const previous=plugin.resolveId.handler??plugin.resolveId;
   plugin.resolveId=async function(id,...args){
     if(id!=='./rates.mjs')return previous.call(this,id,...args);
     if(mode!=='base'&&!signalled){
       signalled=true;
       fs.writeFileSync(home+'/signal','!');
       if(mode==='stuck')await new Promise(()=>setInterval(()=>{},1000));
       await new Promise(resolve=>setTimeout(resolve,3000));
     }
     return root+'/src/'+(mode==='base'?'list':'promo')+'.mjs';
   };
 }}]};'''


def install(root):
    modules = Path('node_modules').resolve()
    target = root/'node_modules'
    (target/'.pnpm').mkdir(parents=True)
    store = modules/'.pnpm'
    os.symlink(os.readlink(modules/'vitest'), target/'vitest')
    shutil.copy(store/'lock.yaml', target/'.pnpm/lock.yaml')
    queue = [(modules/'vitest').resolve()]
    while queue:
        entry = queue.pop().relative_to(store).parts[0]
        dest = target/'.pnpm'/entry
        if dest.exists():
            continue
        shutil.copytree(store/entry, dest, symlinks=True, copy_function=os.link)
        for path in (store/entry).rglob('*'):
            if path.is_symlink() and path.resolve().is_relative_to(store):
                queue.append(path.resolve())


class Project:
    def __init__(self, binary, vitest):
        self.binary = binary
        self.home = Path(tempfile.mkdtemp(dir=os.environ['TMPDIR']))
        self.root = self.home/'app'
        self.root.mkdir()
        self.db = self.root/'.git/squeal/store.sqlite'
        self.env = dict(PATH=os.environ['PATH'], HOME=str(self.home), TMPDIR=str(self.home),
                        XDG_RUNTIME_DIR=str(self.home), GIT_NO_REPLACE_OBJECTS='1')
        self.vitest = vitest
        self.git('init', '-q')
        for folder in ['src', 'tests']:
            (self.root/folder).mkdir()
        self.put('.gitignore', 'node_modules/\n')
        self.put('package.json', '{"type":"module"}')
        self.put(NEW, 'export default 0;')
        self.put(MISSING, 'export default 71;')
        self.put('src/list.mjs', 'export default 1;')
        runner = 'vitest' if vitest else 'node:test'
        self.put(TEST, f"import {{test}} from '{runner}';import n from '../{BRIDGE}';"
                 "test('invoice',()=>{if(n!==1)throw Error('wrong price')});")
        self.put(BRIDGE, "export {default} from './rates.mjs';" if vitest else
                 "export {default} from './list.mjs';")
        policy = dict(coverage=dict(enabled=False), complexity=dict(enabled=False),
                      baseline=dict(onStart='lookup-then-run-missing'))
        if vitest:
            self.put('vitest.config.mjs', VITE)
            self.put('src/static.mjs', 'export default 7;')
            for i in range(3):
                self.put(f'tests/a{i}.test.mjs', "import {test} from 'vitest';"
                         "import '../src/static.mjs';test('list',()=>{});")
            (self.home/'route').write_text('base')
            os.mkfifo(self.home/'signal')
            self.fd = os.open(self.home/'signal', os.O_NONBLOCK | os.O_RDWR)
            install(self.root)
        else:
            policy['nodeTest'] = [dict(name='ledger', include=['tests/*.test.mjs'])]
        self.put('squeal.config.json', json.dumps(policy))
        self.git('add', '.')
        self.git('-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','seed')

    def git(self, *args):
        sp.run(['git', *args], env=self.env, cwd=self.root, check=True)

    def put(self, name, data):
        (self.home/'incoming').write_text(data)
        (self.home/'incoming').replace(self.root/name)

    def run(self, *args, data=None):
        now = time.monotonic()
        result = sp.run([self.binary, *args], env=self.env, cwd=self.root, input=data,
                        timeout=40, capture_output=True, text=True)
        return result, round((time.monotonic()-now)*1000, 1)

    def ok(self, *args):
        result, _ = self.run(*args)
        assert not result.returncode, (args, result.stdout, result.stderr)
        return result.stdout

    def wait(self, name='', limit=15000, verbose=True):
        paths = [name] if name else []
        result, ms = self.run('status', '--json', '--wait', str(limit), *paths)
        out = json.loads(result.stdout)
        wait = out.get('wait', {})
        if verbose:
            print(name or 'pathless', limit, 'exit', result.returncode, ms, 'ms',
                  'imports', out.get('unconfirmedImports'), 'counts', out.get('testFileCounts'),
                  'wait', wait, 'text', result.stderr.strip(), flush=True)
        if name:
            assert wait == out['selection'] and wait['code'] == result.returncode
        return result.returncode, ms, out

    def seed(self):
        self.ok('start')
        self.ok('run', 'tests', '--wait', '30000')
        assert self.wait(TEST, verbose=False)[0] == 0

    def switch(self, fresh, mode):
        self.ok('stop')
        if fresh:
            new = self.home/'other'
            self.git('worktree','add','--detach','-q',str(new))
            self.root = new
            if self.vitest:
                install(new)
        if self.vitest:
            (self.home/'route').write_text(mode)
        else:
            self.put(BRIDGE, "export {default} from './promo.mjs';")
        print('start', self.ok('start'), flush=True)
        if self.vitest:
            assert select.select([self.fd], [], [], 12)[0], 'runner never asked'
            os.read(self.fd, 1)

    def runs(self):
        with sqlite3.connect(f'file:{self.db}?mode=ro', uri=True) as db:
            return db.execute('select count(*) from runs').fetchone()[0]

    def logs(self):
        for log in self.db.parent.rglob('*.log'):
            for line in log.read_text(errors='replace').splitlines():
                if 'taken over' in line or 'confirmed here' in line or 'stored for other' in line:
                    print(line[:230])


def case(binary, vitest, fresh, mode):
    print('CASE', binary, 'vitest' if vitest else 'node', 'new' if fresh else 'restart', mode, flush=True)
    p = Project(binary, vitest)
    try:
        p.seed()
        p.switch(fresh, mode)
        with cf.ThreadPoolExecutor(5) as pool:
            if mode == 'stuck':
                print(p.ok('status'))
                hook = json.dumps(dict(session_id='r1425', cwd=str(p.root), source='startup',
                                       hook_event_name='SessionStart'))
                print('hook', p.run('hook','codex','session-start',data=hook)[0].stdout)
                for ms in [2500, 1, 0, 25, 250]:
                    p.wait('', ms)
                print('short text', p.run('status','--wait','1')[0].stdout)
                p.wait('src/static.mjs', 1200)
                p.wait(TEST, 1200)
                p.wait(MISSING, 1200)
                held = pool.submit(p.wait, TEST, 9000)
                p.wait(TEST, 350)
                print('held before stop', not held.done(), p.run('stop'))
                held.result()
            else:
                names = [TEST, 'tests', BRIDGE, NEW, MISSING]
                pending = [pool.submit(p.wait, name) for name in names]
                if mode == 'edit':
                    p.wait(TEST, 300)
                    p.put('src/static.mjs', 'export default 11;')
                print('exits', [f.result()[0] for f in pending])
                print('rest', p.wait(TEST)[0])
    finally:
        p.run('stop')
        p.logs()
        if vitest:
            os.close(p.fd)


def measure():
    both = [Project(b, False) for b in [BASE, MERGE]]
    try:
        for p in both:
            p.seed()
        before = [p.runs() for p in both]
        samples = [[], []]
        for i in range(40):
            for index in [i%2, 1-i%2]:
                p = both[index]
                p.put('src/list.mjs', f'export default 1; // {i}')
                row = []
                for name in [TEST, '']:
                    code, ms, status = p.wait(name, verbose=False)
                    assert code == 0 and not status.get('unconfirmedImports'), (i, code, status['wait'])
                    row.append(ms)
                samples[index].append(row)
        for index, p in enumerate(both):
            print('MEASURE', p.binary, 'median ms', list(map(statistics.median, zip(*samples[index]))),
                  'runs', p.runs()-before[index], 'pairs', samples[index])
    finally:
        for p in both:
            p.run('stop')


def repair():
    p = Project(MERGE, True)

    def regular():
        code, _, status = p.wait('', 2500)
        assert code == 0 and status['wait']['outcome'] == 'quiet'
        assert not any(key.startswith('unconfirmed') for row in [status, status['wait']] for key in row)
        text = p.ok('status', '--wait', '2500')
        print('ordinary', text)
        assert 'all 4 test files current' in text and 'failure may still come' not in text

    def open_list(ms, silent=False):
        code, _, status = p.wait('', ms)
        wait = status['wait']
        assert code == 0 and wait['complete'] is False
        untold = status.get('unconfirmedUntold')
        assert untold == wait.get('unconfirmedUntold')
        if ms == 0 or silent:
            assert untold is True
        # The previous owner need not have stored all three unrelated marks yet.
        assert 1 <= status['unconfirmedImports'] == wait['unconfirmedImports'] <= 4
        if untold:
            assert status['unconfirmedImports'] == 4
        assert 'failure may still come' in status['unconfirmedNote']
        text = p.ok('status', '--wait', str(ms))
        print('pathless text', ms, text)
        lines = [line for line in text.splitlines() if 'known failures' in line.lower()]
        assert len(lines) == 2 and all('failure may still come' in line and 'current' not in line for line in lines)
        assert p.wait(TEST, ms)[0] == 3

    try:
        p.seed()
        regular()
        p.switch(False, 'stuck')
        for ms in [0, 1, 25, 2500]:
            open_list(ms)
        # Pause only the daemon that serves the private fixture.
        found = []
        for proc in Path('/proc').glob('[0-9]*/cmdline'):
            try:
                args = proc.read_bytes().split(b'\0')
            except (FileNotFoundError, ProcessLookupError, PermissionError):
                continue
            if b'--serve-live-inherited' in args and os.fsencode(p.root/'.git') in args:
                found.append(int(proc.parent.name))
        pid, = found
        os.kill(pid, signal.SIGSTOP)
        try:
            open_list(1000, True)
            result, _ = p.run('status')
            print('silent plain', result.stdout)
            assert 'No verdict' in result.stdout and 'all 4 test files current' not in result.stdout
        finally:
            os.kill(pid, signal.SIGCONT)
    finally:
        p.run('stop')
        os.close(p.fd)


if MODE == 'repair':
    repair()
elif MODE != 'measure':
    for binary, vitest, fresh, mode in [
        (MERGE, True, False, 'stuck'), (MERGE, True, False, 'change'),
        (MERGE, True, True, 'change'), (MERGE, True, True, 'edit'),
        (MERGE, False, False, 'change'), (MERGE, False, True, 'change'),
        (BASE, True, False, 'change'), (BASE, True, False, 'stuck')]:
        case(binary, vitest, fresh, mode)
if MODE not in ('scenes', 'repair'):
    measure()

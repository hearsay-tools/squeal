"""One restart with a relative directory import. All repositories are scratch."""
import concurrent.futures as cf
import json, os, shutil, sqlite3, subprocess as sp, sys, tempfile, time
from pathlib import Path

# Copy only the installed Vitest closure, retaining pnpm's relative links.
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


cli = Path('rust/target/debug/squeal').resolve()
home = Path(tempfile.mkdtemp(dir=os.environ['TMPDIR']))
root = home/'fixture'
root.mkdir()
env = dict(PATH=os.environ['PATH'], HOME=str(home), TMPDIR=str(home),
           XDG_RUNTIME_DIR=str(home), GIT_NO_REPLACE_OBJECTS='1', NO_COLOR='1')

def put(p, data):
    p = root/p
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(data)

def call(*args, check=False):
    t = time.monotonic()
    r = sp.run(args, cwd=root, env=env, text=True, capture_output=True, timeout=55)
    if check and r.returncode: raise RuntimeError((args, r.stdout[-900:], r.stderr[-900:]))
    return r, round((time.monotonic()-t)*1000)

def git(*args):
    call('git','-c','user.name=Review','-c','user.email=test@example.org',*args,check=True)

def show(*args, check=False):
    r,ms=call(cli,*args,check=check)
    print('CLI',args,r.returncode,ms,(r.stdout+r.stderr).strip()[:850]); return r.returncode

def named(*names):
    r,ms=call(cli,'status','--wait','18000','--json',*names)
    j=json.loads(r.stdout); w=j['wait']; assert w==j['selection'] and r.returncode==w['code']
    return (names,r.returncode,ms,j.get('unconfirmedImports'),w,r.stderr.strip()[:500])

def plain():
    r,ms=call('node','node_modules/vitest/vitest.mjs','run',test)
    print('VITEST',r.returncode,ms,(r.stdout+r.stderr)[-1350:]); return r.returncode

def runs():
    with sqlite3.connect(f'file:{root}/.git/squeal/store.sqlite?mode=ro', uri=True) as db:
        print('RUN COUNT',db.execute('select count(*) from runs').fetchone()[0])

def logs():
    lines=[]
    for folder in [root/'.git/squeal', home/'.local']:
        for f in folder.rglob('*.log'):
            lines.extend(l for l in f.read_text(errors='replace').splitlines() if 'walks of test files' in l)
    print('WALKS',lines[-14:]); print('MARKS',[f.stat().st_size for f in (root/'.git').rglob('*.marks')]); return lines

test='tests/invoice.test.mjs'
bridge='lib/price.mjs'
put('package.json','{"type":"module","private":true,"devDependencies":{"vitest":"5.0.3"}}')
put('.gitignore','node_modules/\n')
put('vitest.config.mjs',"export default {test:{include:['tests/*.test.mjs'],maxWorkers:1,cache:false}};")
put('squeal.config.json','{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"complexity":{"enabled":false}}')
put('rates/package.json','{"name":"rates","main":"../lib/defaults.mjs"}')
put('lib/defaults.mjs','export default 1;')
put(bridge,"export {default} from '../rates';")
put(test,"import {test,expect} from 'vitest';import price from '../lib/price.mjs';test('invoice',()=>expect(price).toBe(1));")
put('tests/control.test.mjs',"import {test} from 'vitest';test('control',()=>{});")
git('init','-qb','initial');git('add','.');git('commit','-qm','seed')
install(root)
print('MODE',sys.argv[1]);assert plain()==0
time.sleep(.25)
try:
    show('start',check=True); show('run','tests','--wait','30000',check=True)
    print('SEED',named(test));time.sleep(1);runs();logs()
    if sys.argv[1]=='restart':show('stop',check=True)
    git('switch','-qc','release')
    put('rates.mjs','export default 2;')
    git('add','rates.mjs');git('commit','-qm','provide rate override')
    if sys.argv[1]=='restart':show('start',check=True)
    with cf.ThreadPoolExecutor(5) as pool:
        waits=[pool.submit(named,*args) for args in [(test,),('tests',),(bridge,),('rates.mjs',),(test,'tests/control.test.mjs')]]
        for w in waits: print('FIRST',w.result())
    time.sleep(2);print('REST',named(test));print('RESTSOURCE',named('rates.mjs'));print('CONTROL',named('tests/control.test.mjs'));runs();logs()
    show('run','tests',test,'--wait','20000');runs();logs()
finally:
    show('stop')
assert plain()==1

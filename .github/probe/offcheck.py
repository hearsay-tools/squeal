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
original=root
candidate=cli
if os.getenv('OLD'): cli=Path(os.environ['OLD']).resolve()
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
    with sqlite3.connect(f'file:{original}/.git/squeal/store.sqlite?mode=ro', uri=True) as db:
        print('RUN COUNT',db.execute('select count(*) from runs').fetchone()[0])

def logs():
    lines=[]
    for folder in [original/'.git/squeal', home/'.local']:
        for f in folder.rglob('*.log'):
            lines.extend(l for l in f.read_text(errors='replace').splitlines() if 'walks of test files' in l)
    print('WALKS',lines[-14:]); print('MARKS',[f.stat().st_size for f in (original/'.git').rglob('*.marks')]); return lines

test='tests/invoice.test.mjs'
case=sys.argv[1]
print('CASE',case)
one='export default 1;';two='export default 2;'
directory='{"name":"rates","main":"../lib/defaults.mjs"}'
bridge='lib/price.mjs'; spec='../rates'; target='rates.mjs'; changed=two; extra=''; custom=None
pkg={'name':'invoice','type':'module','private':True,'devDependencies':{'vitest':'5.0.3'}}
put('lib/defaults.mjs',one);put('lib/higher.mjs',two);put('rates/package.json',directory)
if case=='imports':
    pkg['imports']={'#src/*':'./lib/*.mjs'};spec='#src/defaults';target='package.json'
    changed=json.dumps({**pkg,'imports':{'#src/*':{'default':'./lib/higher.mjs'}}})
elif case=='exports':
    spec='unit/fee';put('units/package.json',json.dumps({'name':'unit','type':'module','exports':{'./*':'./*.mjs'}}));put('units/fee.mjs',one);put('units/new.mjs',two)
    target='units/package.json';changed=json.dumps({'name':'unit','type':'module','exports':{'./*':'./new.mjs'}})
elif case=='alias':
    spec='@app/rates';extra="resolve:{alias:{'@app':process.cwd()}},"
elif case=='alias-query':
    spec='@app/rates?plain';extra="resolve:{alias:{'@app':process.cwd()}},"
elif case=='expression':
    spec='@app/rates';extra="resolve:{alias:[{find:/^@app\\/(.*)$/,replacement:process.cwd()+'/$1'}]},"
elif case=='ts-path':
    spec='@app/rates';extra='resolve:{tsconfigPaths:true},';bridge='lib/price.ts';put('tsconfig.json',json.dumps({'compilerOptions':{'paths':{'@app/*':['./*']},'allowJs':True}}))
elif case=='extensions':
    extra="resolve:{extensions:['.ts','.js','.mjs','.json']},";spec='../cost';put('cost.js',one);target='cost.ts'
elif case=='js-comes':
    spec='../cost.js';put('cost.ts',one);target='cost.js'
elif case=='index':
    spec='../table';put('table/index.js',one);target='table/index.mjs'
elif case=='manifest-new':
    spec='../table';put('table/index.mjs',one);target='table/package.json';changed='{"main":"../lib/higher.mjs"}'
elif case=='manifest-gone':
    put('rates/index.mjs',two);target='rates/package.json'
elif case=='link':
    spec='../active/code.mjs';put('v1/code.mjs',one);put('v2/code.mjs',two);(root/'active').symlink_to('v1');target='active'
elif case=='link-inside':
    spec='../active/rates';put('v1/rates/package.json','{"main":"../../lib/defaults.mjs"}');(root/'active').symlink_to('v1');target='v1/rates.mjs'
elif case=='absent':
    custom="let value=1; try { value=(await import('../absent.mjs')).default; } catch {} export default value;"; target='absent.mjs'
elif case=='dynamic':custom="export default (await import('../rates')).default;"
elif case=='paren':custom="export default (await import(('../rates'))).default;"
elif case=='const':bridge='lib/price.ts';custom="export default (await import('../rates' as const)).default;"
elif case=='ts-nonnull':bridge='lib/price.ts';custom="export default (await import('../rates'!)).default;"
elif case=='nested':
    put('rates/package.json','{"main":"../second"}');put('second/package.json',directory);target='second.mjs'
elif case=='query':spec='../rates?plain'
elif case=='escaped':spec='../r\\u0061tes'
elif case=='deep':
    spec='../outer';put('outer/package.json','{"main":"./inner"}');put('outer/inner/package.json','{"main":"../../lib/defaults.mjs"}');target='outer/inner.mjs'
elif case in ('same','rates'):pass
else:raise ValueError(case)
put('package.json',json.dumps(pkg));put('.gitignore','node_modules/\n')
put('vitest.config.mjs',"export default {"+extra+"test:{include:['tests/*.test.mjs'],maxWorkers:1,cache:false}};")
put('squeal.config.json','{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"complexity":{"enabled":false}}')
put(bridge,custom or "export {default} from '"+spec+"';")
put(test,"import {test,expect} from 'vitest';import price from '../"+bridge+"';test('invoice',()=>expect(price).toBe(1));")
put('tests/control.test.mjs',"import {test} from 'vitest';test('control',()=>{});")
git('init','-qb','initial');git('add','.');git('commit','-qm','seed')
install(root)
if case=='exports':(root/'node_modules/unit').symlink_to('../units')
assert plain()==0
import hashlib,re
mode=sys.argv[2];print('MODE',mode)
def marks():
    return [(f.stat().st_size, hashlib.sha256(f.read_bytes()).hexdigest()) for f in (original/'.git').rglob('*.marks')]
try:
    time.sleep(.3); show('start',check=True); show('run','tests','--wait','30000',check=True)
    seed=named(test);print('SEED',seed);assert seed[1]==0;time.sleep(1.2);runs();logs()
    if mode not in ('worktree','live'):show('stop',check=True)
    before=marks();print('BEFORE',before)
    cli=candidate
    if mode in ('worktree','newcold'):
        at=home/'other';git('worktree','add','-qb','release',str(at));root=at;install(root)
    elif case!='same':git('switch','-qc','release')
    if case!='same':
        put(target,changed);git('add','-A');git('commit','-qm','new rate')
    if mode!='live':show('start',check=True)
    with cf.ThreadPoolExecutor(5) as pool:
        waits=[pool.submit(named,*args) for args in [(test,),('tests',),(bridge,),(target,),(test,'tests/control.test.mjs')]]
        first=[w.result() for w in waits]
        for f in first: print('FIRST',f)
    time.sleep(2);rest=named(test);print('REST',rest);source=named(target);print('RESTSOURCE',source);control=named('tests/control.test.mjs');print('CONTROL',control);runs();logs()
    run=show('run','tests',test,'--wait','20000');runs();lines=logs()
finally:
    show('stop')
    if mode=='worktree':
        root=original;print('ORIGINAL',named(test));show('stop');root=at
expected=plain();after=marks();print('AFTER',after)
print('RESULT',case,mode,'plain',expected,'first',[f[1] for f in first],'rest',rest[1],'source',source[1],'control',control[1],'run',run,'unchanged marks',before==after)
assert expected==int(case!='same') and rest[1]==run==expected and control[1]==0
assert before==after and bool(before)==(mode=='marks')
assert not any(re.search(r'\b[1-9]\d* of those taken over were made here before',l) for l in lines)
if expected:
    assert all(f[1]!=0 for f in first)
    if case=='rates':assert [f[1] for f in first]==[1]*5 and source[1]==1
else:assert first[0][1]==0
if mode=='previous':
    assert sum('0 taken over from other worktrees' in line and '2 made here in all' in line for line in lines)==2
    assert any('0 of those taken over were made here before' in line and '2 made here in all' in line for line in lines)
    assert any('0 of 2 marked as made here' in line for line in lines)
else:assert any('all confirmed here' in l for l in lines)

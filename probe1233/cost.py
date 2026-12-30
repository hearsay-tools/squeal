"""cost.py <package> <work>: rows and bytes per save with 2,500 test files. Rows: all tables of the store before and after, compared by row."""
import contextlib, json, os, re, shutil, sqlite3, subprocess as sp, sys, time
from pathlib import Path
pkg, base = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(); F = 2500
base.mkdir(parents=True); (base/'home').mkdir(); (base/'tmp').mkdir(); (base/'run').mkdir(mode=0o700); one = base/'w1'; (one/'src').mkdir(parents=True); (one/'node_modules').mkdir()
env = dict(HOME=str(base/'home'), PATH=f'{os.path.dirname(shutil.which("node"))}:/usr/bin:/bin', TMPDIR=str(base/'tmp'), XDG_RUNTIME_DIR=str(base/'run'), LANG='C.UTF-8', GIT_CONFIG_NOSYSTEM='1',
  **{f'GIT_{a}_{b}': 'load@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
def sh(*a, wait=300): p = sp.run([str(x) for x in a], cwd=one, env=env, capture_output=True, text=True, timeout=wait); return (p.stdout+p.stderr).strip()
(one/'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='app', include=['test/*.test.mjs'])], coverage=dict(enabled=False), lint=dict(enabled=False))))
(one/'package.json').write_text('{"type":"module"}'); (one/'.gitignore').write_text('node_modules/\n'); (one/'test').mkdir()
for i in range(F):
    (one/f'src/m{i}.mjs').write_text('export const v = 1;\n')
    (one/f'test/f{i:04}.test.mjs').write_text(f"import test from 'node:test';\nimport {{v}} from '../src/m{i}.mjs';\ntest('f{i} works',()=>{{ if(!v) throw 1; }});\n")
sh('git','init','-q','-b','main'); sh('git','add','.'); sh('git','commit','-qm','first'); time.sleep(2.5)
db = lambda: contextlib.closing(sqlite3.connect(f'file:{one}/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=10))
def dump():
    with db() as d:
        d.execute('begin'); names = [r[0] for r in d.execute("select name from sqlite_master where type='table' and name not like 'sqlite_%'")]
        return {n: {r[0]: r[1:] for r in d.execute(f'select rowid,* from "{n}"')} if 'without rowid' not in d.execute('select sql from sqlite_master where name=?',(n,)).fetchone()[0].lower()
                else {r: () for r in d.execute(f'select * from "{n}"')} for n in names}
def wrote():
    n = 0
    for p in Path('/proc').iterdir():
        with contextlib.suppress(OSError, ValueError):
            if p.name.isdigit() and str(pkg) in (p/'cmdline').read_bytes().decode(errors='replace') + os.readlink(p/'exe'): n += int(re.search(r'wchar: (\d+)', (p/'io').read_text())[1])
    return n
print(sh(pkg/'bin/squeal','start')[:200])
end = time.monotonic()+400
while time.monotonic() < end:
    time.sleep(1)
    with contextlib.suppress(sqlite3.OperationalError), db() as d:
        if d.execute('select count(key) from test_file_keys').fetchone()[0] >= F: break
print('listed', sh(pkg/'bin/squeal','status')[:300]); time.sleep(20)
a = wrote(); time.sleep(10); idle = (wrote()-a)/10; print('idle bytes/s', idle)
for i in range(6):
    before, w, t = dump(), wrote(), time.monotonic()
    (one/f'src/m{i*7}.mjs').write_text(f'export const v = 1; // save {i}\n')
    said = sh(pkg/'bin/squeal','status','--wait','60000',f'test/f{i*7:04}.test.mjs').splitlines()[-1][:120]
    took = time.monotonic()-t; time.sleep(8); mb = (wrote()-w - idle*(time.monotonic()-t))/1e6; after = dump(); n = {}
    for k in after:
        x, y = before.get(k, {}), after[k]; c = sum(x.get(r, 0) != y[r] for r in y) + sum(r not in y for r in x)
        if c: n[k] = c
    print('SAVE', i, 'rows', sum(n.values()), 'MB', round(mb, 2), f'answer {took:.1f} s', n, '|', said, flush=True)
sh(pkg/'bin/squeal','stop')

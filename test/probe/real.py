import contextlib, json, os, shutil, sqlite3, subprocess as sp, sys, threading, time
from pathlib import Path
sq, side = Path(sys.argv[1]).resolve(), sys.argv[2]
B = Path(os.environ['RUNNER_TEMP']) / sys.argv[3]; H = B / 'home'
for d in (H, B / 'tmp', B / 'run'): d.mkdir(parents=True)
(B / 'run').chmod(0o700)
env = dict(HOME=str(H), PATH=f"{os.path.dirname(shutil.which('node'))}:/usr/bin:/bin", TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8',
           GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
def run(cwd, *a, wait=300):
    p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait); return p.returncode, (p.stdout + p.stderr).strip()
def must(cwd, *a):
    c, o = run(cwd, *a)
    if c: raise SystemExit(f'{a[:3]}: {c} {o[-1500:]}')
    return o
def say(**k): print('REAL', side, json.dumps(k), flush=True)
one, two, solo = B / 'one', B / 'two', B / 'solo'
mode=sys.argv[3]
r='import.meta.dirname'
config={
 'array':r'''resolve:{alias:[{find:/^util\/(.*)$/,replacement:r+'/src/u/$1'},{find:/^u(til)$/,replacement:r+'/src/u/u$1.ts'},{find:/^app:(.*)$/,replacement:r+'/src/$1'},{find:/^\.\/virt-(.*)$/,replacement:r+'/src/$1'},{find:/^\/app\/(.*)$/,replacement:r+'/src/$1'},{find:'fs',replacement:r+'/src/u'}]}''',
 'object':'''resolve:{alias:{util:r+'/src/u','app:gone':r+'/src/gone.ts','./virt-x':r+'/src/x.ts','/app':r+'/src'}}''',
 'custom':'''resolve:{alias:[{find:'custom',replacement:r+'/src',customResolver(source){return existsSync(source+'.ts')?source+'.ts':null}}]}''',
 'plugin':'''plugins:[{name:'mine',resolveId(id){if(id==='magic'&&existsSync(r+'/src/x.ts')) return r+'/src/x.ts'}}]''',
 'cross':'''resolve:{alias:[{find:/^app:(.*)$/,replacement:r+'/src/$1'}]}''',
 'builtin':'''resolve:{alias:{util:r+'/src/u'}}''',
}
CASES={'exact':'util','sub':'util/gone','colon':'app:gone','relative':'./virt-x','slash':'/app/x'}
if mode=='custom': CASES={'custom':'custom/x'}
if mode=='plugin': CASES={'plugin':'magic'}
if mode=='cross': CASES={'colon':'app:gone'}
if mode=='array': CASES['string']='fs/gone'
if mode=='builtin': CASES={'sub':'util/gone'}
if mode in ("colon","upgrade"): config[mode]=config["cross"];CASES={"colon":"app:gone"}
if mode.startswith("further"):
    config[mode]=r"""resolve:{alias:[{find:/^\/@app\/(.*)$/,replacement:r+'/src/$1'},{find:/^\.hidden\/(.*)$/,replacement:r+'/src/$1'},{find:/^\.\/virt:(.*)$/,replacement:r+'/src/$1'},{find:/^\/app:(.*)$/,replacement:r+'/src/$1'},{find:/^data:(x)$/,replacement:r+'/src/$1'},{find:/^https:\/\/e\.example\/(.*)$/,replacement:r+'/src/$1'}]}"""
    CASES={"at":"/@app/x","dot":".hidden/x","relative":"./virt:x","slash":"/app:x","data":"data:x","web":"https://e.example/x"}
if mode.startswith("real"):
    config[mode]=r"resolve:{alias:[{find:/^\.\/real\.ts$/,replacement:r+'/src/x.ts'}]}"; CASES={"real":"./real.ts"}
CASES['control']='../src/m'
lazy = lambda name, spec: f"import {{ expect, it }} from 'vitest';\nconst m = await import('{spec}').catch(() => ({{ v: 1 }}));\nit('{name}', () => expect(m.v ?? 1).toBe(1));\n"
files = {'.gitignore':'node_modules/\n','package.json':json.dumps(dict(name='fixture',private=True,type='module',devDependencies=dict(vitest='5.0.3',vite='8.4.0'))),
'vitest.config.mjs':"import {existsSync} from 'node:fs'; const r=import.meta.dirname; export default {"+config[mode]+",test:{include:['test/*.test.ts'],maxWorkers:2}};\n",
'squeal.config.json':'{"coverage":{"enabled":false}}','src/m.ts':'export const v=1;','src/u/here.ts':'export const v=1;','test/real.ts':'export const v=1;'}
for n,s in CASES.items(): files[f'test/{n}.test.ts']=lazy(n,s)
for i in range(32): files[f'test/a{i:02}.test.ts']=lazy('other','../src/m')
more={f'src/{n}.ts':'export const v=2;' for n in ('u/util','u/other','u/gone','gone','x')}
def write(root, all):
    for p, t in all.items(): (root / p).parent.mkdir(parents=True, exist_ok=True); (root / p).write_text(t)
write(one, files)
def install(t):
    d=t/'node_modules'; d.mkdir()
    for p in ('.pnpm','vitest','vite','@vitest'):
        src=Path.cwd()/'node_modules'/p
        if src.exists(): must(B,'cp','-al',src,d)
install(one)
say(mode=mode,config=config[mode],version=must(one,sq,'--version'),specifiers=CASES)
must(one, 'git', 'init', '-q', '-b', 'main'); must(one, 'git', 'add', '.'); must(one, 'git', 'commit', '-qm', 'first')
def sql(repo, q, *a):
    try:
        with contextlib.closing(sqlite3.connect(f'file:{repo}/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=10)) as db: return db.execute(q, a).fetchall()
    except sqlite3.OperationalError as e: return []
logs = lambda repo: '\n'.join(p.read_text(errors='replace') for p in (repo / '.git/squeal').rglob('*.log'))
walks = lambda repo: [l[-220:] for l in logs(repo).splitlines() if 'walks of test files' in l]
def till(what, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if what(): return True
        time.sleep(.2)
    return False
must(one, sq, 'start'); c, o = run(one, sq, 'run', '--all', '--wait', '200000')
say(first=c, stored=till(lambda: 'stored for other worktrees' in logs(one), 2 if mode in ("custom","plugin") else 10), out=o[-200:], logs=walks(one))
if c!=0: print(o[:1500]);sys.exit(2)
if mode.endswith('upgrade'):
    say(stopped=must(one,sq,'stop'),walks=[p.stat().st_size for p in one.glob('.git/squeal/walks/*')]); sq=Path(sys.argv[4]).resolve()
must(one, 'git', 'worktree', 'add', '-q', '-b', 'two', two); must(B, 'git', 'clone', '-q', one, solo)
tests = [f'test/{n}.test.ts' for n in CASES]
for t in (two, solo): write(t, more); install(t)
run(two, 'node', 'node_modules/vitest/vitest.mjs', 'run', *tests, '--reporter=json', f'--outputFile={B}/plain.json')
plain = {Path(r['name']).name[:-8]: {'passed': 'pass', 'failed': 'fail'}[r['status']] for r in json.loads((B / 'plain.json').read_text())['testResults']}
say(plain=plain)
Q = """select c.test_path,s.outcome,s.validity,k.key from known_states s join checks c on c.id=s.check_id join worktrees w on w.id=s.worktree_id
 left join test_file_keys k on k.worktree_id=s.worktree_id and k.path=c.test_path where w.root=? and c.kind='test'"""
def now(repo, root): return {p[5:-8]: tuple(s) for p, *s in sql(repo, Q, str(root)) if p in tests}
line, stop, zero = {}, threading.Event(), time.time()
def poll():
    while not stop.is_set():
        for n, (o, v, k) in now(one, two).items():
            seen = line.setdefault(n, []); s = [o, v, (k or '')[:10]]
            if not seen or seen[-1][1] != s: seen.append([round(time.time() - zero, 2), s])
        time.sleep(.04)
t = threading.Thread(target=poll,daemon=True); t.start()
must(two, sq, 'start'); c, o = run(two, sq, 'status', '--wait', '60000', *tests); say(status=c, out=o[:1400])
at_status = now(one, two)
import re
for pid in set(re.findall(r"\[(\d+)\] squeal daemon: walks",logs(one))):
    try: say(pid=pid,binary=os.readlink("/proc/"+pid+"/exe"))
    except OSError: pass
say(confirmed=till(lambda: 'all confirmed here' in logs(one), 1)); time.sleep(2)
c, o = run(two, sq, 'status', '--wait', '60000', *tests); say(status_after=c, out=o[-500:])
stop.set(); t.join(); shared = now(one, two); say(line=line, logs=walks(one))
must(solo, sq, 'start'); c, o = run(solo, sq, 'status', '--wait', '60000', *tests); time.sleep(1)
c, o = run(solo, sq, 'status', '--wait', '60000', *tests); alone = now(solo, solo); say(solo_logs=walks(solo))
bad = []
for n in CASES:
    s, a, w = shared.get(n), alone.get(n), at_status.get(n)
    ok = (n=="control")== (plain[n]=="pass") and bool(s and a and w) and s[0] == plain[n] == a[0] == w[0] and s[1] == w[1] == 'current' and s[2] == w[2] is not None and (n == 'real' or s[2] == a[2])
    say(case=n, plain=plain[n], at_status=w, settled=s, unshared=a, ok=ok); bad += [] if ok else [n]
if mode.startswith('real'):
    had=now(one,two)['real'][2]
    for f,v,want in (('src/x.ts',1,'pass'),('src/x.ts',3,'fail'),('test/real.ts',5,'fail')):
        (two/f).write_text(f'export const v={v};'); time.sleep(1.5)
        c,o=run(two,sq,'status','--wait','60000',f,*tests); got=now(one,two)['real']; good=got[0]==want and got[1]=='current' and got[2]!=had; had=got[2]
        say(edited=f,value=v,got=got,ok=good); bad += [] if good else [f'edit {f} {v}']
for r, d in ((one, one), (one, two), (solo, solo)): run(d, sq, 'stop')
say(DONE=True, wrong=bad)
sys.exit(1 if bad and side == 'head' else 0)

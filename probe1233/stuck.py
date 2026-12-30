"""stuck.py <package> <work> <runner> <slow|plain>: a queue left by a restart, a save of another file, then the other worktree's result."""
import contextlib, json, os, shutil, sqlite3, subprocess as sp, sys, time, uuid
from pathlib import Path
pkg, base, mode, runner = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), 'lookup-then-run-missing', sys.argv[3]
base.mkdir(parents=True); home = base/'home'; run = base/'run'; tmp = base/'tmp'
for d in (home, tmp): d.mkdir()
run.mkdir(mode=0o700)
node = os.path.dirname(shutil.which('node'))
env = dict(HOME=str(home), PATH=f'{node}:/usr/bin:/bin', TMPDIR=str(tmp), XDG_RUNTIME_DIR=str(run), LANG='C.UTF-8', GIT_CONFIG_NOSYSTEM='1',
  **{f'GIT_{a}_{b}': 'load@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
def sh(cwd, *a, wait=100, inp=None):
    p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait, input=inp)
    return p.returncode, (p.stdout + p.stderr).strip()
sq = lambda cwd, *a, **k: sh(cwd, pkg/'bin/squeal', *a, **k)
one, two = base/'w1', base/'w2'; one.mkdir()
(one/'squeal.config.json').write_text(json.dumps(dict(baseline=dict(onStart=mode), **(dict(nodeTest=[dict(name='app', include=['*.test.mjs'])]) if runner == 'node' else {}), coverage=dict(enabled=False), lint=dict(enabled=False))))
(one/'package.json').write_text('{"type":"module"}'); (one/'.gitignore').write_text('node_modules/\n')
(one/'dep.mjs').write_text('export const dep = 1;\n')
(one/'x.test.mjs').write_text("""import test from 'node:test';
import {appendFileSync,existsSync} from 'node:fs';
import {setTimeout} from 'node:timers/promises';
import {dep} from './dep.mjs';
test('x works',async()=>{ appendFileSync('../starts',import.meta.dirname.split('/').pop()+' dep '+dep+'\\n');
 while (!existsSync('../go')) await setTimeout(50); });
""")
(one/'src.mjs').write_text('export const y = 1;\n')
for n in ('y','z0','z1','z2'):
    (one/f'{n}.test.mjs').write_text("import test from 'node:test';\n" + ("import {y} from './src.mjs';\n" if n == 'y' else '') + f"test('{n} works',()=>{{}});\n")
if runner == 'vitest':
    (one/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['*.test.mjs']}};\n")
    for f in one.glob('*.test.mjs'): f.write_text(f.read_text().replace("import test from 'node:test'","import {test} from 'vitest'").replace("async()=>{ append","{timeout:200000},async()=>{ append"))
sh(one,'git','init','-q','-b','main'); sh(one,'git','add','.'); sh(one,'git','commit','-qm','first')
if mode == 'lookup-only': pass
slow = sys.argv[4] == 'slow'
def prepare(t):
    (t/'node_modules').mkdir()
    if runner == 'vitest': (t/'node_modules/vitest').symlink_to(Path(os.environ['VITEST']).resolve())
prepare(one); time.sleep(2.5)
def sql(q,*a):
    try:
        with contextlib.closing(sqlite3.connect(f'file:{one}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=5)) as db: return db.execute(q,a).fetchall()
    except sqlite3.OperationalError as e: return [('error',str(e))]
def rows(what):
    r = sql("""select substr(w.root,-2),k.path,substr(k.key,1,8),k.revision,k.pending,(select max(number) from revisions r where r.worktree_id=w.id),
      (select value from meta where key='dev.ledger.'||w.id||'.listed'),(select value from meta where key='refined.'||w.id),
      (select group_concat(s.validity||' '||s.outcome||' '||coalesce(s.pending_phase,'-')) from known_states s join checks c on c.id=s.check_id where s.worktree_id=w.id and c.test_path=k.path)
      from test_file_keys k join worktrees w on w.id=k.worktree_id order by 1,2""")
    print(f'ROWS {time.monotonic()-T:6.1f} {what} (tree, file, key, row revision, pending, last, listed, refined, states)'); [print('    ',x) for x in r]; sys.stdout.flush(); return r
T = time.monotonic()
def until(what, f, s=60):
    end = time.monotonic()+s
    while time.monotonic()<end:
        if f(): return True
        time.sleep(.1)
    print('TIMEOUT', what); rows('at the timeout'); return False
starts = lambda: (base/'starts').read_text().splitlines() if (base/'starts').exists() else []
def x2(): return next((r for r in sql("select k.pending,k.key,k.revision from test_file_keys k join worktrees w on w.id=k.worktree_id where w.root=? and k.path='x.test.mjs'",str(two))),None)
def states2(): return sql("select s.validity,s.outcome from known_states s join checks c on c.id=s.check_id join worktrees w on w.id=s.worktree_id where w.root=? and c.test_path='x.test.mjs' and c.kind='test'",str(two))
print(sq(one,'--version')[1])
(base/'go').write_text(''); print(sq(one,'start')[0])
known1=lambda: sql("select s.validity,s.outcome from known_states s join checks c on c.id=s.check_id join worktrees w on w.id=s.worktree_id where w.root=? and c.test_path='x.test.mjs' and c.kind='test'",str(one))
until('x known once in w1', lambda: known1()==[('current','pass')]); time.sleep(3)
(base/'go').unlink(); (one/'dep.mjs').write_text('export const dep = 2;\n'); sh(one,'git','commit','-qam','second')
until('x runs again in w1', lambda: 'w1 dep 2' in starts()); time.sleep(1)
sh(one,'git','worktree','add','-q','-b','two',two); prepare(two); time.sleep(2.5); rows('x has run before; w1 runs it at its new key')
print(sq(two,'start'))
until('listed 2', lambda: len(sql('select 1 from test_file_keys where key is not null'))>=10)
if mode == 'lookup-only':
    (two/'dep.mjs').write_text('export const dep = 2;\n')
    until('x runs in w2', lambda: any(s.startswith('w2') for s in starts()))
time.sleep(3); rows('both worktrees want x')
print(sq(two,'stop')); time.sleep(1); rows('w2 stopped')
print(sq(two,'start')); time.sleep(4); rows('w2 started again')
if slow:
    (two/'a_slow.test.mjs').write_text((two/'x.test.mjs').read_text().replace("'../go'","'../go2'").replace("+' dep '","+' slow '").replace("x works","slow works"))
    until('the slow test runs', lambda: any('slow' in s for s in starts())); time.sleep(2)
    (base/'go').write_text(''); until('w1 has x', lambda: known1()==[('current','pass')]); time.sleep(2); rows('w1 has x, w2 still runs its slow test')
(two/'src.mjs').write_text((two/'src.mjs').read_text()+'// saved\n')
time.sleep(4); rows('w2 saved src.mjs'); q=x2() or ('?','',0); last=sql('select max(r.number) from revisions r join worktrees w on w.id=r.worktree_id where w.root=?',str(two))[0][0]; print('PRECONDITION x left queued at an older revision:', q, 'last', last, bool(q and q[0]=='queued' and q[2]<(last or 0))); print('STARTS', starts())
(base/'go').write_text('')
until('x known in w2', lambda: states2()==[('current','pass')])
rows('w2 has the result'); time.sleep(12); r = rows('12 s later'); print('STARTS', starts())
stuck = (x2() or ('?',))[0]
print('PENDING of x in w2:', stuck)
if slow:
    (base/'go2').write_text(''); time.sleep(10); r = rows('the slow test has ended'); stuck = x2()[0]; print('PENDING of x in w2 now:', stuck)
for c in (['status'],['status','--wait','20000'],['status','--wait','20000','x.test.mjs'],['status','--full'],['ps'],['why','x.test.mjs']):
    t=time.monotonic()
    try: rc,out = sq(two,*c)
    except sp.TimeoutExpired: rc,out='cut',''
    print(f'\n$ squeal {" ".join(c)}   -> exit {rc}, {time.monotonic()-t:.1f} s\n{out[:2500]}')
sid=str(uuid.uuid4())
for name,event,more in (('session-start','SessionStart',dict(source='startup')),('stop','Stop',dict(stop_hook_active=False))):
    t=time.monotonic()
    try: rc,out = sh(two,pkg/'bin/squeal','hook','claude-code',name,inp=json.dumps(dict(cwd=str(two),session_id=sid,hook_event_name=event,**more)),wait=60)
    except sp.TimeoutExpired: rc,out='cut',''
    print(f'\nHOOK {name} exit {rc}, {time.monotonic()-t:.1f} s\n{out[:1500]}')
rows('after the commands')
(two/'src.mjs').write_text((two/'src.mjs').read_text()+'// saved again\n'); time.sleep(6); rows('after one more save')
print('STARTS', starts())
for t in (one,two): sq(t,'stop')
print('RESULT', 'STUCK' if stuck else 'settled', '| after one more save:', (x2() or ('?',))[0])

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
head=Path(sys.argv[4]).resolve()
N=200 if mode=='count' else 16
files={'.gitignore':'node_modules/\n','package.json':json.dumps(dict(name='fixture',private=True,type='module',devDependencies=dict(vitest='5.0.3',vite='8.4.0'))),
'vitest.config.mjs':"export default {resolve:{alias:{'@':import.meta.dirname+'/src'}},test:{include:['test/*.test.ts'],maxWorkers:2}};\n",
'squeal.config.json':'{"coverage":{"enabled":false}}'}
for i in range(N):
    files[f'src/m{i}.ts']=f'export const v={i};'
    files[f'test/a{i}.test.ts']="import {it,expect} from 'vitest';import {v} from '@/m%d';it('works',()=>expect(v).toBe(%d));"%(i,i)
def write(root, all):
    for p, t in all.items(): (root / p).parent.mkdir(parents=True, exist_ok=True); (root / p).write_text(t)
write(one, files)
def install(t):
    d=t/'node_modules'; d.mkdir()
    for p in ('.pnpm','vitest','vite','@vitest'):
        src=Path.cwd()/'node_modules'/p
        if src.exists(): must(B,'cp','-al',src,d)
install(one)
say(mode=mode,version=must(one,sq,'--version'))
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
def check(repo,r):
    keys=sql(repo,'select k.path,k.key from test_file_keys k join worktrees w on w.id=k.worktree_id where w.root=? order by k.path',str(r))
    runs=sql(repo,'select count(*),sum(json_array_length(test_files)) from runs')
    states=sql(repo,'select outcome,validity,count(*) from known_states s join worktrees w on w.id=s.worktree_id join checks c on s.check_id=c.id where w.root=? and c.kind=\'test\' group by 1,2',str(r))
    say(adapters=[(h[:10],__import__("re").findall(r'"adapterVersion"\s*:\s*"([^"]+)"',d)) for h,d in sql(repo,"select hash,descriptor from environments")])
    say(runs=runs,states=states,keys=len(keys),sample=keys[:2],walks=walks(repo)[-6:])
    assert len(keys)==N and all(k for p,k in keys) and states==[('pass','current',N)]
    return keys,runs
say(first=c,out=o[:700]); assert c==0
if mode=='count': till(lambda:'stored for other worktrees' in logs(one),10)
old=check(one,one)
if mode=='count':
    must(one,'git','worktree','add','-q','-b','two',two); install(two); target=two
else:
    say(stopped=must(one,sq,'stop')); target=one; sq=head
say(start=must(target,sq,'start')[:300]);c,o=run(target,sq,'run','--all','--wait','120000');say(second=c,out=o[:630]);
if mode=='count': till(lambda:'all confirmed here' in logs(one),10)
import re
for pid in set(re.findall(r"\[(\d+)\] squeal daemon: walks",logs(one))):
    try: say(pid=pid,binary=os.readlink("/proc/"+pid+"/exe"))
    except OSError: pass
new=check(one,target)
say(equalKeys=old[0]==new[0],equalRuns=old[1]==new[1]);
if target==two: must(one,sq,'stop')
must(target,sq,"stop");assert c==0
sq=Path(sys.argv[5]).resolve()
say(third=must(one,sq,'start')[:200]);c,o=run(one,sq,'run','--all','--wait','120000');say(third_checkpoint=c,out=o[:300]); third=check(one,one); say(third_keys_runs_equal=third==new);must(one,sq,'stop');assert c==0 and old==new==third

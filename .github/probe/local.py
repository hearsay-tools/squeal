"""Squeal's own repository with local Vitest, a new worktree: which condition makes one edit withdraw all?"""
import os,time,json,sqlite3,subprocess as sp,pathlib,shutil,contextlib
P=pathlib.Path; T=P(os.environ['RUNNER_TEMP']); base=P.cwd(); trace=P(os.environ['PROBE']); trace.write_text('')
home=T/'home'; (home/'tmp').mkdir(parents=True); sq=str(T/'squeal'); A=T/'a'; B=T/'b'
env=dict(HOME=str(home),PATH=os.environ['PATH'],TMPDIR=str(home/'tmp'),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(base/'plugins/claude-code/dist/cli/squeal.mjs'))
def run(c,*a,ok=True,t=900):
    p=sp.run([str(x) for x in a],cwd=c,env=env,capture_output=True,text=True,timeout=t,stdin=sp.DEVNULL)
    if ok and p.returncode: raise Exception((a,p.returncode,p.stdout[-300:],p.stderr[-300:]))
    return (p.stdout+p.stderr).strip()
def git(c,*a): return run(c,'git','-c','user.name=T','-c','user.email=t@example.org',*a)
git(T,'clone','-q','--no-local',base,A)
src='test/leaf1211.ts'; test='test/leaf1211.test.ts'
(A/src).write_text('export const answer=1;\n'); (A/test).write_text('import {test,expect} from "vitest";import {answer} from "./leaf1211.js";test("small",()=>expect(answer).toBeGreaterThan(0));\n')
git(A,'add','.'); git(A,'commit','-qm','leaf'); git(A,'worktree','add','-q','-b','b',B)
MODS=[m for m in ('node_modules','test/fixtures/lint/toolchain/node_modules') if (base/m).is_dir()]
print('installed folders',MODS)
def whole(r):
    for m in MODS:
        if not (r/m).exists(): sp.check_call(['cp','-a',base/m,r/m])
for r in (A,B): whole(r)
def q(s,*a):
    try:
        with contextlib.closing(sqlite3.connect(f'file:{A}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=20)) as c: return c.execute(s,a).fetchall()
    except sqlite3.OperationalError: return []
def state(r):
    x=q('select w.id,coalesce((select max(number) from revisions where worktree_id=w.id),0),count(*),count(key) from worktrees w join test_file_keys k on k.worktree_id=w.id where root=?',str(r))
    return x[0] if x else (None,0,0,0)
def ready(r,after=-1,limit=500):
    t=time.monotonic()
    while time.monotonic()-t<limit:
        s=state(r)
        if s[1]>after and s[2]>2500 and s[3]==s[2]: return s,round(time.monotonic()-t,1)
        time.sleep(.2)
    raise Exception(('not ready',s,run(r,sq,'status',ok=False)[-600:]))
seen=0
def show(name):
    global seen
    time.sleep(3); lines=trace.read_text().splitlines(); new=lines[seen:]; seen=len(lines)
    print('=====',name,'rows',sum(int(l.split()[1]) for l in new if l.startswith('rows ')))
    for l in new:
        if not l.startswith('rows '): print('   ',l[:700])
    print(flush=True)
n=1
def edit(r,name,path=src,text=None):
    global n; n+=1; before=state(r)[1]
    (r/path).write_text(text or f'export const answer={n};\n'); s,t=ready(r,before); print('ready after',t,s[1:]); show(name)
try:
    print(run(A,sq,'start')[:100]); print('A',ready(A)); show('first listing A')
    print(run(B,sq,'start')[:100]); print('B',ready(B)); show('first listing B, a new worktree')
    edit(B,'1. new worktree, right after its listing'); edit(B,'2. a second edit')
    time.sleep(60); edit(B,'3. after 60 s'); time.sleep(10); edit(B,'4. after 10 s')
    time.sleep(240); edit(B,'5. after 240 s without work'); time.sleep(10); edit(B,'6. 10 s later')
    git(B,'commit','-qam','next'); time.sleep(15); show('a commit alone'); edit(B,'7. after the commit')
    p='src/core/fs/json.ts'; edit(B,'8. a source with many readers',p,(B/p).read_text()+'// 1\n')
    print(run(B,sq,'run','test/runners/node-test','test/cli','--wait','420000',ok=False)[-500:]); time.sleep(20); show('after many runs')
    edit(B,'9. after the runs'); time.sleep(10); edit(B,'10. and again')
    if len(MODS)>1:
        (B/MODS[1]).rename(T/'away'); time.sleep(20); show('CONTROL: second package folder gone')
        edit(B,'11. control edit'); time.sleep(10); edit(B,'12. control edit again')
finally:
    for r in (A,B): run(r,sq,'stop',ok=False)

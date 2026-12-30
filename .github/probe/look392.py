"""032-1021, the reported case: linked worktrees, tests on a machine. argv: squeal command..."""
import sys,os,time,pathlib,subprocess as sp,json,tempfile
P=pathlib.Path
cmd=sys.argv[1:]
h=P(tempfile.mkdtemp(prefix='look392-',dir=os.environ['TMPDIR'])).resolve()
vit=(P.cwd()/'node_modules/vitest').resolve()
OPS={
 'control':"",
 'exists':"fs.existsSync('.git');",
 'stat':"fs.statSync('.git');",
 'child-git':"execFileSync('git',['rev-parse','HEAD']);",
 'read-head':"fs.statSync('.git');try{fs.readFileSync('.git/HEAD','utf8')}catch{}",
 'walk-up':"""let d=path.resolve('a/b');while(!fs.existsSync(path.join(d,'.git'))&&d!==path.dirname(d))d=path.dirname(d);
  const g=path.join(d,'.git');let dir=g;if(fs.statSync(g).isFile())dir=path.resolve(d,/gitdir: (.*)/.exec(fs.readFileSync(g,'utf8'))[1]);
  if(!fs.readFileSync(path.join(dir,'HEAD'),'utf8'))throw Error('empty');""",
}
LOOKS={'read-head','walk-up'}
# The machine's tree is a repository on the branch that the file `at` names, as the managed sync leaves it.
SSH=r"""#!/bin/sh
set -eu
H="${0%/*}"
HOME="$H/there"; export HOME; cd "$HOME"
for cmd; do :; done
case "$cmd" in *" runner-host "*)
  R=$(printf '%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \([^ ]*\) .*/\1/p')
  mkdir -p "$R"
  { [ -e "$R/.git" ] || { git init -q -b main "$R"; git -C "$R" -c user.name=T -c user.email=t@example.org commit -q --allow-empty -m there; }
  git -C "$R" update-ref "refs/heads/$(cat "$H/at")" refs/heads/main; git -C "$R" symbolic-ref HEAD "refs/heads/$(cat "$H/at")"; } >&2
  printf '%s' "$R" > "$H/tree";;
esac
exec sh -c "$cmd"
"""
for d in ('.config/squeal','there/node_modules','tmp','runs'): (h/d).mkdir(parents=True)
(h/'there/node_modules/vitest').symlink_to(vit)
(h/'ssh').write_text(SSH); (h/'ssh').chmod(0o755)
env=dict(HOME=str(h),PATH=f"{h}:{os.environ['PATH']}",TMPDIR=str(h/'tmp'),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=os.environ['BUNDLE'],**{f'GIT_{a}_{b}':c for a in('AUTHOR','COMMITTER') for b,c in(('NAME','T'),('EMAIL','t@example.org'))})
def run(cwd,*a,ok=True,limit=200):
    c=sp.run([str(x) for x in a],cwd=cwd,env=env,capture_output=True,text=True,timeout=limit,stdin=sp.DEVNULL)
    if ok and c.returncode: raise Exception((a,c.returncode,c.stdout[-600:],c.stderr[-600:]))
    return c
def at(b,move=False):
    (h/'at').write_text(b)
    if move:  # the managed sync does this before each run (lane/placement.rs)
        t=h/'there'/(h/'tree').read_text()
        run(t,'git','update-ref','refs/heads/'+b,'refs/heads/main'); run(t,'git','symbolic-ref','HEAD','refs/heads/'+b)
main=h/'main'; main.mkdir(); run(main,'git','init','-q','-b','main')
def W(n,t): (main/n).parent.mkdir(parents=True,exist_ok=True); (main/n).write_text(t)
for n,b in OPS.items(): W(n+'.test.mjs',f"import {{test}} from 'vitest';import fs from 'node:fs';import path from 'node:path';import {{execFileSync}} from 'node:child_process';\ntest('t',async()=>{{fs.appendFileSync({json.dumps(str(h/'runs'/n))},process.cwd()+'\\n');{b}}});\n")
W('a/b/keep','x'); W('package.json','{"name":"w","version":"1.0.0","type":"module"}'); W('.gitignore','node_modules\n')
W('package-lock.json',json.dumps(dict(name='w',lockfileVersion=3,requires=True,packages={'':dict(name='w',version='1.0.0')})))
W('vitest.config.mjs',"export default {test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};\n")
W('squeal.config.json',json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False))))
run(main,'git','add','-A'); run(main,'git','commit','-qm','one')
(h/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(main):dict(provider='command',providerConfig=dict(acquire=['/bin/sh','-c','echo \'{"v":1,"id":"box","destination":"fake"}\'']),runners=['vitest'],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))})))
def tree(b):
    r=h/b; run(main,'git','worktree','add','-q','-b',b,r)
    (r/'node_modules').mkdir(); (r/'node_modules/vitest').symlink_to(vit); return r
count=lambda:{n:len((h/'runs'/n).read_text().split()) if (h/'runs'/n).exists() else 0 for n in OPS}
bad=[]
def expect(what,ok,more=''):
    print(('ok   ' if ok else 'FAIL ')+what,more); ok or bad.append(what)
def quiet(s=10,limit=90):
    end=time.monotonic()+limit; last=count(); since=time.monotonic()
    while time.monotonic()<end and time.monotonic()-since<s:
        time.sleep(.3)
        if count()!=last: last=count(); since=time.monotonic()
def named(r,n): return run(r,*cmd,'status','--wait','30000',n+'.test.mjs',ok=False)
def first(r,b):
    at(b); was=count(); run(r,*cmd,'start',ok=False)
    t=time.monotonic(); c=run(r,*cmd,'run','--all','--wait',ok=False,limit=300)
    n={k:v-was[k] for k,v in count().items()}
    print(f'--- {b}: run --all --wait: exit {c.returncode} in {time.monotonic()-t:.1f} s; runs {n}\n{(c.stdout+c.stderr)[:1200]}')
    expect(f'{b}: run --all --wait ends with a pass',c.returncode==0)
    for k in OPS:
        s=named(r,k); expect(f'{b}: {k} is saved',s.returncode==0,(s.stdout+s.stderr)[-300:].strip() if s.returncode else '')
        expect(f'{b}: {k} at most two runs',n[k]<=2,n[k])
def step(what,r,do,want):
    quiet(); was=count(); do(); quiet(); [named(r,k) for k in OPS]; quiet(3)
    n={k:v-was[k] for k,v in count().items()}; expect(what,all(want(k,n[k]) for k in OPS),n)
one=two=None
try:
    one=tree('one'); first(one,'one')
    two=tree('two'); first(two,'two')
    step('two: a commit and git status start nothing',two,lambda:(run(two,'git','commit','-q','--allow-empty','-m','x'),run(two,'git','status')),lambda k,n:n==0)
    step('two: a checkout runs the lookers only',two,lambda:(at('three',True),run(two,'git','checkout','-q','-b','three')),lambda k,n:1<=n<=2 if k in LOOKS else n==0)
    for k in OPS: s=named(two,k); expect(f'three: {k} is saved',s.returncode==0,(s.stdout+s.stderr)[-300:].strip() if s.returncode else '')
    # The machine keeps `three`: no result for `four`, with the reason.
    run(two,'git','checkout','-q','-b','four'); [named(two,'walk-up') for _ in range(6)]; quiet()
    s=named(two,'walk-up'); w=run(two,*cmd,'why','walk-up.test.mjs',ok=False)
    print('--- status, exit',s.returncode,'\n',s.stdout[:1200],'\n--- why\n',w.stdout[:1200])
    expect('four: not saved',s.returncode!=0)
    for n,o in(('status',s),('why',w)): expect(f'four: {n} names the reason','another branch checked out' in o.stdout and 'no earlier run had read' not in o.stdout)
    s=named(two,'exists'); expect('four: exists stays saved',s.returncode==0)
    s=named(one,'walk-up'); expect('one: walk-up still saved',s.returncode==0)
    # The machine has our branch again: one asked run is enough.
    was=count(); at('four',True)
    for k in LOOKS: run(two,*cmd,'retry',k+'.test.mjs',ok=False)
    for k in LOOKS: s=named(two,k); expect(f'four, the machine too: {k} is saved',s.returncode==0,(s.stdout+s.stderr)[-300:].strip() if s.returncode else '')
    print('runs for it',{k:v-was[k] for k,v in count().items()})
finally:
    for r in(one,two): r and run(r,*cmd,'stop',ok=False)
print('runs',count()); print('FAILED: '+'; '.join(bad) if bad else 'all ok'); sys.exit(bool(bad))

"""032-1021: one store used in turn by the base, the repair, the stable and the repair. Which tests run again?
argv: base-binary base-bundle new-binary new-bundle stable-bundle"""
import sys,os,time,pathlib,subprocess as sp,json,tempfile,sqlite3
P=pathlib.Path
bb,bd,nb,nd,sd=[str(P(x).resolve()) for x in sys.argv[1:]]
WHO=dict(base=([bb],bd),new=([nb],nd),stable=(['node',sd],sd))
vit=(P.cwd()/'node_modules/vitest').resolve()
OPS={'control':"",'exists':"fs.existsSync('.git');",'stat':"fs.statSync('.git');",'lstat':"fs.lstatSync('.git');",'access':"fs.accessSync('.git');",
 'readdir-root':"fs.readdirSync('.');",'child-git':"execFileSync('git',['rev-parse','HEAD']);",'read-text':"try{fs.readFileSync('.git','utf8')}catch{}",
 'read-head':"fs.statSync('.git');try{fs.readFileSync('.git/HEAD','utf8')}catch{}",'readdir-git':"try{fs.readdirSync('.git')}catch{}"}
def world(linked,first):
    h=P(tempfile.mkdtemp(prefix='move392-',dir=os.environ['TMPDIR'])).resolve()
    for d in ('.config','tmp','runs'): (h/d).mkdir()
    def env(bundle): return dict(HOME=str(h),PATH=os.environ['PATH'],TMPDIR=str(h/'tmp'),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=bundle,**{f'GIT_{a}_{b}':c for a in('AUTHOR','COMMITTER') for b,c in(('NAME','T'),('EMAIL','t@example.org'))})
    def run(cwd,*a,bundle=nd,ok=True): 
        c=sp.run([str(x) for x in a],cwd=cwd,env=env(bundle),capture_output=True,text=True,timeout=300,stdin=sp.DEVNULL)
        if ok and c.returncode: raise Exception((a,c.returncode,c.stdout[-600:],c.stderr[-600:]))
        return c
    root=h/'main'; root.mkdir(); run(root,'git','init','-q','-b','main')
    def W(n,t): (root/n).write_text(t)
    for n,b in OPS.items(): W(n+'.test.mjs',f"import {{test}} from 'vitest';import fs from 'node:fs';import {{execFileSync}} from 'node:child_process';\ntest('t',async()=>{{fs.appendFileSync({json.dumps(str(h/'runs'/n))},'x');{b}}});\n")
    W('package.json','{"name":"w","version":"1.0.0","type":"module"}'); W('.gitignore','node_modules\n')
    W('package-lock.json',json.dumps(dict(name='w',lockfileVersion=3,requires=True,packages={'':dict(name='w',version='1.0.0')})))
    W('vitest.config.mjs',"export default {test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};\n")
    W('squeal.config.json',json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False))))
    run(root,'git','add','-A'); run(root,'git','commit','-qm','one')
    if linked: run(root,'git','worktree','add','-q','-b','peer',h/'peer'); root=h/'peer'
    (root/'node_modules').mkdir(); (root/'node_modules/vitest').symlink_to(vit)
    count=lambda:{n:(h/'runs'/n).stat().st_size if (h/'runs'/n).exists() else 0 for n in OPS}
    db=h/'main/.git/squeal/store.sqlite'
    def observed():
        c=sqlite3.connect(f'file:{db}?mode=ro',uri=True,timeout=20)
        try: rows=c.execute("select value from meta where key like 'observed.%'").fetchall()
        finally: c.close()
        return {f.removesuffix('.test.mjs'):sorted(p for p in ps if p.startswith('.git')) for (v,) in rows for f,ps in json.loads(v).items() if any(p.startswith('.git') for p in ps)}
    out=[]; names=[first,'new','stable','new','stable','new']
    for who in names:
        cmd,b=WHO[who]; was=count(); run(root,*cmd,'start',bundle=b,ok=False)
        r=run(root,*cmd,'run','--all','--wait',bundle=b,ok=False)
        end=time.monotonic()+90; last=count(); since=time.monotonic()
        while time.monotonic()<end and time.monotonic()-since<12:
            time.sleep(.3)
            if count()!=last: last=count(); since=time.monotonic()
        st={k:run(root,*cmd,'status',k+'.test.mjs',bundle=b,ok=False).returncode for k in OPS}
        out.append({k:f'+{last[k]-was[k]}, exit {st[k]}' for k in OPS}); print(who,'run --all --wait exit',r.returncode,'observed',observed())
        run(root,*cmd,'stop',bundle=b,ok=False)
    t=[f"| {'linked' if linked else 'main'} | "+' | '.join(names)+' |','|---'*(len(names)+1)+'|']+[f'| {k} | '+' | '.join(o[k] for o in out)+' |' for k in OPS]
    print('\n'.join(t)); open(os.environ['GITHUB_STEP_SUMMARY'],'a').write('\n'.join(t)+'\n\n')
for linked in(0,1):
    for first in('base','stable'): world(linked,first)

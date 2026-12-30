"""032-1021: is a saved pass still right after `.git` changed, and what does a change cost?
argv: label command... Truth is a plain Vitest run right after each step."""
import sys,os,time,pathlib,subprocess as sp,sqlite3,json,tempfile
P=pathlib.Path
label,cmd=sys.argv[1],sys.argv[2:]
top=P(tempfile.mkdtemp(prefix='gitmoves-',dir=os.environ['TMPDIR'])).resolve()
vit=(P.cwd()/'node_modules/vitest').resolve()
# `look` asks for .git first, `bare` names only what is in it. `same` holds a value against the first run's.
HELP=r"""
const dir=()=>fs.statSync('.git').isFile()?/gitdir: (.*)/.exec(fs.readFileSync('.git','utf8'))[1]:'.git';
const common=()=>{const d=dir();return fs.existsSync(d+'/commondir')?path.resolve(d,fs.readFileSync(d+'/commondir','utf8').trim()):d};
const same=(v)=>{const f=KEEP;if(!fs.existsSync(f))fs.writeFileSync(f,String(v));const w=fs.readFileSync(f,'utf8');if(w!==String(v))throw Error(w+' is now '+v)};
"""
OPS={
 'control':"",
 'exists':"same(fs.existsSync('.git'));",
 'head-look':"same(fs.readFileSync(dir()+'/HEAD','utf8'));",
 'head-bare':"let t='linked';try{t=fs.readFileSync('.git/HEAD','utf8')}catch{}same(t);",
 'head-child':"same(execFileSync('git',['rev-parse','--abbrev-ref','HEAD']));",
 'commit-look':"const h=fs.readFileSync(dir()+'/HEAD','utf8').trim();same(fs.readFileSync(common()+'/'+h.slice(5),'utf8'));",
 'refs-look':"same(fs.readdirSync(common()+'/refs/heads').sort());",
 'index-look':"same(fs.statSync(dir()+'/index').ino);",
}
def world(linked):
    h=top/('linked' if linked else 'main')
    for d in ('.config','tmp','runs','keep'): (h/d).mkdir(parents=True)
    env=dict(HOME=str(h),PATH=os.environ['PATH'],TMPDIR=str(h/'tmp'),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=os.environ['BUNDLE'],**{f'GIT_{a}_{b}':c for a in('AUTHOR','COMMITTER') for b,c in(('NAME','T'),('EMAIL','t@example.org'))})
    def run(cwd,*a,ok=True):
        c=sp.run([str(x) for x in a],cwd=cwd,env=env,capture_output=True,text=True,timeout=120,stdin=sp.DEVNULL)
        if ok and c.returncode: raise Exception((a,c.returncode,c.stdout[-600:],c.stderr[-600:]))
        return (c.stdout+c.stderr).strip()
    root=h/'repo'; root.mkdir(); run(root,'git','init','-q','-b','main')
    W=lambda n,t:(root/n).write_text(t)
    for n,b in OPS.items():
        W(n+'.test.mjs',"import {test} from 'vitest';import fs from 'node:fs';import path from 'node:path';import {execFileSync} from 'node:child_process';\n"+HELP.replace('KEEP',json.dumps(str(h/'keep'/n)))+f"test('t',async()=>{{fs.appendFileSync({json.dumps(str(h/'runs'/n))},'x');{b}}});\n")
    W('data.txt','x'); W('package.json','{"name":"w","version":"1.0.0","type":"module"}'); W('.gitignore','node_modules\n')
    W('package-lock.json',json.dumps(dict(name='w',lockfileVersion=3,requires=True,packages={'':dict(name='w',version='1.0.0')})))
    W('vitest.config.mjs',"export default {test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};\n")
    W('squeal.config.json',json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False))))
    run(root,'git','add','-A'); run(root,'git','commit','-qm','one')
    if linked: run(root,'git','worktree','add','-q','-b','peer',h/'peer'); root=h/'peer'
    (root/'node_modules').mkdir(); (root/'node_modules/vitest').symlink_to(vit)
    gd=P(run(root,'git','rev-parse','--path-format=absolute','--git-common-dir'))
    def saved():
        db=sqlite3.connect(f'file:{gd}/squeal/store.sqlite?mode=ro',uri=True,timeout=20)
        try: rows=db.execute("select c.test_path,s.outcome,s.validity from known_states s join checks c on c.id=s.check_id join worktrees w on w.id=s.worktree_id where w.root=?",[str(root)]).fetchall()
        finally: db.close()
        o={}
        for p,x,v in rows: o.setdefault(p.removesuffix('.test.mjs'),set()).add(x if v=='current' or x=='unknown' else f'{x}/{v}')
        return {k:'+'.join(sorted(v)) for k,v in o.items()}
    count=lambda:{n:(h/'runs'/n).stat().st_size if (h/'runs'/n).exists() else 0 for n in OPS}
    def rest(quiet,limit=150):
        end=time.monotonic()+limit; last=None; since=time.monotonic(); s={}
        while time.monotonic()<end:
            try: s=saved()
            except sqlite3.Error as e: s={'error':str(e)}
            if (s,count())!=last: last=(s,count()); since=time.monotonic()
            if len(s)>=len(OPS) and time.monotonic()-since>quiet: break
            time.sleep(.3)
        return s
    def truth():
        f=h/'truth.json'
        sp.run([os.environ['NODE'],str(vit/'vitest.mjs'),'run','--reporter=json',f'--outputFile={f}'],cwd=root,env=env,capture_output=True,timeout=120)
        return {P(t['name']).name.removesuffix('.test.mjs'):'pass' if t['status']=='passed' else 'fail' for t in json.loads(f.read_text())['testResults']}
    steps=[('start',lambda:None),
     ('git status',lambda:(time.sleep(1.1),os.utime(root/'data.txt'),run(root,'git','status','--short'))),
     ('ref added',lambda:run(root,'git','branch','extra')),
     ('empty commit',lambda:run(root,'git','commit','-q','--allow-empty','-m','two')),
     ('checkout',lambda:run(root,'git','checkout','-q','-b','other'))]
    out={}
    try:
        run(root,*cmd,'start',ok=False); rest(12)
        for name,step in steps:
            before=count(); step(); s=rest(12); after=count(); t=truth()
            for op in OPS:
                a,b=s.get(op,'none'),t.get(op,'?')
                verdict='WRONG' if a in('pass','fail') and a!=b else ''
                out[op,name]=f"saved {a}, true {b}, +{after[op]-before[op]} runs {verdict}"
    finally: run(root,*cmd,'stop',ok=False)
    names=[n for n,_ in steps]
    table=[f'| {label} {h.name} | '+' | '.join(names)+' |','|---'*(len(names)+1)+'|']+[f'| {op} | '+' | '.join(out.get((op,n),'none') for n in names)+' |' for op in OPS]
    print('\n'.join(table)); open(os.environ['GITHUB_STEP_SUMMARY'],'a').write('\n'.join(table)+'\n\n')
for linked in(0,1): world(linked)

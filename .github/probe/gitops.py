"""032-1021: which look at `.git` gets a saved result. argv: label command...
main clone / linked worktree x here / loopback machine, one test file for each look."""
import sys,os,time,pathlib,subprocess as sp,sqlite3,json,tempfile
P=pathlib.Path
label,cmd=sys.argv[1],sys.argv[2:]
top=P(tempfile.mkdtemp(prefix='gitops-',dir=os.environ['TMPDIR'])).resolve()
vit=(P.cwd()/'node_modules/vitest').resolve()
OPS={
 'control':"",
 'stat':"fs.statSync('.git');",
 'lstat':"fs.lstatSync('.git');",
 'access':"fs.accessSync('.git');",
 'exists':"fs.existsSync('.git');",
 'stat-promise':"await fs.promises.stat('.git');",
 'readdir-root':"fs.readdirSync('.');",
 'readdir-git':"try{fs.readdirSync('.git')}catch{}",
 'realpath':"fs.realpathSync('.git');",
 'open':"fs.closeSync(fs.openSync('.git','r'));",
 'read-text':"try{fs.readFileSync('.git','utf8')}catch{}",
 'watch':"fs.watch('.git').close();",
 'stat-head':"try{fs.statSync('.git/HEAD')}catch{}",
 'read-head':"try{fs.readFileSync('.git/HEAD','utf8')}catch{}",
 'stat-stat-head':"fs.statSync('.git');try{fs.statSync('.git/HEAD')}catch{}",
 'stat-read-head':"fs.statSync('.git');try{fs.readFileSync('.git/HEAD','utf8')}catch{}",
 'exists-config':"fs.existsSync('.git');fs.existsSync('.git/config');",
 'child-git':"execFileSync('git',['rev-parse','HEAD']);",
 'child-git-dir':"execFileSync('git',['--git-dir=.git','rev-parse','HEAD']);",
 'child-git-arg':"execFileSync('ls',['-d','.git']);",
 'parent':"fs.existsSync('../.git');",
 'nested':"fs.existsSync('a/b/.git');",
 'walk-up':"""let d=path.resolve('a/b');while(!fs.existsSync(path.join(d,'.git'))&&d!==path.dirname(d))d=path.dirname(d);
  if(d===path.dirname(d))return;const g=path.join(d,'.git');let dir=g;if(fs.statSync(g).isFile())dir=path.resolve(d,/gitdir: (.*)/.exec(fs.readFileSync(g,'utf8'))[1]);
  if(!fs.readFileSync(path.join(dir,'HEAD'),'utf8'))throw Error('empty');""",
 'is-file':"if(!fs.statSync('.git').isFile())throw Error('a folder');",
}
SSH=r"""#!/bin/sh
set -eu
H="${0%/*}"
HOME="$H/there"; export HOME; cd "$HOME"
for cmd; do :; done
if [ -f "$H/folder" ]; then case "$cmd" in *" runner-host "*)
  R=$(printf '%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \([^ ]*\) .*/\1/p')
  mkdir -p "$R"
  [ -e "$R/.git" ] || { git init -q -b main "$R"; git -C "$R" -c user.name=T -c user.email=t@example.org commit -q --allow-empty -m there; } >&2;;
esac; fi
exec sh -c "$cmd"
"""
def world(linked,remote):  # remote: '' here, 'none' no .git there, 'folder' a repository there
    h=top/f"{'linked' if linked else 'main'}-{'there-'+remote if remote else 'here'}"
    for d in ('.config/squeal','there/node_modules','tmp','runs'): (h/d).mkdir(parents=True)
    (h/'there/node_modules/vitest').symlink_to(vit)
    (h/'ssh').write_text(SSH); (h/'ssh').chmod(0o755)
    env=dict(HOME=str(h),PATH=f"{h}:{os.environ['PATH']}",TMPDIR=str(h/'tmp'),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=os.environ['BUNDLE'],**{f'GIT_{a}_{b}':c for a in('AUTHOR','COMMITTER') for b,c in(('NAME','T'),('EMAIL','t@example.org'))})
    def run(cwd,*a,ok=True):
        c=sp.run([str(x) for x in a],cwd=cwd,env=env,capture_output=True,text=True,timeout=120,stdin=sp.DEVNULL)
        if ok and c.returncode: raise Exception((a,c.returncode,c.stdout[-600:],c.stderr[-600:]))
        return (c.stdout+c.stderr).strip()
    if remote=='folder': (h/'folder').touch()
    repo=root=h/'main'; root.mkdir(); run(root,'git','init','-q','-b','main')
    W=lambda n,t:((root/n).parent.mkdir(parents=True,exist_ok=True),(root/n).write_text(t))
    for n,b in OPS.items(): W(n+'.test.mjs',f"import {{test}} from 'vitest';import fs from 'node:fs';import path from 'node:path';import {{execFileSync}} from 'node:child_process';\ntest('t',async()=>{{fs.appendFileSync({json.dumps(str(h/'runs'/n))},process.cwd()+'\\n');{b}}});\n")
    W('a/b/keep','x'); W('package.json','{"name":"w","version":"1.0.0","type":"module"}'); W('.gitignore','node_modules\n')
    W('package-lock.json',json.dumps(dict(name='w',lockfileVersion=3,requires=True,packages={'':dict(name='w',version='1.0.0')})))
    W('vitest.config.mjs',"export default {test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};\n")
    W('squeal.config.json',json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False))))
    run(root,'git','add','-A'); run(root,'git','commit','-qm','one')
    if linked: run(root,'git','worktree','add','-q','-b','peer',h/'peer'); root=h/'peer'
    (root/'node_modules').mkdir(); (root/'node_modules/vitest').symlink_to(vit)
    if remote:
        (h/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(repo):dict(provider='command',providerConfig=dict(acquire=['/bin/sh','-c','echo \'{"v":1,"id":"box","destination":"fake"}\'']),runners=['vitest'],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))})))
    out={}
    try:
        run(root,*cmd,'start',ok=False)
        gd=P(sp.check_output(['git','rev-parse','--path-format=absolute','--git-common-dir'],cwd=root,text=True).strip())
        end=time.monotonic()+240; last=None; since=time.monotonic()
        while time.monotonic()<end:
            try:
                db=sqlite3.connect(f'file:{gd}/squeal/store.sqlite?mode=ro',uri=True,timeout=20)
                rows=db.execute("select c.test_path,s.outcome,s.validity,s.summary from known_states s join checks c on c.id=s.check_id join worktrees w on w.id=s.worktree_id where w.root=?",[str(root)]).fetchall(); db.close()
            except sqlite3.Error as e: rows=[('error',str(e),'','')]
            now=sorted(map(str,rows))
            if now!=last: last=now; since=time.monotonic()
            if len({r[0] for r in rows})>=len(OPS) and time.monotonic()-since>15: break
            time.sleep(.5)
        for p,o,v,s in sorted(map(lambda r:tuple(map(lambda x:x or '',r)),rows),key=lambda r:{'pass':0,'fail':1}.get(r[1],2)): out[p.removesuffix('.test.mjs')]=(o if v=='current' or o=='unknown' else f'{o}/{v}')+(f' [{s}]' if o in('unknown','error') or p=='error' else '')
        for op in OPS:
            f=h/'runs'/op; at=f.read_text().split() if f.exists() else []
            out[op]=out.get(op,'none')+f" ({len(at)} runs {'there' if any('/there/' in x for x in at) else 'here'}{' MIXED' if len({'/there/' in x for x in at})>1 else ''})"
        print(f'--- {h.name}: status\n',run(root,*cmd,'status',ok=False)[:1500])
        if any('.git' in x for x in out.values()): print(run(root,*cmd,'why','read-text.test.mjs',ok=False)[:1500])
        if remote: print('.git there:',sp.run('find there -name .git -maxdepth 8 -printf "%y %P\\n"',shell=True,cwd=h,capture_output=True,text=True).stdout)
    finally: run(root,*cmd,'stop',ok=False)
    return h.name,out
got=dict(world(l,r) for l in(0,1) for r in('','none','folder'))
table=[f'| {label} | '+' | '.join(got)+' |','|---'*(len(got)+1)+'|']
for op in OPS:
    table.append(f'| {op} | '+' | '.join(str(g.get(op,'none')).replace('|','/') for g in got.values())+' |')
print('\n'.join(table)); print({k:v for g in got.values() for k,v in g.items() if k not in OPS})
open(os.environ['GITHUB_STEP_SUMMARY'],'a').write('\n'.join(table)+'\n')

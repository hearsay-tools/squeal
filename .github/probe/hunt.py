"""032-1211: random edits in worktrees whose tests run on a loopback machine.
Every state of the store that holds the edit is compared with a cold daemon:
no key and no verdict that the changed disk does not give. argv: binary world seed steps"""
import sys,os,time,pathlib,subprocess as sp,sqlite3,json,tempfile,shutil,re,collections,random,hashlib,threading,signal
P=pathlib.Path
sq,world,seed,steps=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4]); R=random.Random(seed); LOCAL=sys.argv[5]=='local'
S=3; SHADOWS=('mjs','js','mts') if world=='vitest' else ('','js','cjs')
top=P(tempfile.mkdtemp(prefix=f'hunt-{seed}-',dir=os.environ['TMPDIR'])).resolve()
bundle=P.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'; vit=(P.cwd()/'node_modules/vitest').resolve()
N=24; LIB=range(20,24)
IMAGES={'one':'','two':'s/"nodeVersion":"v[0-9.]*"/"nodeVersion":"v26.90.1"/g\n'}

class Home:
    def __init__(s,name):
        s.dir=top/name; s.repos={}
        for d in ('.config/squeal','there/node_modules','tmp'): (s.dir/d).mkdir(parents=True)
        (s.dir/'there/node_modules/vitest').symlink_to(vit)
        (s.dir/'ssh').write_text('''#!/bin/sh
set -eu
H="${0%/*}"
if [ -f "$H/down" ]; then echo 'Connection refused' >&2; exit 255; fi
case SPLITNOW in 1) for a; do case "$a" in box*) d=$a;; esac; done; mkdir -p "$H/there/$d/node_modules"; [ -e "$H/there/$d/node_modules/vitest" ] || ln -s "$(readlink "$H/there/node_modules/vitest")" "$H/there/$d/node_modules/vitest"; HOME="$H/there/$d";; *) HOME="$H/there";; esac; export HOME; cd "$HOME"
for cmd; do :; done
case "$cmd" in
 *" runner-host "*) if [ -s "$H/frames.sed" ]; then cp "$H/frames.sed" "$H/now.$$"; sh -c "$cmd" | LC_ALL=C sed -u -f "$H/now.$$"; exit; fi;;
esac
exec sh -c "$cmd"
'''.replace('SPLITNOW','1')); (s.dir/'ssh').chmod(0o755)
        s.env=dict(HOME=str(s.dir),PATH=f"{s.dir}:{os.environ['PATH']}",TMPDIR=str(s.dir/'tmp'),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(bundle),RAYON_NUM_THREADS='2',**{f'GIT_{a}_{b}':c for a in('AUTHOR','COMMITTER') for b,c in(('NAME','T'),('EMAIL','t@example.org'))})
    def route(s,root):
        s.repos[str(root)]=dict(provider='command',providerConfig=dict(acquire=['/bin/sh','-c','B=box$(echo "$SQUEAL_WORKTREE_ROOT$SQUEAL_WORKTREE_ID" | cksum | cut -d" " -f1); if [ SPLITNOW = 1 ]; then D=$B; else D=fake; fi; echo "{\\"v\\":1,\\"id\\":\\"$B\\",\\"destination\\":\\"$D\\",\\"sleepOnIdle\\":true}"'.replace('SPLITNOW','1')],wake=['/bin/true'],sleep=['/bin/sh','-c','touch "$HOME/asleep"']),
            runners=['vitest' if world=='vitest' else 'node-test'],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))
        if not LOCAL: (s.dir/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories=s.repos)))
    def image(s,name): (s.dir/'frames.sed').write_text(IMAGES[name])
    def run(s,cwd,*a,ok=True,t=60):
        c=sp.run([str(x) for x in a],cwd=cwd,env=s.env,capture_output=True,text=True,timeout=t,stdin=sp.DEVNULL)
        if ok and c.returncode: raise Exception((a,c.returncode,c.stdout[-400:],c.stderr[-400:]))
        return (c.stdout+c.stderr).strip()
    def kill_there(s):
        n=0
        for p in P('/proc').glob('[0-9]*'):
            try: cmd=(p/'cmdline').read_bytes().decode(errors='replace'); cwd=os.readlink(p/'cwd')
            except OSError: continue
            if 'runner-host' in cmd and cwd.startswith(str(s.dir/'there')) and 'node' in cmd.split('\0')[0]:
                try: os.kill(int(p.name),9); n+=1
                except OSError: pass
        return n

head="import {test} from 'vitest';" if world=='vitest' else "import test from 'node:test';"
even="import fs from 'node:fs';\nconst even=n=>{if(typeof n!=='number'||n%2)throw Error('odd '+n)};\n"
def tests():
    t={}
    def add(n,imp,body): t[n+'.test.mjs']=f"{head}{imp}{even}test('t',async()=>{{{body}}});\n"
    for i in range(N): add(f'f{i}',f"import v from './v{i}.mjs';"+("import l from './lib/a.mjs';" if i in LIB else ''),'even(v);'+('even(l);' if i in LIB else ''))
    add('dy','',"even((await import('./dyn/d.mjs')).default);")
    add('rd','',"even(Number(fs.readFileSync('data/x.txt','utf8')));")
    add('ls','',"even(fs.readdirSync('data').length);")
    add('ex','',"even(fs.existsSync('data/flag')?1:0);")
    if world=='vitest': add('gs','','even(globalThis.G);')
    for i in range(S): add(f's{i}',f"import w from '{f'./w/w{i}' if world=='vitest' else f'./w/d{i}.cjs'}';",'even(w);')
    return t
def shadowed(root,i):
    """The file that the name `w<i>` finds now."""
    order=['.mjs','.js','.mts','.ts'] if world=='vitest' else ['','.js','.json']
    return next((q for e in order if (q:=root/'w'/f'w{i}{e}').is_file()),root/'none')
SHADOWABLE={f's{i}.test.mjs' for i in range(S)}
RUNTIME={'rd.test.mjs','ls.test.mjs','ex.test.mjs'}
def num(p):
    try: return int(re.search(r'(-?\d+)',p.read_text().split('default')[-1])[1])
    except (OSError,TypeError): return 1
def truth(root):
    o={}
    for p in root.glob('*.test.mjs'):
        n=p.name; s=p.read_text(); ok=True
        for v in re.findall(r"from '\./(v\d+\.mjs)'",s): ok&=num(root/v)%2==0
        if 'lib/a.mjs' in s: ok&=(root/'lib/a.mjs').exists() and num(root/'lib/b.mjs')%2==0
        if n in SHADOWABLE: ok=num(shadowed(root,n[1]))%2==0
        if n=='dy.test.mjs': ok=num(root/'dyn/d.mjs')%2==0
        if n=='rd.test.mjs': ok=num(root/'data/x.txt')%2==0
        if n=='ls.test.mjs': ok=len(list((root/'data').iterdir()))%2==0
        if n=='ex.test.mjs': ok=not (root/'data/flag').exists()
        if n=='gs.test.mjs': ok=num(root/'setup.mjs')%2==0
        o[n]=ok and 'BROKEN' not in s
    return o
def config(extra): 
    c=dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False))
    if world!='vitest': c['nodeTest']=[dict(name='app',include=['*.test.mjs'])]
    if extra: c['inputs']=['declared.txt']
    return json.dumps(c)
def vconfig(k): return "export default {test:{setupFiles:['./setup.mjs'],cache:false,maxWorkers:2,include:['*.test.mjs']"+(",testTimeout:%d"%(5000+k) if k else '')+"}};\n"
LOCK=lambda k:json.dumps(dict(name='w',lockfileVersion=3,requires=True,packages={'':dict(name='w',version=f'1.0.{k}')}))

def disk(root):
    names=sp.check_output(['git','ls-files','-coz','--exclude-standard','--deduplicate'],cwd=root).decode().split('\0')
    o={}
    for n in names:
        p=root/n
        if n and p.is_file(): b=p.read_bytes(); o[n]=hashlib.sha1(b'blob %d\0'%len(b)+b).hexdigest()
    return o
class Tree:
    def __init__(s,home,root): 
        s.home,s.root=home,root
    def open(s):
        gd=P(sp.check_output(['git','rev-parse','--path-format=absolute','--git-common-dir'],cwd=s.root,text=True).strip())
        s.db=sqlite3.connect(f'file:{gd}/squeal/store.sqlite?mode=ro',uri=True,timeout=20,isolation_level=None,check_same_thread=False)
        s.id=s.db.execute('select id from worktrees where root=?',[str(s.root)]).fetchone()[0]
    def snap(s,files=True):
        d=s.db; d.execute('begin')
        try:
            h=dict(d.execute('select path,hash from file_hashes where worktree_id=?',[s.id])) if files else None
            k=dict(d.execute('select path,key from test_file_keys where worktree_id=?',[s.id]))
            v={a:bool(b) for a,b in d.execute("select c.test_path,min(s.outcome='pass') from known_states s join checks c on c.id=s.check_id where s.worktree_id=? and s.validity='current' group by 1",[s.id])}
            m=dict(d.execute("select key,value from meta where key in ('dev.ledger.'||?1||'.asked','refined.'||?1)",[s.id])); a=m.get(f'dev.ledger.{s.id}.asked')
            s.waits=bool(a) and float(m.get(f'refined.{s.id}') or -1)<json.loads(a)['revision']
        finally: d.execute('commit')
        return h,k,v

colds=0
def cold(root,image,out):
    """Keys of a new daemon with an empty store and a machine of its own."""
    global colds; colds+=1; h=Home(f'cold{colds}'); to=h.dir/'repo'; keys=None
    try:
        sp.check_call(['git','clone','-q','--no-hardlinks',str(root),str(to)],stderr=sp.DEVNULL)
        for e in to.iterdir():
            if e.name!='.git': shutil.rmtree(e) if e.is_dir() and not e.is_symlink() else e.unlink()
        for e in root.iterdir():
            if e.name!='.git': sp.check_call(['cp','-a',str(e),str(to)])
        h.image(image); h.route(to); t=Tree(h,to); h.run(to,sq,'start'); t.open(); end=time.monotonic()+40
        while time.monotonic()<end:
            _,k,_=t.snap(False)
            if k and all(k.values()): keys=k; break
            time.sleep(.03)
        if keys is None: out['why']=h.run(to,sq,'status',ok=False)[-500:]
    except Exception as e: out['why']=repr(e)[:600]
    finally:
        h.run(to,sq,'stop',ok=False); h.kill_there(); shutil.rmtree(h.dir,ignore_errors=True)
    out['keys']=keys

home=Home('warm'); home.image('one'); image='one'; root=top/'warm/repo'; root.mkdir()
def git(r,*a): return home.run(r,'git',*a)
git(root,'init','-q','-b','main')
W=lambda r,n,t:((r/n).parent.mkdir(exist_ok=True),(r/n).write_text(t))
for n,t in tests().items(): W(root,n,t)
for i in range(N): W(root,f'v{i}.mjs','export default 2;')
W(root,'lib/a.mjs',"export {default} from './b.mjs';"); W(root,'lib/b.mjs','export default 2;'); W(root,'dyn/d.mjs','export default 2;')
for i in range(S):
    if world=='vitest': W(root,f'w/w{i}.ts','export default 2;')
    else: W(root,f'w/w{i}.json','2'); W(root,f'w/d{i}.cjs',f"module.exports=require('./w{i}');")
if world!='vitest': W(root,'w/package.json','{"type":"commonjs"}')
W(root,'data/x.txt','2'); W(root,'data/y.txt','2'); W(root,'declared.txt','1')
W(root,'package.json','{"name":"w","version":"1.0.0","type":"module","engines":{"node":">=22"}}'); W(root,'package-lock.json',LOCK(0)); W(root,'.gitignore','node_modules/\n')
W(root,'squeal.config.json',config(0))
if world=='vitest': W(root,'vitest.config.mjs',vconfig(0)); W(root,'setup.mjs','globalThis.G=0;export default 2;'.replace('G=0','G=2'))
git(root,'add','-A'); git(root,'commit','-qm','one'); peer=top/'warm/peer'; git(root,'worktree','add','-q','-b','peer',peer)
trees=[Tree(home,root),Tree(home,peer)]
for t in trees:
    (t.root/'node_modules').mkdir(); (t.root/'node_modules/vitest').symlink_to(vit); home.route(t.root)
count=collections.Counter(); faults=[]; daemon_pid=lambda r:None

def git_(r,*a): return home.run(r,'git',*a,ok=False)
def act(r,n):
    if R.randrange(100)>=45: return act_(r,n)
    k=R.randrange(9); other='peer' if r==root else 'main'; alt=f'alt-{r.name}'
    if k==0: W(r,f'extra/u{n}.mjs','export default 1;'); return 'new unread file'
    if k==1: W(r,f'u{n}.mjs','export default 1;'); return 'new unread file at the top'
    if k in (2,3):
        i=R.randrange(S); e=R.choice(SHADOWS); q=r/'w'/(f'w{i}.{e}' if e else f'w{i}')
        if q.exists(): q.unlink(); return 'delete shadow '+q.name
        v=R.choice([2,4,1]); q.write_text((f'export default {v};' if world=='vitest' else f'module.exports={v};')+f'//{n}'); return 'shadow '+q.name
    if k==4: git(r,'commit','--allow-empty','-qm',f'e{n}'); return 'empty commit'
    git(r,'add','-A'); git(r,'commit','--allow-empty','-qm',f'b{n}')
    if k==5: return 'commit all'
    if k==6:
        now=git(r,'branch','--show-current'); own='main' if r==root else 'peer'
        if now==own: git_(r,'branch',alt); git(r,'checkout','-q',alt); return 'switch to alt'
        git(r,'checkout','-q',own); return 'switch back'
    said=git_(r,'merge','-q','--no-edit','-X','ours',other if k==7 else alt)
    if git_(r,'diff','--name-only','--diff-filter=U'): git(r,'merge','--abort'); return 'merge given up'
    return 'merge '+(other if k==7 else alt)
def act_(r,n):
    """One change; what it did."""
    k=R.randrange(100); f=lambda:R.choice([2,2,4,1,3])
    if k<30: i=R.randrange(N); W(r,f'v{i}.mjs',f'export default {f()};//{n}'); return f'edit v{i}'
    if k<38: W(r,'lib/b.mjs',f'export default {f()};//{n}'); return 'edit lib'
    if k<42: W(r,'lib/a.mjs',f"export {{default}} from './b.mjs';//{n}"); return 'edit lib/a'
    if k<49: i=R.randrange(N); p=r/f'f{i}.test.mjs'; p.exists() and p.write_text(p.read_text()+f'//{n}\n'); return f'edit test f{i}'
    if k<53: W(r,'dyn/d.mjs',f'export default {f()};//{n}'); return 'edit dynamic'
    if k<58: W(r,'data/x.txt',str(f())); return 'edit data'
    if k<62:
        p=r/'data'/R.choice(['flag','more'])
        if p.exists(): p.unlink(); return 'delete '+p.name
        p.write_text('1'); return 'add '+p.name
    if k<67:
        p=r/f'n{R.randrange(3)}.test.mjs'
        if p.exists(): p.unlink(); return 'delete test'
        p.write_text(f"{head}import v from './v0.mjs';{even}test('t',()=>even(v));\n"); return 'add test'
    if k<71:
        i=R.randrange(N); p=r/f'v{i}.mjs'
        if p.exists(): p.unlink(); return f'delete v{i}'
        W(r,f'v{i}.mjs','export default 2;'); return f'add v{i}'
    if k<74: a,b=r/f'v{R.randrange(N)}.mjs',r/f'v{R.randrange(N)}.mjs'; a.exists() and shutil.copyfile(a,b); return 'copy over'
    if k<78: git(r,'add','-A'); git(r,'commit','--allow-empty','-qm',f'c{n}'); return 'commit'
    if k<81: git(r,'checkout','-q','--','.'); return 'checkout'
    if k<84: W(r,'squeal.config.json',config(n%2)); return 'squeal config'
    if k<87 and world=='vitest': W(r,'vitest.config.mjs',vconfig(n)); return 'vitest config'
    if k<90 and world=='vitest': v=f(); W(r,'setup.mjs',f'globalThis.G={v};export default {v};//{n}'); return 'setup'
    if k<93: W(r,'package-lock.json',LOCK(n)); return 'lockfile'
    if k<96: W(r,'.gitignore','node_modules/\n'+R.choice(['','extra/\n','*.log\n'])); return 'gitignore'
    W(r,'declared.txt',str(n)); return 'declared'

def settle(t,want,limit,snaps,allow):
    """Collect each state of the store that holds this disk. True once at rest."""
    end=time.monotonic()+limit; last=None; since=time.monotonic(); fresh=False
    while time.monotonic()<end:
        h,k,v=t.snap()
        if h==want:
            if (k,v,t.waits)!=last: snaps.append((k,v,t.waits)); last=(k,v,t.waits); since=time.monotonic()
            if k and all(k.values()) and set(v)>=set(k) and time.monotonic()-since>.35: return True
        time.sleep(.004)
    return False

def check(t,snaps,rest,colds_,say,when):
    keysets=[c['keys'] for c in colds_.values() if c.get('keys')]
    if len(keysets)<len(colds_): count['cold did not list']+=1; print('NOCOLD',when,colds_); return
    bad=set(); final=colds_[image]['keys']
    if rest:
        k=snaps[-1][0]; same=lambda c:all(k[f]==c.get(f) for f in k if f not in RUNTIME)
        if not same(final) and any(same(c) for c in keysets): final=next(c for c in keysets if same(c)); count['rests on the image before']+=1; rest='before'
    for n,(k,v,waits) in enumerate(snaps):
        at='at rest' if rest and n==len(snaps)-1 else f'state {n+1} of {len(snaps)}'
        for f,key in k.items():
            if key is None or f in RUNTIME: continue
            ok=key==final.get(f) if at=='at rest' else any(key==c.get(f) for c in keysets)
            # Its result is told to nobody before the listing.
            if not ok and waits and f in SHADOWABLE: count['shadowed, unconfirmed']+=1; continue
            if not ok and ('key',f) not in bad: bad.add(('key',f)); faults.append(f'OLD KEY {f} {at} {when}')
        for f,ok in v.items():
            if k.get(f) is None: 
                if ('nokey',f) not in bad: bad.add(('nokey',f)); faults.append(f'CURRENT WITHOUT KEY {f} {at} {when}')
            elif say.get(f)!=ok and waits and f in SHADOWABLE: count['shadowed verdict, unconfirmed']+=1
            elif say.get(f)!=ok and ('verdict',f) not in bad: bad.add(('verdict',f)); faults.append(f'WRONG VERDICT {f} pass={ok} {"RUNTIME " if f in RUNTIME else ""}{at} {when}')
        count['keys compared']+=len(k); count['verdicts compared']+=len(v)
    if rest and set(snaps[-1][0])!=set(say): faults.append(f'OTHER TEST FILES {set(snaps[-1][0])^set(say)} {when}')
    return rest

try:
    for t in trees: print(home.run(t.root,sq,'start')[:90]); t.open()
    for i,t in enumerate(trees):
        s=[]; ok=settle(t,disk(t.root),90,s,None); print('start',i,ok,len(s) and len(s[-1][0]),flush=True)
        if not ok: raise Exception(home.run(t.root,sq,'status','--full',ok=False)[-1500:])
        c={image:{}}; cold(t.root,image,c[image]); check(t,s[-1:],True,c,truth(t.root),'at the start')
    if faults: raise Exception(faults[:5])
    down=False; seen={0:{image},1:{image}}
    for n in range(1,steps+1):
        at=R.randrange(2); t=trees[at]; did=[]; r=t.root
        m=R.randrange(100); off=False
        if LOCAL and m<24: m=99
        if m<7: did.append('lost'); (home.dir/'down').touch(); home.kill_there(); down=True
        elif m<12: did.append('connection cut'); home.kill_there()
        elif m<18:
            image='two' if image=='one' else 'one'; home.image(image); home.kill_there(); did.append('image '+image)
            for s in seen.values(): s.add(image)
        elif m<24: did.append('asleep '+home.run(r,sq,'pools','sleep',ok=False)[:40].replace('\n',' '))
        elif m<29: did.append('stopped'); home.run(r,sq,'stop',ok=False); off=True
        elif m<33:
            did.append('killed'); off=True
            for p in P('/proc').glob('[0-9]*'):
                try: c=(p/'cmdline').read_bytes().split(b'\0')
                except OSError: continue
                if c[0].decode(errors='replace').endswith(P(sq).name) and b'daemon' in c and str(top/'warm').encode() in b' '.join(c)+(p/'environ').read_bytes(): os.kill(int(p.name),9)
        if R.randrange(4)==0: time.sleep(R.random()*.2)
        did.append(act(r,n))
        if R.randrange(5)==0: did.append(act(r,1000+n))
        want=disk(r); snaps=[]; before=t.snap(False)[1]
        c={i:{} for i in seen[at]}; ths=[threading.Thread(target=cold,args=(r,i,c[i])) for i in c]
        # Its own copy is made after the disk is quiet, so side by side.
        for x in ths: x.start()
        if off:
            for x in trees: home.run(x.root,sq,'start',ok=False)
        if R.randrange(6)==0 and not down and not off: rest=settle(t,want,R.random()*.5,snaps,None); did.append('(cut short)')
        else: rest=settle(t,want,5 if down else 45,snaps,None)
        if down: (home.dir/'down').unlink(); down=False; rest=rest or settle(t,want,60,snaps,None)
        for x in ths: x.join()
        first=snaps[0][0] if snaps else {}
        gone=sum(1 for f,k in first.items() if k is None and before.get(f)); word='unseen' if not snaps else 'narrow' if gone<len(before)//2 and any(first.get(f)!=k for f,k in before.items()) else 'full' if gone else 'same'
        when=f'[{world} seed {seed} step {n} tree {at}: {", ".join(did)}; {word}, {gone} of {len(before)} withdrawn, {len(snaps)} states, {"rest" if rest else "no rest"}]'
        print(when,flush=True); f0=len(faults); how=check(t,snaps,rest,c,truth(r),when)
        for f in faults[f0:]: print('FAULT',f,flush=True)
        late=[f for f in faults if ' RUNTIME ' in f]; count['undeclared reads']+=len(late); faults[:]=[f for f in faults if f not in late]
        count['steps '+word]+=1; count['states compared']+=len(snaps); count[('at rest' if rest else 'cut short' if '(cut short)' in did else 'NOT AT REST')]+=1
        if not rest and '(cut short)' not in did: print(home.run(r,sq,'status',ok=False)[-700:])
        if how is True: seen[at]={image}
        if len(faults)>30: break
finally:
    for t in trees: print(home.run(t.root,sq,'stop',ok=False)[:60])
    home.kill_there(); shutil.rmtree(top,ignore_errors=True)
for k,v in sorted(count.items()): print('COUNT',k,v)
print('SUMMARY',world,'local' if LOCAL else 'machine','seed',seed,len(faults),'faults',colds,'cold daemons')
sys.exit(1 if faults else 0)

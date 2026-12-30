"""032-1211: random edits in worktrees whose tests run on a loopback machine.
Every state of the store that holds the edit is compared with a cold daemon:
no key and no verdict that the changed disk does not give. argv: binary world seed steps"""
import sys,os,time,pathlib,subprocess as sp,sqlite3,json,tempfile,shutil,re,collections,random,hashlib,threading,signal
P=pathlib.Path
sq,world,seed,steps=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4]); R=random.Random(seed)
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
'''.replace('SPLITNOW',os.environ['SPLIT'])); (s.dir/'ssh').chmod(0o755)
        s.env=dict(HOME=str(s.dir),PATH=f"{s.dir}:{os.environ['PATH']}",TMPDIR=str(s.dir/'tmp'),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(bundle),RAYON_NUM_THREADS='2',SPLIT=os.environ.get('SPLIT','0'),**{f'GIT_{a}_{b}':c for a in('AUTHOR','COMMITTER') for b,c in(('NAME','T'),('EMAIL','t@example.org'))})
    def route(s,root):
        s.repos[str(root)]=dict(provider='command',providerConfig=dict(acquire=['/bin/sh','-c','B=box$(echo "$SQUEAL_WORKTREE_ROOT$SQUEAL_WORKTREE_ID" | cksum | cut -d" " -f1); if [ SPLITNOW = 1 ]; then D=$B; else D=fake; fi; echo "{\\"v\\":1,\\"id\\":\\"$B\\",\\"destination\\":\\"$D\\",\\"sleepOnIdle\\":true}"'.replace('SPLITNOW',os.environ['SPLIT'])],wake=['/bin/true'],sleep=['/bin/sh','-c','touch "$HOME/asleep"']),
            runners=['vitest' if world=='vitest' else 'node-test'],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))
        (s.dir/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories=s.repos)))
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
    return t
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
W(root,'data/x.txt','2'); W(root,'data/y.txt','2'); W(root,'declared.txt','1')
W(root,'package.json','{"name":"w","version":"1.0.0","type":"module","engines":{"node":">=22"}}'); W(root,'package-lock.json',LOCK(0)); W(root,'.gitignore','node_modules/\n')
W(root,'squeal.config.json',config(0))
if world=='vitest': W(root,'vitest.config.mjs',vconfig(0)); W(root,'setup.mjs','globalThis.G=0;export default 2;'.replace('G=0','G=2'))
git(root,'add','-A'); git(root,'commit','-qm','one'); peer=top/'warm/peer'; git(root,'worktree','add','-q','-b','peer',peer)
trees=[Tree(home,root),Tree(home,peer)]
for t in trees:
    (t.root/'node_modules').mkdir(); (t.root/'node_modules/vitest').symlink_to(vit); home.route(t.root)

def logs():
    for p in list((root/'.git/squeal').rglob('*.log'))+list((home.dir/'.cache').rglob('*.log'))+list((home.dir/'.local').rglob('*.log')):
        yield p,p.read_text(errors='replace').splitlines()
seen={}
def news():
    for p,l in logs():
        for x in l[seen.get(p,0):]: print('    LOG',p.name,x[:400])
        seen[p]=len(l)
def peers():
    o=[]
    for p in P('/proc').glob('[0-9]*'):
        try: c=(p/'cmdline').read_bytes().replace(b'\0',b' ').decode(errors='replace')
        except OSError: continue
        if 'runner-host' in c and 'hunt.py' not in c: o.append((int(p.name),c[-160:]))
    return sorted(o)
try:
    for t in trees: print(home.run(t.root,sq,'start')[:90]); t.open()
    for i,t in enumerate(trees):
        t0=time.monotonic(); end=t0+90
        while time.monotonic()<end:
            _,k,v=t.snap()
            if k and all(k.values()) and set(v)>=set(k): break
            time.sleep(.02)
        print('start',i,round(time.monotonic()-t0,1),len(k),flush=True)
    news()
    for n,at in enumerate([0,0,1,1,0,1,0,0,1],1):
        t=trees[at]; before=peers(); print('EDIT',n,'tree',at,'peers',[p for p,_ in before]); t0=time.monotonic()
        W(t.root,f'v{n}.mjs',f'export default 2;//{n}'); want=disk(t.root); gone=0; late=False
        while time.monotonic()-t0<60:
            h,k,v=t.snap(); el=time.monotonic()-t0
            if h==want:
                gone=max(gone,sum(1 for x in k.values() if x is None))
                if all(k.values()) and set(v)>=set(k): break
            if el>6 and not late: late=True; print('  after 6 s:',home.run(t.root,sq,'status',ok=False)[-900:])
            time.sleep(.004)
        print(f'  DONE {n} tree {at} {round(time.monotonic()-t0,1)} s, withdrawn {gone} of {len(k)}; peers now {[p for p,_ in peers()]}',flush=True); news(); time.sleep(4)
    for p in peers(): print(p)
finally:
    for t in trees: print(home.run(t.root,sq,'stop',ok=False)[:60])
    home.kill_there(); shutil.rmtree(top,ignore_errors=True)

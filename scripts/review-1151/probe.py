"""Seeded independent driver of the unchanged Journal/Writers in a killable process.

All fixture data is below TMPDIR. No persistent reader, polling GitHub or host builds.
JSONL rows preserve every step, key, currentness check, count and error.
"""
import contextlib, json, os, pathlib, random, select, shutil, signal, subprocess, sys, tempfile, time

HERE = pathlib.Path(__file__).resolve().parent
BIN = os.environ['PROBE_DRIVER']
NODE = os.environ['SQUEAL_NODE']
PM, MODE, SHARD = sys.argv[1], sys.argv[2], int(sys.argv[3])
OUT = pathlib.Path(os.environ['PROBE_RESULTS'])
OUT.mkdir(parents=True, exist_ok=True)
LOG = (OUT / f'{PM}-{MODE}-{SHARD}.jsonl').open('w', buffering=1)

def emit(**row):
    LOG.write(json.dumps(dict(manager=PM, mode=MODE, shard=SHARD, **row), sort_keys=True) + '\n')

def cmd(args, cwd):
    return subprocess.run(args, cwd=cwd, text=True, capture_output=True, check=True).stdout.strip()

def put(root, path, text):
    p = root / path
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text)

def package(root, path, value=1, version='1.0.0'):
    put(root, path + '/package.json', json.dumps(dict(name='p', version=version, main='index.cjs', exports='./index.cjs')))
    put(root, path + '/index.cjs', f'module.exports={value};\n')
    put(root, path + '/bad.cjs', 'module.exports=2;\n')

def install(root):
    modules = root / 'node_modules'
    modules.mkdir(exist_ok=True)
    if PM == 'npm':
        package(root, 'node_modules/p')
        lock = {'lockfileVersion':3, 'packages':{'node_modules/p':{'version':'1.0.0'}}}
        put(root, 'node_modules/.package-lock.json', json.dumps(lock))
        put(root, 'package-lock.json', json.dumps(lock))
    else:
        package(root, 'node_modules/.pnpm/p@1.0.0/node_modules/p')
        (modules / 'p').symlink_to('.pnpm/p@1.0.0/node_modules/p')
        lock = """lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      p:
        specifier: 1.0.0
        version: 1.0.0
packages:
  p@1.0.0:
    resolution: {integrity: sha512-review}
snapshots:
  p@1.0.0: {}
"""
        put(root, 'node_modules/.pnpm/lock.yaml', lock)
        put(root, 'pnpm-lock.yaml', lock)
        put(root, 'node_modules/.modules.yaml', '{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}')

def fixture(base, name):
    root = base / name
    root.mkdir(mode=0o700)
    cmd(['git','init','-q'], root)
    cmd(['git','config','user.name','Review'], root)
    cmd(['git','config','user.email','review@example.org'], root)
    put(root, '.gitignore', 'node_modules/\n')
    put(root, 'package.json', json.dumps({'name':'probe','type':'module','imports':{'#v':'./good.cjs'}}))
    put(root, 'good.cjs', 'module.exports=1;\n')
    put(root, 'bad.cjs', 'module.exports=2;\n')
    policy = dict(baseline=dict(onStart='lookup-then-run-missing'),nodeTest=[dict(name='app',node=NODE,include=['**/*.test.mjs'])],coverage=dict(enabled=False))
    put(root, 'squeal.config.json', json.dumps(policy))
    for i in range(8):
        put(root, f'v{i}.mjs', 'export default 1;\n')
        # Explicit marker plus named import, one nested search location.
        prefix = '../' if i == 7 else './'
        name = f'sub/t{i}.test.mjs' if i == 7 else f't{i}.test.mjs'
        put(root, name, f"import test from 'node:test';import assert from 'node:assert/strict';import {{createRequire}} from 'node:module';import v from '{prefix}v{i}.mjs';const require=createRequire(import.meta.url);test('works',()=>{{assert.equal(require('p'),1);assert.equal(require('#v'),1);assert.equal(v,1)}});\n")
    install(root)
    cmd(['git','add','.'], root)
    cmd(['git','commit','-qm','initial'], root)
    cmd(['git','branch','initial'], root)
    return root

class Driver:
    def __init__(self, root):
        self.root = root
        self.log = (OUT / f'driver-{PM}-{MODE}-{SHARD}.log').open('a')
        self.p = subprocess.Popen([BIN,'--exact','driver','--ignored','--nocapture'],env=dict(os.environ,PROBE_ROOT=str(root)),stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=self.log,bufsize=0,start_new_session=True)
        self.buffer = b''
        self.get()
    def get(self):
        end = time.monotonic() + 90
        while time.monotonic() < end:
            if b'\n' not in self.buffer:
                if not select.select([self.p.stdout],[],[],max(0,end-time.monotonic()))[0]: break
                part = os.read(self.p.stdout.fileno(), 65536)
                if not part: break
                self.buffer += part
                continue
            raw, self.buffer = self.buffer.split(b'\n',1)
            line = raw.decode()
            self.log.write(line+'\n');self.log.flush()
            if line.startswith('PROBE '): return json.loads(line[6:])
        raise RuntimeError(f'driver protocol failed; returncode={self.p.poll()}')
    def op(self, op):
        self.p.stdin.write((op+'\n').encode());self.p.stdin.flush()
        return self.get()
    def close(self, kill=False):
        if self.p.poll() is None:
            if kill: os.killpg(self.p.pid,signal.SIGKILL)
            else:
                self.p.stdin.write(b'stop\n');self.p.stdin.flush()
            try: self.p.wait(timeout=30)
            except subprocess.TimeoutExpired:
                os.killpg(self.p.pid,signal.SIGKILL);self.p.wait();raise
        self.log.close()

def read(root):
    common = pathlib.Path(cmd(['git','rev-parse','--path-format=absolute','--git-common-dir'], root))
    return json.loads(cmd([sys.executable,str(HERE/'read.py'),str(common/'squeal-dev/store.sqlite')], root))

def keymap(s): return {f['path']:f['key'] for f in s['files']}

def cold(root, warm, session, step):
    warm.close()
    common = pathlib.Path(cmd(['git','rev-parse','--path-format=absolute','--git-common-dir'], root))
    store = common / 'squeal-dev'
    saved = common / 'review-saved'
    store.rename(saved)
    try:
        c = Driver(root)
        try:
            s = c.op('settle')
            rows = read(root)
        finally: c.close()
        return s, rows
    finally:
        if store.exists(): shutil.rmtree(store)
        saved.rename(store)

def compare(root, d, s, session, step, retained=None):
    rows = read(root)
    c, coldrows = cold(root,d,session,step)
    wanted = keymap(c)
    differences = {p:[k,wanted.get(p)] for p,k in keymap(s).items() if k != wanted.get(p)}
    retained_differences = []
    if retained:
        retained_differences = [r for r in retained['keys'] if r[3] is not None and r[3] != wanted.get(r[2])]
    emit(session=session,step=step,kind='cold-parity',warm=s,cold=c,warm_row_counts={k:len(v) if isinstance(v,list) else v for k,v in rows.items()},cold_row_counts={k:len(v) if isinstance(v,list) else v for k,v in coldrows.items()},differences=differences,retained_differences=retained_differences,retained=retained)
    return Driver(root)

def random_session(base, seed):
    rng = random.Random(seed)
    root = fixture(base, f'random-{seed}')
    d = Driver(root)
    try:
        s = d.op('settle')
        d = compare(root,d,s,seed,'initial')
        d.op('settle')
        for n in range(2):
            d.close();d=Driver(root);d.op("settle")
            emit(session=seed,step=f"pre-edit-restart-{n}",kind="first-edit-restart")
            i = rng.randrange(7)
            put(root,f'v{i}.mjs',f'export default {rng.choice([1,2])};\n// seed {seed} step {n}\n')
            d.op('confirm');d.op('commit');kept=read(root)
            s=d.op('settle')
            d=compare(root,d,s,seed,f'edit-{n}',kept);d.op('settle')
        cmd(['git','add','.'],root);cmd(['git','commit','-qm','edit'],root)
        s=d.op('refresh');d=compare(root,d,s,seed,'commit');d.op('settle')
        cmd(['git','checkout','-q','initial'],root)
        s=d.op('refresh');d=compare(root,d,s,seed,'branch-switch');d.op('settle')
        peer=root.with_name(root.name+'-peer')
        cmd(['git','worktree','add','-q','--detach',str(peer)],root)
        install(peer)
        put(peer,'v1.mjs',f'export default {rng.choice([1,2])};\n// sibling {seed}\n')
        p=Driver(peer)
        try: peerstate=p.op('settle');emit(session=seed,step='sibling',kind='sibling-edit',snapshot=peerstate,rows=read(peer))
        finally: p.close()
        s=d.op('refresh');d=compare(root,d,s,seed,'sibling-edit');d.op('settle')
        d.close();d=Driver(root);s=d.op('settle')
        d=compare(root,d,s,seed,'restart')
        emit(session=seed,kind='session-complete',steps=7)
    finally: d.close()

CASES=['lock-only','lock-and-install','nearer-appears','nearer-disappears','link-target','workspace-content','replace-modules','exports','imports','bytes-only']

def prepare_case(root, case):
    if case in ['ignore-state','git-add']:
        put(root,'loose.mjs','export default 1;\n')
        path=root/'t1.test.mjs';path.write_text(path.read_text().replace("from './v1.mjs'","from './loose.mjs'"))
    if case=='ordinary-other':put(root,'unused.mjs','export default 1;\n')
    if case=='root-exports':
        value=json.loads((root/'package.json').read_text());value['exports']={'./v':'./good.cjs'};(root/'package.json').write_text(json.dumps(value))
        for path in list(root.glob('t*.test.mjs'))+[root/'sub/t7.test.mjs']:
            path.write_text(path.read_text().replace("assert.equal(require('#v'),1);","assert.equal(require('#v'),1);assert.equal(require('probe/v'),1);"))
    if case=='tsconfig':put(root,'tsconfig.json','{}\n')
    if case=='nearer-manifest':put(root,'sub/bad.cjs','module.exports=2;\n')
    if case=='nearer-disappears':
        package(root,'sub/node_modules/p')
    if case in ['link-target','workspace-content']:
        shutil.rmtree(root/'node_modules/p') if not (root/'node_modules/p').is_symlink() else (root/'node_modules/p').unlink()
        package(root,'packages/p');package(root,'packages/other',2)
        (root/'node_modules/p').symlink_to('../packages/p')

def mutate(root, case):
    p=root/'node_modules/p'
    if case=='ordinary-second':put(root,'v0.mjs','export default 1;\n// a second save after capture\n');return
    if case=='ordinary-other':put(root,'unused.mjs','export default 2;\n');return
    if case=='ignore-state':
        with (root/'.gitignore').open('a') as f:f.write('loose.mjs\n')
        return
    if case=='git-add':cmd(['git','add','loose.mjs'],root);return
    if case=='git-rm':cmd(['git','rm','--cached','v1.mjs'],root);return
    if case=='nearer-lock':put(root,'sub/package-lock.json','{"lockfileVersion":3,"packages":{}}\n');return
    if case=='nearer-tsconfig':put(root,'sub/tsconfig.json','{"compilerOptions":{"baseUrl":"."}}\n');return
    if case=='project-lock':
        lock=root/('package-lock.json' if PM=='npm' else 'pnpm-lock.yaml');lock.write_text(lock.read_text().replace('1.0.0','2.0.0'));return
    if case=='installed-lock':
        lock=root/('node_modules/.package-lock.json' if PM=='npm' else 'node_modules/.pnpm/lock.yaml');lock.write_text(lock.read_text().replace('1.0.0','2.0.0'));return
    if case=='modules-yaml':put(root,'node_modules/.modules.yaml','{}\n');return
    if case=='tsconfig':put(root,'tsconfig.json','{"compilerOptions":{"baseUrl":"."}}\n');return
    if case=='head':cmd(['git','commit','--allow-empty','-qm','late-head'],root);return
    if case=='nearer-manifest':put(root,'sub/package.json','{"imports":{"#v":"./bad.cjs"}}\n');return
    if case=='root-exports':
        value=json.loads((root/'package.json').read_text());value['exports']['./v']='./bad.cjs';(root/'package.json').write_text(json.dumps(value));return
    if case=='during-recheck':
        root.with_name(root.name+'-gate.json').write_text(json.dumps({'case':'installed-lock-and-bytes'}));return
    if case in ['lock-only','lock-and-install']:
        lock=root/('node_modules/.package-lock.json' if PM=='npm' else 'node_modules/.pnpm/lock.yaml')
        text=lock.read_text().replace('1.0.0','2.0.0');lock.write_text(text)
        project=root/('package-lock.json' if PM=='npm' else 'pnpm-lock.yaml');project.write_text(text)
        if case=='lock-and-install':
            (p/'package.json').write_text(json.dumps(dict(name='p',version='2.0.0',main='index.cjs')))
            (p/'index.cjs').write_text('module.exports=2;\n')
    elif case=='nearer-appears': package(root,'sub/node_modules/p',2)
    elif case=='nearer-disappears':
        shutil.rmtree(root/'sub/node_modules/p');(p/'index.cjs').write_text('module.exports=2;\n')
        (p/'package.json').write_text(json.dumps(dict(name='p',version='2.0.0',main='index.cjs')))
    elif case=='link-target':
        p.unlink();p.symlink_to('../packages/other')
    elif case=='workspace-content': (p/'index.cjs').write_text('module.exports=2;\n')
    elif case=='replace-modules':
        old=root/'old-install';(root/'node_modules').rename(old);install(root)
        package(root,'node_modules/p' if PM=='npm' else 'node_modules/.pnpm/p@1.0.0/node_modules/p',2,'2.0.0')
        shutil.rmtree(old)
    elif case=='exports':
        value=json.loads((p/'package.json').read_text());value['exports']='./bad.cjs';(p/'package.json').write_text(json.dumps(value))
    elif case=='imports':
        value=json.loads((root/'package.json').read_text());value['imports']['#v']='./bad.cjs';(root/'package.json').write_text(json.dumps(value))
    elif case=='bytes-only': (p/'index.cjs').write_text('module.exports=2;\n')

def install_case(base, case, rep, cut=None):
    root=fixture(base,f'{case}-{rep}-{cut or "live"}')
    prepare_case(root,case)
    # Keep workspace fixture tracked before initial discovery.
    cmd(['git','add','.'],root)
    cmd(['git','commit','--allow-empty','-qm','case'],root)
    if case in ['ignore-state','git-add']:
        cmd(['git','rm','--cached','loose.mjs'],root);cmd(['git','commit','-qm','leave loose input untracked'],root)
    if os.environ.get('PROBE_ALREADY_DIRTY'):
        for name in ['package.json','package-lock.json','pnpm-lock.yaml','tsconfig.json']:
            path=root/name
            if path.exists():path.write_text(path.read_text()+'\n')
    d=Driver(root)
    try:
        before=d.op('settle');initial=read(root)
        put(root,'v0.mjs','export default 1;\n// ordinary edit\n')
        if cut!='before-reconcile':
            staged=d.op('confirm')
            emit(kind='pre-window',case=case,rep=rep,subset=staged['subset'])
            if case=='during-recheck':assert staged['subset']==1,'no narrow path before race'
            if cut=='after-commit': d.op('commit')
        before_kill=read(root) if cut else None
        if cut:
            d.close(kill=True)
            mutate(root,case)
            d=Driver(root)
            interim=d.op('ready');retained=read(root)
        else:
            mutate(root,case)
            d.op('commit');retained=read(root)
        # Direct fresh Node is an independent verdict oracle, before any rerun.
        gate=root.with_name(root.name+'-fired.json')
        if case=='during-recheck': assert gate.exists(),'recheck gate did not fire'
        plain={}
        for path in ['t'+str(n)+'.test.mjs' for n in range(7)]+['sub/t7.test.mjs']:
            r=subprocess.run([NODE,'--test',path],cwd=root,capture_output=True,text=True)
            plain[path]=r.returncode==0
        after=d.op('settle');final=read(root)
        false_passes=[f['path'] for f in after['files'] if f['current'] and not f['fail'] and plain.get(f['path']) is False]
        # Check the intermediate committed store too, not just its eventual repair.
        intermediate_false=[r for r in retained['states'] if r[1] in plain and not plain[r[1]] and r[2]=='pass' and r[3]=='current']
        emit(kind='install-change',case=case,rep=rep,cut=cut,before_kill=before_kill,before=before,after=after,plain=plain,initial=initial,retained=retained,final=final,false_passes=false_passes,intermediate_false_passes=intermediate_false,runs_added=final['runs']-initial['runs'],gate=json.loads(gate.read_text()) if gate.exists() else None)
        d=compare(root,d,after,rep,f'{case}-{cut or "live"}',retained)
    finally: d.close()


def startup_case(base, stop, kind, when, rep):
    root=fixture(base,f'start-{stop}-{kind}-{when}-{rep}')
    d=Driver(root)
    try:
        d.op('settle');d.close(kill=stop=='kill')
        def change():
            if kind=='edit':put(root,'v1.mjs','export default 2;\n')
            elif kind=='config':
                value=json.loads((root/'squeal.config.json').read_text());value['inputs']={'t1.test.mjs':['bad.cjs']};(root/'squeal.config.json').write_text(json.dumps(value))
            else:mutate(root,'lock-and-install')
        if when=='before':change()
        d=Driver(root)
        if when=='after':change()
        before_inventory=read(root)
        d.op('ready');retained=read(root)
        current={s[1] for s in retained['states'] if s[3]=='current'}
        retained['keys']=[k for k in retained['keys'] if k[2] in current]
        state=d.op('settle')
        emit(kind='startup-restart',stop=stop,change=kind,when=when,rep=rep,before_inventory=before_inventory,retained=retained,after=state)
        d=compare(root,d,state,rep,f'start-{stop}-{kind}-{when}',retained)
    finally:d.close()


def peer_first_edit(base, rep):
    root=fixture(base,f'peer-before-first-edit-{rep}')
    d=Driver(root)
    try:
        d.op('settle');d.close();d=Driver(root);d.op('settle')
        peer=root.with_name(root.name+'-peer')
        cmd(['git','worktree','add','-q','--detach',str(peer)],root);install(peer)
        p=Driver(peer)
        try:
            p.op('settle');put(peer,'v2.mjs','export default 2;\n');other=p.op('refresh')
            assert other['revision']>0,other
        finally:p.close()
        put(root,'v0.mjs','export default 1;\n// first edit after peer revision\n')
        stage=d.op('confirm');d.op('commit');kept=read(root)
        withdrawn=sum(k[3] is None for k in kept['keys']);assert withdrawn==8,(withdrawn,stage)
        state=d.op('settle')
        emit(kind='peer-first-edit',rep=rep,peer_revision=other['revision'],pending_subset=stage['subset'],withdrawn=withdrawn,retained=kept)
        d=compare(root,d,state,rep,'peer-before-first-edit',kept)
    finally:d.close()

def main():
    with tempfile.TemporaryDirectory(prefix=f'review-1151-{PM}-',dir=os.environ['TMPDIR']) as raw:
        base=pathlib.Path(raw)
        if MODE=='random':
            cases=[('random', SHARD*10+n) for n in range(10)]
        elif MODE=='windows': cases=[(case,n) for case in ['imports','exports','root-exports','project-lock','installed-lock','tsconfig','head','nearer-manifest','nearer-lock','nearer-tsconfig','link-target','ordinary-second','ordinary-other','ignore-state','git-add','git-rm','during-recheck']+(['modules-yaml'] if PM=='pnpm' else []) for n in range(5)]
        elif MODE=='peer': cases=[('peer',n) for n in range(5)]
        elif MODE=='startup': cases=[(stop,kind,when,n) for n,(stop,kind,when) in enumerate([(stop,kind,when) for stop in ['clean','kill'] for kind in ['edit','config','install'] for when in ['before','after']]+[('clean','edit','before'),('kill','config','after'),('kill','install','before')])]
        elif MODE=='install': cases=[(case,n) for case in CASES for n in range(int(os.environ.get('PROBE_REPETITIONS','5')))]
        else: cases=[(case,n,cut) for case in ['link-target','lock-and-install','workspace-content'] for n in range(int(os.environ.get('PROBE_REPETITIONS','5'))) for cut in ['before-reconcile','before-commit','after-commit']]
        if os.environ.get('PROBE_CASES'):
            cases=[args for args in cases if args[0] in os.environ['PROBE_CASES'].split(',')]
        for args in cases:
            try:
                if MODE=='random': random_session(base,args[1])
                elif MODE=='startup': startup_case(base,*args)
                elif MODE=='peer': peer_first_edit(base,args[1])
                else: install_case(base,*args)
            except Exception as error:
                import traceback
                emit(kind='error',case=args,error=str(error),trace=traceback.format_exc())
        emit(kind='complete',requested=len(cases))
    LOG.close()

if __name__ == "__main__":
    main()

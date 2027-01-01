import json,os,sys,time,random,sqlite3,subprocess as sp,threading,tempfile,shutil
from pathlib import Path
sys.path.insert(0,os.environ['RV_REPO']+'/bench/beta-check/load')
from project import Project
AREA=Path(os.environ['RV_AREA']); LOOKS=Path(os.environ['RV_LOOKS'])
N=12
def scene(side,kind,secs):
    LOOKS.write_text('')
    b=Path(tempfile.mkdtemp(dir=AREA,prefix=f'{side}-{kind}-'))
    p=Project(b,[AREA/f'squeal-{side}'],str(Path(shutil.which('node')).parent)); r=p.donor
    if 'RV_LOCAL' not in os.environ: p.env['SQUEAL_RUNNER_HOST']=os.environ['RV_REPO']+'/plugins/claude-code/dist/cli/squeal.mjs'
    def put(path,text):
        f=r/path; f.parent.mkdir(parents=True,exist_ok=True); f.write_text(text)
    put('package.json','{"type":"module","private":true}'); put('package-lock.json','{"lockfileVersion":3}')
    put('.gitignore','node_modules/\nign/\n'); put('ign/out/start','0'); (r/'node_modules').mkdir()
    put('squeal.config.json',json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'),lint=dict(enabled=False),coverage=dict(enabled=False),nodeTest=[dict(name='app',include=['test/*.test.mjs'])])))
    rate,size=(int(x) for x in kind[4:].split('x')) if kind.startswith('pace') else (0,3000)
    pads=[f'pkg{i%60}/sub{i%4}/f{i}.txt' for i in range(3000)] if not rate else [f'pkg{i%50}/d{i//50%40}/f{i}.txt' for i in range(size)]
    for x in pads: put(x,'0')
    for i in range(N):
        put(f'src/s{i}.mjs','export default 0;\n')
        put(f'test/t{i}.test.mjs',f"import {{test}} from 'node:test';import v from '../src/s{i}.mjs';test('case{i:02}X',()=>{{if(v%2)throw Error('odd')}});\n")
    put('src/loop.mjs','export default 0;\n')
    put('test/loop.test.mjs',"""import {test} from 'node:test';import fs from 'node:fs';import v from '../src/loop.mjs';
test('loops',async()=>{const end=Date.now()+(v?20000:0);let n=0;while(Date.now()<end){const f='pkg1/sub1/t'+(n++%5);fs.writeFileSync(f,'x');await new Promise(r=>setTimeout(r,3));fs.unlinkSync(f)}});\n""")
    p.git(r,'init','-q','-b','main'); p.git(r,'add','.'); p.git(r,'commit','-qm','one')
    db=None
    def verdict(name):
        nonlocal db
        try:
            if db is None: db=sqlite3.connect(f'file:{r}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=.3)
            return db.execute("""select group_concat(outcome) from known_states s join checks c on s.check_id=c.id where validity='current' and kind='test' and c.full_name like ?
              and not exists (select 1 from meta where key='dev.withdrawn.'||s.worktree_id)""",(f'%{name}%',)).fetchone()[0]
        except sqlite3.OperationalError: return None
    def until(test,t):
        end=time.monotonic()+t
        while time.monotonic()<end:
            if test(): return True
            time.sleep(.02)
        return False
    want=[0]*N
    right=lambda i: verdict(f'case{i:02}X')==('fail' if want[i]%2 else 'pass')
    out=dict(side=side,kind=kind)
    stop=threading.Event(); wrote=[0]
    def writer():
        n=0; t00=time.monotonic()
        while not stop.is_set():
            n+=1
            if kind=='build':
                d=r/f'ign/out/d{n%7}'; d.mkdir(parents=True,exist_ok=True)
                for k in range(20): (d/f'o{k}').write_text(str(n))
                if n%3==0: shutil.rmtree(d)
                time.sleep(.01)
            elif kind=='churn':
                f=r/f'pkg{n%3}/sub{n%3}/tmp{n%9}'; f.write_text('x'); time.sleep(.004); f.unlink()
            elif kind=='inplace':
                for x in pads[(n*100)%3000:(n*100)%3000+100]: (r/x).write_text(str(n))
                time.sleep(.02)
            elif rate:
                # Known files, in place, at an even pace: each one again after the whole round.
                step=max(1,rate//50)
                for k in range(step): (r/pads[(n*step+k)%size]).write_text(str(n))
                stop.wait(max(0,t00+n/50-time.monotonic()))
            elif kind=='burst':
                for x in pads: (r/x).write_text(str(n))
                stop.wait(4)
            elif kind=='foreign':   # no name comes or goes, one folder after another is touched by a rename beside it
                f=r/'src/s0.mjs'; g=r/'src/.s0.tmp'; g.write_text(f.read_text()); os.replace(g,f); time.sleep(.05)
            else: stop.wait(1)
            wrote[0]=n
    try:
        p.sq(r,'start',wait=60)
        if not until(lambda: all(right(i) for i in range(N)),float(os.environ.get('RV_WAIT','90'))): raise RuntimeError('no baseline: '+p.sq(r,'status','--full',ok=False)[:1500])
        time.sleep(3)
        pid=None
        for d in Path('/proc').iterdir():
            if d.name.isdigit():
                try: exe=os.readlink(d/'exe')
                except OSError: continue
                if exe==str(AREA/f'squeal-{side}'):
                    c=int((d/'stat').read_text().rsplit(')',1)[1].split()[11]); 
                    if pid is None or c>pid[1]: pid=(int(d.name),c)
        pid=pid[0]
        def cpu():
            f=Path(f'/proc/{pid}/stat').read_text().rsplit(')',1)[1].split(); return [int(x)/100 for x in f[11:15]]
        LOOKS.write_text(''); c0=cpu(); t0=time.monotonic(); lat=[]
        th=threading.Thread(target=writer); th.start()
        if kind=='testloop': put('src/loop.mjs','export default 1;\n')
        time.sleep(1); i=0
        while time.monotonic()-t0<secs:
            want[i]+=1; put(f'src/s{i}.mjs',f'export default {want[i]};\n'); t=time.monotonic()
            ok=until(lambda: right(i),25); lat.append(round(time.monotonic()-t,2) if ok else None)
            time.sleep(1.5); i=(i%(N-1))+1
            if kind=='testloop' and len(lat)%6==0: put('src/loop.mjs',f'export default {len(lat)};\n')
        took=time.monotonic()-t0; c1=cpu(); lines=LOOKS.read_text().splitlines()
        stop.set(); th.join()
        out['settled']=until(lambda: all(right(i) for i in range(N)),40)
        looks=[l.split('\t') for l in lines if l.startswith('LOOK')]; st=[l for l in lines if l.startswith('STOOD')]
        why={}
        for l in st: why[l]=why.get(l,0)+1
        ok=[l for l in looks if l[2]=='ok']
        s=sorted(x if x is not None else 99 for x in lat)
        out.update(secs=round(took,1),edits=len(lat),late=lat.count(None),median=s[len(s)//2],worst=s[-1],lat=lat,looks=len(looks),failed=len(looks)-len(ok),
          full=sum(l[3]=='true' for l in looks),full_failed=sum(l[3]=='true' and l[2]!='ok' for l in looks),moving=sum(l[4]=='true' for l in looks),look_ms=sum(int(l[5]) for l in looks)//1000,
          said={k:sum(l[2]==k for l in looks) for k in {l[2] for l in looks}},cpu=[round(a-b,2) for a,b in zip(c1,c0)],wrote=wrote[0],why=sorted(why.items(),key=lambda x:-x[1])[:8])
    except Exception as e: out['error']=repr(e)[:1800]
    finally:
        stop.set()
        try: p.sq(r,'stop',ok=False,wait=60)
        except Exception as e: out['stop']=repr(e)[:200]
        if db: db.close()
    print('SCENE',json.dumps(out),flush=True)
    shutil.rmtree(b,ignore_errors=True)
for spec in sys.argv[1:]:
    side,kind,secs=spec.split(':'); scene(side,kind,int(secs))

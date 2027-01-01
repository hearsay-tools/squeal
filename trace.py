import os, random, json, time, subprocess as sp, tempfile, sys, re, sqlite3
from pathlib import Path
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
clock=lambda: time.time_ns()/1e6
series=int(sys.argv[1]); rng=random.Random(13771396)
bin=str(Path('target/debug/squeal').resolve())
home=Path(tempfile.mkdtemp()).resolve(); root=home/'r'; root.mkdir(); (root/'node_modules').mkdir()
env=dict(HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),PATH=os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1')
def run(*a,check=True,timeout=40):
    p=sp.run(a,cwd=root,env=env,capture_output=True,text=True,timeout=timeout)
    if check and p.returncode: raise RuntimeError((a,p.returncode,p.stdout[-1200:],p.stderr[-1200:]))
    return p
names=['needle.test.mjs','mid.mjs','leaf.mjs']; peer='peer.test.mjs'
templates=["import test from 'node:test';import {value} from './mid.mjs';const bit=BIT;test('parity',()=>{if(value^bit)throw Error('odd')});",
"import {value as v} from './leaf.mjs';const bit=BIT;export const value=v^bit;",
"const bit=BIT;export const value=bit;"]
def put(i,bit,seq):
    tmp=home/'incoming'; tmp.write_text(templates[i].replace('BIT',str(bit))+f'//{seq}\n'); tmp.replace(root/names[i])
def truth():
    return [int(re.search('const bit=(\\d)',(root/name).read_text())[1]) for name in names]
def status(paths,ms=12000):
    start=clock(); p=run(bin,'status','--wait',str(ms),'--json',*paths,check=False); end=clock()
    try: v=json.loads(p.stdout); sel=v['selection']
    except Exception: raise RuntimeError((p.returncode,p.stdout[:400],p.stderr[-1000:]))
    assert sel==v['wait'] and sel['code']==p.returncode and sel['result']=={0:'pass',1:'fail',3:'none'}[p.returncode],(sel,p.stderr[-500:])
    if p.returncode!=3:
        files=sel['testFiles']; assert sorted(f['path'] for f in files)==sorted(paths) and all(f['state']=='current' for f in files),sel
        assert any(f['verdict']=='fail' for f in files)==bool(p.returncode),sel
    trace=[(k,float(t)/1000) for k,t in re.findall(r'TRACE (\w+) (\d+)',p.stderr)]
    return start,end,p.returncode,sel,trace
run('git','init','-q')
(root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'runner':{'tierSize':4}}))
for i in range(3): put(i,0,0)
(root/peer).write_text("import test from 'node:test';test('steady',()=>{});")
(root/'wave.mjs').write_text('export const wave=0;')
for n in range(120):
    (root/f'w{n}.test.mjs').write_text("import test from 'node:test';import {wave} from './wave.mjs';import {appendFileSync} from 'node:fs';test('wave',()=>appendFileSync('../ends',wave+' '+"+str(n)+"+'\\n'));")
for n in range(350 if series!=2 else 950):
    (root/f'other{n}.test.mjs').write_text("import test from 'node:test';test('steady',()=>{});")
run('git','add','.'); run('git','-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed')
ends=home/'ends'; ends.touch(); count=lambda: len(ends.read_text().splitlines())
c=Counter(); wave=0; last=0
try:
    run(bin,'start'); first=status([names[0],peer],30000); print('initial',first[2],first[3].get('reason')); assert first[2]==0
    db=sqlite3.connect('file:'+str(root/'.git/squeal/store.sqlite')+'?mode=ro',uri=True)
    with ThreadPoolExecutor(max_workers=1) as pool:
        for j in range(140):
            if not wave or count()-last>=108:
                wave+=1; last=count(); (root/'wave.mjs').write_text(f'export const wave={wave};'); time.sleep(.06)
            prior=truth(); which=rng.randrange(3); delay=rng.uniform(45,180)
            paths=[names[0]]+([peer] if j%4==0 else [])
            def edit():
                put(which,1-prior[which],j+1); return clock()
            before=count()
            if delay<0: at=edit(); time.sleep(rng.random()*.004)
            f=pool.submit(status,paths)
            if delay>=0:
                time.sleep(delay/1000); at=edit()
            start,end,got,s,trace=f.result(); after=count()
            how,when=next(((k,t) for k,t in reversed(trace) if k in ['own','part','whole']),('none',0)); c[how]+=1
            bits=truth() if at<=end else prior; expect=sum(bits)%2
            c['waits']+=1; c[s['result']]+=1; c['landed_inside']+=int(after>before and end>=at); c['beside']+=int(after-last<120); c['edit'+str(which)]+=1
            if got==3: c[s['reason']]+=1
            elif got!=expect:
                lead=end-at; pre=at<=start; r=s['verdict']['revision'];
                log=db.execute('SELECT number,changes FROM revisions WHERE number>=? ORDER BY number LIMIT 4',(r,)).fetchall()
                c['mismatch']+=1; c['before_launch']+=int(pre); c['lead20']+=int(lead>20)
                c['before_'+how]+=int(at<when)
                print('DISAGREE',j,names[which],bits,expect,got,'relative to edit',[(k,round(t-at,2)) for k,t in trace[-8:]],'rev',r,str(log)[:170])
            if j%30==29: print('PROGRESS',j+1,count(),dict(c))
    print('TOTAL',series,wave,count(),dict(c)); assert c['pass'] and c['fail'] and c['beside'] and c['landed_inside']
finally: run(bin,'stop',check=False,timeout=100)

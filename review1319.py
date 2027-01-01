import json, hashlib, subprocess as sp, os, sys, time, sqlite3, contextlib, random, re, tempfile, collections, traceback
from pathlib import Path as P
T=P(os.environ['TMPDIR']); now=time.monotonic; sleep=time.sleep
sq={x:[T/'bin'/x] for x in ('base','head')}
sq['beta']=[T/'beta/bin/squeal']; sq['stable']=['node','--disable-warning=ExperimentalWarning',T/'stable/dist/cli/squeal.mjs']
host=P.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'
def content(n,branches=0,name='target'):
    return 'export function '+name+'(x){'+''.join('if(x==='+str(i)+') return x;' for i in range(branches))+'return '+str(n)+';}\n'
def config(t,th=7):
    (t/'squeal.config.json').write_text(json.dumps({'coverage':{'enabled':True,'untested':True},'crap':{'enabled':True,'threshold':th},'complexity':{'enabled':True,'threshold':5,'blocking':sys.argv[1]=='impact'}, 'nodeTest':[{'name':'app','include':['**/*.test.mjs']}], 'baseline':{'onStart':'lookup-then-run-missing'}}))
class Rig:
 def __init__(s,folder,v,per=20,nt=1):
    s.v=v; s.home=P(folder); s.ts=[s.home/str(j) for j in range(nt)]; t=s.ts[0]; t.mkdir(); s.store=t/'.git/squeal'; s.proc=None
    s.ids=[hashlib.sha256(str(x).encode()).hexdigest()[:16] for x in s.ts]
    s.log=s.home/'log'; s.env=dict(PATH=os.environ['PATH'],HOME=folder,TMPDIR=folder,XDG_RUNTIME_DIR=folder,GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8')
    s.git(0,'init','-q'); config(t); (t/'.gitignore').write_text('node_modules/\n'); (t/'package.json').write_text('{"type":"module","name":"sample","private":true}')
    (t/'aa.mjs').write_text(content(42,0,'hit')+content(41,4,'miss'))
    (t/'zz.test.mjs').write_text("import test from 'node:test'; import {hit} from './aa.mjs'; test('one',()=>{if(hit()!==42) throw Error()});\n")
    (t/'target.mjs').write_text(content(3))
    for i in range(320): (t/f'm{i:03}.mjs').write_text(''.join(content(i+j,0,'fn'+str(j)) for j in range(per)))
    (t/'bb.mjs').write_text(content(13))
    s.git(0,'add','.'); s.git(0,'commit','-qm','initial')
    for x in s.ts[1:]:s.git(0,'worktree','add','-q','--detach',x)
    for x in s.ts:(x/'node_modules').mkdir()
 def run(s,i,*args,data='',ok=True):
    a=sp.run(args,cwd=s.ts[i],env=s.env,input=data,text=True,capture_output=True,timeout=18)
    if ok and a.returncode:raise Exception((args,a.returncode,a.stdout[-500:],a.stderr[-500:]))
    return a.stdout+a.stderr
 def git(s,i,*args):return s.run(i,'git','-c','user.name=Review','-c','user.email=r@example.org',*args)
 def cmd(s,i,*args,**kw):return s.run(i,*sq[s.v],*args,**kw)
 def start(s,i=0,v=None):
    if v:s.v=v
    if s.v in ('base','head'):s.env['SQUEAL_RUNNER_HOST']=str(host)
    else:s.env.pop('SQUEAL_RUNNER_HOST',None)
    with s.log.open('a') as log:s.proc=sp.Popen([*sq[s.v],'daemon',s.ts[i]],cwd=s.ts[i],env=s.env,stdout=log,stderr=log)
    s.wait(lambda:s.sql('select count(*) from meta'),10)
 def stop(s,cut=False):
    if s.proc is None:return
    p=s.proc;s.proc=None
    if cut:p.kill()
    else:p.terminate()
    rc=p.wait(12)
    if rc not in ([-9] if cut else [0,-15]):print('EXIT',rc,s.log.read_text()[-500:])
    return rc
 def sql(s,q,*args):
    try:
        with contextlib.closing(sqlite3.connect(f'file:{s.store}/code.sqlite?mode=ro',uri=True,timeout=.25)) as db:return db.execute(q,args).fetchall()
    except sqlite3.OperationalError as e:
        if re.search('no such table|unable to open|locked|busy',str(e)):return []
        raise
 def key(s,i):return 'coverage:'+s.ids[i]
 def meta(s,key):
    r=s.sql('select value from meta where key=?',key)
    return r and json.loads(r[0][0]) or {}
 def count(s,i):return s.sql('select measure,outcome,count(*) from states where worktree_id=? group by 1,2',s.ids[i])
 def diag(s,i):
    m=s.meta(s.key(i)); return (s.v,i,s.meta('pass:'+s.ids[i]),len(m.get('files',{})),m.get('files',{}).get('aa.mjs'),s.count(i),s.meta(s.key(i)+':'),s.log.read_text()[-500:])
 def wait(s,f,lim=15,delay=.003):
    end=now()+lim
    while now()<end:
        if s.proc and s.proc.poll()!=None:raise Exception(('early exit',s.proc.returncode,s.log.read_text()[-800:]))
        if val:=f(): return val
        sleep(delay)
    raise Exception(('timeout',*[s.diag(i) for i in range(len(s.ts))]))
 def ready(s,i,th=7):
    m=s.meta(s.key(i));f=m.get('files',{})
    return m.get('threshold')==th and len(f)>=322 and f.get('aa.mjs',{}).get('state')=='judged' and all(v.get('state')!='pending' for v in f.values())
 def snap(s,i):
    return {r[:4]:r[4:] for r in s.sql('select path,qualified_name,occurrence,measure,outcome,value,threshold,blob from states s left join checks c on s.check_id=c.id where worktree_id=?',s.ids[i])}
 def hist(s,i):return s.sql('select measure,kind,count(*) from transitions where worktree_id=? group by 1,2',s.ids[i])
 def hook(s,start=False,i=0,edit=False):
    a=dict(cwd=str(s.ts[i]),session_id='review'+str(i),hook_event_name='SessionStart' if start else 'PostToolBatch')
    if start:a['source']='startup'
    else:a['tool_calls']=[dict(tool_name='Edit' if edit else 'Read',tool_use_id=str(time.monotonic_ns()),tool_input={'file_path':str(s.ts[i]/'target.mjs')})]
    if s.v=='stable':return s.run(i,'node','--disable-warning=ExperimentalWarning',T/'stable/dist/post-tool-batch.mjs',data=json.dumps(a)).replace('\\n','\n')
    return s.cmd(i,'hook','claude-code','session-start' if start else 'post-tool-batch',data=json.dumps(a)).replace('\\n','\n')
@contextlib.contextmanager
def rig(*args):
 with tempfile.TemporaryDirectory(dir=T) as d:
    s=Rig(d,*args)
    try:yield s
    finally:s.stop()

def fixture(r,n):
    for t in r.ts:
        (t/'bb.mjs').write_text(''.join(content(j,0,'bulk'+str(j)) for j in range(n)))
        (t/'zz.test.mjs').write_text("import test from 'node:test';import {hit} from './aa.mjs';import {bulk0} from './bb.mjs';test('old',()=>{if(hit()!==42||bulk0()!==0) throw Error()});\n")
swap="import test from 'node:test';import {miss} from './aa.mjs';import {bulk1} from './bb.mjs';import {fn0} from './m000.mjs';test('new',()=>{if(miss()!==41||bulk1()!==1||fn0()!==0) throw Error()});\n"
def sample(r,i):
    w=r.ids[i]
    return r.sql("""select exists(select 1 from meta where key=?),
      (select count(*) from states where worktree_id=? and measure!='complexity' and outcome in ('pass','fail')),
      (select count(*) from states where worktree_id=? and measure!='complexity' and outcome in ('unknown','pending')),
      (select count(*) from states where worktree_id=? and measure!='complexity' and outcome in ('pass','fail')),
      (select count(*) from states s join checks c on s.check_id=c.id where worktree_id=? and path='m000.mjs' and measure!='complexity' and outcome='unknown')""",r.key(i),w,w,w+' recount',w)[0]
def gate(r,i,late):
    w=r.ids[i]+(' recount' if late else '')
    predicate="outcome in ('pass','fail')" if late else "outcome in ('unknown','pending')"
    r.wait(lambda:r.sql("select 1 from states where worktree_id=? and measure='uncovered' and "+predicate+" limit 1",w) or r.meta(r.key(i)),20,.001)
def plant(r,i):
    with contextlib.closing(sqlite3.connect(r.store/'code.sqlite')) as db:
        # Plant one stuck unknown after the restarted daemon stops, before reading its state.
        changed=db.execute("""update states set outcome='unknown' where worktree_id=? and measure='uncovered' and outcome='pass'
                   and check_id in (select id from checks where path='m000.mjs' and qualified_name='fn0')""",(r.ids[i],)).rowcount
        print('PLANTED',changed)
        assert changed==1
        db.commit()
def expected(r,i):
    m=r.meta(r.key(i));f=m.get('files',{})
    return len(f)>=323 and all(f.get(p,{}).get('state')=='judged' for p in ['aa.mjs','bb.mjs','m000.mjs']) and all(k.get('state')!='pending' for k in f.values())
def compare(real,fresh):
    diff=collections.Counter();egs={}
    for k in real.keys() | fresh.keys():
        a,b=real.get(k),fresh.get(k)
        if a==b:continue
        row='known'
        if k[3]!='complexity' and all(v is None or v[0]=='unknown' for v in (a,b)):row='gap'
        diff[row]+=1;egs.setdefault(row,(k,a,b))
    return dict(diff),egs
def cuts(v,seed,mutant=False):
    rng=random.Random(13190000+seed); i=1; kind='cancel' if seed%3==2 else 'retire'; late=bool((seed//3)%2)
    per=rng.randint(12,21); n=rng.randrange(1050,1751); lag=rng.randrange(0,6000 if late else 18000)
    with rig(v,per,2) as r:
        fixture(r,n); t=r.ts[i]; w=r.ids[i];test=t/'zz.test.mjs'
        r.start(); r.wait(lambda:r.ready(0),25,.05)
        donor=r.snap(0)
        assert donor['aa.mjs','miss',0,'uncovered'][0]=='fail' and donor['bb.mjs','bulk0',0,'uncovered'][0]=='pass'
        r.cmd(i,'daemon','.')
        gate(r,i,late); sleep(lag/1000000)
        if kind=='cancel':
            # Withdrawing the registration analysis generation on hold cancels outstanding writes.
            # Save the snapshot while held and replace the test before release.
            marker=r.home/'held'; newtest=r.home/'new';newtest.write_text(swap)
            with r.log.open('a') as log:
                h=sp.Popen([*sq[v],'hold','--','python3','-c',"import pathlib,time;pathlib.Path('../held').touch();time.sleep(.35)"],cwd=t,env=r.env,stdout=log,stderr=log)
                try:
                    r.wait(marker.exists,6,.002); cut=sample(r,i);newtest.replace(test)
                finally:assert h.wait(10)==0
            # Let the replacement pass settle in this generation, then restart cold as well.
            r.wait(lambda:expected(r,i),18,.05); sleep(.12); live=r.snap(i);r.stop()
        else:
            notice=r.cmd(i,'stop'); print('RETIRED',seed,v,notice.splitlines()[0][:50]);cut=sample(r,i);r.stop();test.write_text(swap)
        if kind!='cancel' and seed%4==0:
            p=t/'m001.mjs';p.write_text(p.read_text().replace('return 1;',f'return {seed+300};'))
        if seed%7==0:config(t,9)
        r.start(i);r.wait(lambda:expected(r,i) and r.meta(r.key(i)).get('threshold')==(9 if seed%7==0 else 7),20,.04);sleep(.18)
        history=r.hist(i);r.stop()
        if mutant:plant(r,i)
        real=r.snap(i);neighbour=(donor==r.snap(0))
        print('NEIGHBOUR',v,seed,compare(r.snap(0),donor),r.hist(0),r.count(0),r.meta(r.key(0)).get('files',{}).get('bb.mjs',{}).get('state'))
        r.store.rename(r.home/'before');r.start(i);r.wait(lambda:expected(r,i),20,.04);sleep(.18);r.stop();fresh=r.snap(i)
        assert len(fresh)>3*(n+per*320)
        diff,egs=compare(real,fresh)
        if kind=='cancel':
            liveDiff,liveEgs=compare(live,fresh)
            # A later policy change intentionally alters thresholds on restart.
            if seed%7!=0 and liveDiff.get('known'):diff['live']=liveDiff['known'];egs['live']=liveEgs['known']
        for path,fn,state in [('aa.mjs','hit','fail'),('aa.mjs','miss','pass'),('m000.mjs','fn0','pass'),('m000.mjs','fn1','fail'),('bb.mjs','bulk0','fail'),('bb.mjs','bulk1','pass')]:
            assert fresh[path,fn,0,'uncovered'][0]==state,(path,fn,fresh[path,fn,0,'uncovered'])
        unknown=sum(u[0] in ('pending','unknown') and k[0] in ('aa.mjs','bb.mjs','m000.mjs') and k[3]!='complexity' for k,u in real.items())
        alert=not cut[0] and (cut[1]>0 or bool(history))
        bad=bool(diff.get('known') or diff.get('live') or unknown or alert or not neighbour)
        print('CUT',json.dumps(dict(v=v,seed=seed,kind=kind,late=late,lag=lag,cut=cut,states=len(real),diff=diff,history=history,neighbour=neighbour,unknown=unknown,plant=mutant,bad=bad)))
        if egs:print('DIFF',egs)
        if mutant:
            assert diff.get('known') and unknown and egs['known'][0][0]=='m000.mjs', 'plant escaped'
            return False
        return bad
if __name__=='__main__' and sys.argv[1]=='cuts':
    if int(sys.argv[2])==0:cuts('head',102,True)
    errs=0
    for seed in range(int(sys.argv[2]),int(sys.argv[3])):
        results={}
        for v in (['head','base'] if seed%2 else ['base','head']):
            try:results[v]=cuts(v,seed)
            except Exception:print('ERROR',v,seed);traceback.print_exc();errs+=1
        if results.get('head') and not results.get('base'):sys.exit(23)
    sys.exit(errs)

def readers(v,phase):
    n=4600
    with rig(v,68,3) as r:
        fixture(r,n);r.start();r.wait(lambda:r.ready(0),25,.06); donor=r.snap(0)
        wanted=sum(k[3]!='complexity' and a[0] in ('pass','fail') for k,a in donor.items()); assert wanted>=2*n
        i=1;w=r.ids[i];r.cmd(i,'daemon','.')
        r.wait(lambda:r.meta('pass:'+w),20,.001); registered=r.hook(True,i)
        assert 'registered' in registered,registered[:400]
        gate(r,i,phase!='early')
        if phase=='boundary':
            # The last reserved row becomes visible before the adoption transaction.
            q="select count(*) from states where worktree_id=? and measure!='complexity'"
            r.wait(lambda:r.sql(q,w+' recount')[0][0]>=wanted or r.meta(r.key(i)),10,.0001)
            sleep(.002);r.stop(True);cut=sample(r,i)
            print('BOUNDARY',v,cut,wanted)
        else:
            from concurrent.futures import ThreadPoolExecutor
            def look(op):
                before=bool(r.meta(r.key(i)))
                if op=='hook':text=r.hook(i=i)
                if op=='status':text=r.cmd(i,'status',ok=False)
                if op=='named':text=r.cmd(i,'code','aa.mjs','--json',ok=False)
                after=bool(r.meta(r.key(i)))
                print('READ',v,phase,op,before,after,repr(text[:1300]))
                if op=='hook':assert not re.search(r'\b(FAIL|PASS)\b',text)
                if op=='status':
                    assert 'Revision:' in text and 'Complexity:' in text
                    if not after:assert 'Coverage:' not in text
                if op=='named' and not after:
                    assert [f['coverage']['crap']['outcome'] for f in json.loads(text)['functions']]==['pending']*2
            with ThreadPoolExecutor(3) as pool:list(pool.map(look,['hook','status','named']))
            r.stop(True);cut=sample(r,i)
            print('OPEN',v,phase,cut,wanted)
        assert cut[0] or not cut[1]
        # A third worktree, same inputs, starts before the interrupted one returns.
        r.start(2);r.wait(lambda:r.ready(2),30,.04);sleep(.18)
        other=r.snap(2); at=r.cmd(2,'status',ok=False)
        print('TAKE',v,phase,len(other),compare(other,donor)[0],r.hist(2),repr(at[:900]))
        assert donor==other and not r.hist(2)
        r.stop()
        if phase=='boundary':
            (r.ts[1]/'zz.test.mjs').write_text(swap)
            # Two successive interruptions. Race a second start with the changed test.
            r.start(i);gate(r,i,True);sleep(.003);r.stop(True);print('SECOND',v,sample(r,i))
            config(r.ts[i],9)
        r.start(i)
        if phase=='boundary':r.wait(lambda:expected(r,i) and r.ready(i,9),35,.04)
        else:r.wait(lambda:r.ready(i),35,.04)
        sleep(.2);print('END',v,phase,sample(r,i),r.hist(i),repr(r.hook(i=i)[:500]))
        r.stop();real=r.snap(i);assert donor==r.snap(0) and donor==r.snap(2)
        if phase=='boundary':
            r.store.rename(r.home/'before');r.start(i);r.wait(lambda:expected(r,i) and r.ready(i,9),35,.04);sleep(.18);r.stop();fresh=r.snap(i)
        else:fresh=donor
        print('CHECK',v,phase,compare(real,fresh))
        assert real==fresh

def lost(v,mode):
    with rig(v,12,1) as r:
        if mode=='unknown':(r.ts[0]/'zz.test.mjs').write_text("import test from 'node:test';test('empty',()=>{});\n")
        r.start(); r.wait(lambda:r.meta(r.key(0)).get('files',{}).get('aa.mjs',{}).get('state')==('unknown' if mode=='unknown' else 'judged'),25,.05);sleep(.24);r.hook(True);r.stop()
        with contextlib.closing(sqlite3.connect(r.store/'code.sqlite')) as db:
            db.execute('delete from meta where key=?',(r.key(0),));db.commit()
        assert not r.meta(r.key(0))
        if mode=='waiting':
            test=r.ts[0]/'zz.test.mjs';test.write_text(test.read_text()+"await new Promise(r=>setTimeout(r,850));\n")
        old=r.snap(0);r.start();sleep(.16)
        at=now();ans=r.cmd(0,'status','--wait','5000',ok=False);elapsed=now()-at
        r.wait(lambda:r.meta(r.key(0)).get('files',{}).get('aa.mjs',{}).get('state')==('unknown' if mode=='unknown' else 'judged'),25,.05);sleep(.18)
        text=r.hook();r.stop();diff=compare(old,r.snap(0))
        print('LOST',v,mode,round(elapsed,2),diff,r.hist(0),repr(text[:400]),repr(ans[-900:]))
        assert not diff[0] and not r.hist(0) and not re.search(r'\b(FAIL|PASS)\b',text)
if __name__=='__main__' and sys.argv[1]=='readers':
    errs=0
    for f,modes in [(readers,['early','staged','boundary']),(lost,['unknown','known','waiting'])]:
        for mode in modes:
            for v in ['head','base']:
                try:print('BEGIN',mode,v);f(v,mode)
                except Exception:print('ERROR',v,mode);traceback.print_exc();errs+=1
    sys.exit(errs)

def takeover(v):
    with rig(v,48,3) as r:
        fixture(r,3200);r.start();r.wait(lambda:r.ready(0),25,.06); donor=r.snap(0)
        assert donor['aa.mjs','miss',0,'uncovered'][0]=='fail' and donor['bb.mjs','bulk0',0,'uncovered'][0]=='pass'
        r.cmd(1,'daemon','.');gate(r,1,False);before=sample(r,1)
        r.cmd(2,'daemon','.');after=sample(r,1);print('OVERLAP',v,before,after)
        seen=set();prev=0
        def check():
            nonlocal prev
            w=r.ids[2];row=r.sql("select exists(select 1 from meta where key=?),count(*) from states where worktree_id=? and measure!='complexity' and outcome in ('pass','fail')",r.key(2),w)
            if not row:return False
            summary,visible=row[0];seen.add((summary,visible)); assert summary or not visible,seen
            if not summary:prev+=1
            return summary
        r.wait(check,30,.003);r.wait(lambda:r.ready(1) and r.ready(2),30,.04);sleep(.18);r.stop()
        print('TAKEOVER',v,prev,sorted(seen),compare(r.snap(1),donor),compare(r.snap(2),donor),r.hist(1),r.hist(2))
        assert r.snap(1)==r.snap(2)==donor and not r.hist(1) and not r.hist(2)
if __name__=='__main__' and sys.argv[1]=='overlap':
    for v in ['base','head']:takeover(v)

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
bad=[]
def impact(v,old,delay):
 with rig(v,48,2) as r:
    r.start(); r.wait(lambda:r.ready(0),25,.05)
    i=1;w=r.ids[i];key=r.key(i);test=r.ts[i]/'zz.test.mjs';orig=test.read_text()
    r.cmd(i,'daemon','.')
    def seen():
        if v=='head':return r.sql("select 1 from states where worktree_id=? and measure!='complexity' limit 1",w) or r.meta(key).get('v')
        return r.sql("select 1 from states where worktree_id=? and measure!='complexity' limit 1",w+' recount') or r.meta(key).get('v')
    r.wait(lambda:r.meta('pass:'+w),20,.001)
    print('registration',r.hook(True,i))
    r.wait(seen,20,.001);sleep(.009);r.stop(True)
    print('cut',v,old,r.count(i),r.sql('select count(*) from states where worktree_id=?',w+' recount'),r.meta(key+':'),r.meta(key).get('v'),r.hist(i))
    assert not r.meta(key)
    assert not r.sql("select 1 from states where worktree_id=? and measure!='complexity' and outcome in ('pass','fail')",w)
    def show(label):
        print(label,v,old,delay,'on',r.v,'marker',r.meta(key+':'),'history',r.sql('select qualified_name,measure,kind,revision from transitions t join checks c on t.check_id=c.id where worktree_id=? order by t.id',w))
        print('aa',r.sql("select qualified_name,measure,outcome,value,threshold from states s join checks c on s.check_id=c.id where worktree_id=? and path='aa.mjs'",w))
    def read(label):
        show(label)
        for k in range(3):
            if k:sleep(.13)
            print('hook',label,k,r.hook(i=i))
        for args in [(),('--wait','4000','zz.test.mjs'),('--wait','4000')]:
            print('status',label,args,r.cmd(i,'status',*args,ok=False)[:1800])
        event=json.dumps(dict(cwd=str(r.ts[i]),session_id='review'+str(i),hook_event_name='Stop',stop_hook_active=False))
        if r.v=='stable':msg=r.run(i,'node','--disable-warning=ExperimentalWarning',T/'stable/dist/stop.mjs',data=event,ok=False)
        else:msg=r.cmd(i,'hook','claude-code','stop',data=event,ok=False)
        print('stop',label,msg)
        print('views',r.sql('select qualified_name,measure,told from views v join checks c on v.check_id=c.id where worktree_id=?',w))
    def judged(s):
        return r.sql("select 1 from states t join checks c on t.check_id=c.id where worktree_id=? and qualified_name='miss' and measure='uncovered' and outcome=?",w,s)
    def quiet():
        told=r.hist(i);print('QUIET' if not told else 'TOLD',v,old,delay,told)
        if told:bad.append((v,old,delay))
    swap="import test from 'node:test'; import {miss} from './aa.mjs'; test('two',()=>{if(miss()!==41)throw Error()});\n"
    test.write_text(swap)
    r.start(i,old or v)
    r.wait(lambda:r.ready(i) and judged('pass'),25,.06);sleep(.4)
    if delay:show('first')
    else:read('first')
    quiet()
    if old:
        r.stop();r.start(i,v);sleep(.7);r.wait(lambda:r.ready(i) and judged('pass'),25,.06)
        read('returned');quiet()
    test.write_text(orig)
    r.wait(lambda:r.ready(i) and judged('fail'),20,.05); sleep(.35)
    read('real')
    test.write_text(swap)
    r.wait(lambda:r.ready(i) and judged('pass'),20,.05); sleep(.35)
    read('repair')
if __name__=='__main__' and sys.argv[1]=='impact':
 errs=0
 for old,delay in [(None,False),('beta',False),('stable',False),('beta',True),('stable',True)]:
    for v in ['head','base']:
        try:print('BEGIN',v,old,delay);impact(v,old,delay)
        except Exception:traceback.print_exc(); errs+=1
 print('IMPACT errors',errs,'told',bad);sys.exit(errs+len(bad))
def A(v,seed):
 rng=random.Random(seed)
 with rig(v,rng.randint(12,21),3) as r:
    r.start(); sleep(.14); order=rng.sample([1,2],2)
    for i in order:r.cmd(i,'daemon','.')
    a,b,c=rng.sample(range(3),3); tb=r.ts[b];ta=r.ts[a]
    path=f'm{rng.randrange(320):03}.mjs';path2=f'm{rng.randrange(320):03}.mjs'
    phase=seed%5; branch=rng.randint(6,13);th=rng.choice([3,50,100]);wait=rng.random()
    r.cmd(a,'daemon','.')
    if phase>=1:r.wait(lambda:r.meta('pass:'+r.ids[a]),delay=.001)
    if phase==1 or phase==3:
        (ta/path).write_text(content(seed,branch,'only'));r.git(a,'commit','-qam','during')
    if phase>=2:
        key=r.key(b); wid=r.ids[b]+(' recount' if v=='base' else '')
        r.wait(lambda:r.sql("select 1 from states where worktree_id=? and measure!='complexity' limit 1",wid) or r.meta(key),delay=.001)
    if seed>=29:r.wait(lambda:r.meta(r.key(a)),delay=.001)
    sleep(wait*(.035 if phase else .075));r.stop(True)
    cuts=[(bool(r.meta('pass:'+w)),bool(r.meta('coverage:'+w)),bool(r.meta('coverage:'+w+':'))) for w in r.ids]
    print('cut',v,seed,phase,cuts,r.sql("select measure,outcome,count(*) from states where worktree_id like '% recount' group by 1,2"))
    if phase not in [1,3]:
        (ta/path).write_text(content(seed,branch,'only'));r.git(a,'commit','-qam','postcut')
    config(tb,th);(tb/'target.mjs').write_text(content(seed,branch))
    if seed%2:r.git(b,'commit','-qam','threshold')
    thresholds=[th if i==b else 7 for i in range(3)]
    def launch(initial):
        order=rng.sample(range(3),3); r.start(order[0]);sleep(.14)
        for i in order[1:]:r.cmd(i,'daemon','.')
        if initial:
            r.cmd(b,'start');sleep(.03+wait*.06)
            (ta/'target.mjs').write_text(content(seed+1,rng.randint(0,7)))
            if phase==4:(ta/path2).write_text(content(seed+1,0,'after'))
            if seed%3==0:r.git(a,'commit','-qam','second')
        def rest():
            for i,t in enumerate(r.ts):
                if not r.ready(i,thresholds[i]):return False
                for fname in ['target.mjs',path]+([path2] if phase==4 else []):
                    data=(t/fname).read_bytes();blob=hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()
                    if not r.sql('select 1 from files where worktree_id=? and path=? and blob=?',r.ids[i],fname,blob):return False
            return True
        r.wait(rest,15,.07);sleep(.35)
        assert rest()
        for i in range(3):
            assert not r.meta(r.key(i)+':')
        print('rest',v,seed,initial,[(i,r.hist(i)) for i in range(3)],'reserved',r.sql("select count(*) from states where worktree_id like '% recount'"))
        r.stop();return [r.snap(i) for i in range(3)]
    real=launch(True);r.store.rename(r.home/'before');fresh=launch(False)
    diff=collections.Counter(); examples={}; totals=collections.Counter()
    for i,(l,n) in enumerate(zip(real,fresh)):
        assert len(l)>320*12 and len(n)>320*12
        totals.update((k[3],val[0]) for k,val in l.items())
        for k in l.keys()|n.keys():
            x,y=l.get(k),n.get(k)
            if x==y:continue
            kind='other'
            if k[3]!='complexity' and i==a and k[0] in [path,path2,'target.mjs'] and all(z is None or z[0]=='unknown' for z in [x,y]):
                kind='unknown-'+('extra' if y is None else 'missing' if x is None else 'blob')
            diff[kind]+=1;examples.setdefault(kind,(i,k,x,y))
    print('A',v,seed,json.dumps([sum(map(len,real)),sum(map(len,fresh)),diff,sorted(totals.items())]),examples)
    return diff['other']
if __name__=='__main__' and sys.argv[1]=='A':
 errs=0
 for j in [21,22,23,24,25,29,34]:
    for v in (['head','base'] if j%2==0 else ['base','head']):
        try:errs+=bool(A(v,j))
        except Exception:traceback.print_exc();errs+=1
    if j==1 and errs:break
 print('A errors',errs);sys.exit(errs)

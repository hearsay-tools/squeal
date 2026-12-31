"""Item 6: a store of beta.262 or stable is taken over in open work, and goes back. Item 7: cost."""
from w import *
from after_util import *
import traceback, random
N=200
def files():
    f={f'src/m{i}.mjs':'export const v=1;\n' for i in range(N)}
    f.update({f'test/t{i}.test.mjs':T+f"import {{v}} from '../src/m{i}.mjs'; it('t{i}',()=>{{expect(v).toBe(1)}});\n" for i in range(N)})
    return f
CONF=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False))
def allpass(bad=()): return {f'test/t{i}.test.mjs':('fail' if i in bad else 'pass') for i in range(N)}
def nruns(s): return s.q('select count(*),coalesce(sum(json_array_length(test_files)),0) from runs')[0]
def wrong(s,bad):
    st=s.store(); return [p for p,v in st.items() if v=='pass' and p in {f'test/t{i}.test.mjs' for i in bad}],[p for p,v in st.items() if v=='fail' and p not in {f'test/t{i}.test.mjs' for i in bad}]
def watch(s,bad,limit=90):
    """Until all is right; any wrong pass seen after 2 s of the daemon is told."""
    t=time.monotonic(); seen=set()
    while time.monotonic()-t<limit:
        w=wrong(s,bad)
        if (w[0] or w[1]) : seen.add((round(time.monotonic()-t),tuple(w[0]),tuple(w[1])))
        if s.store()==allpass(bad): return round(time.monotonic()-t,1),sorted(seen)
        time.sleep(.25)
    return None,sorted(seen)
def take(writer,end):
    s=World(f'take-{writer}-{end}',files(),CONF,label=writer)
    try:
        s.start(); log('TAKE',writer,end,'seed',watch(s,()),nruns(s)); time.sleep(1.5); s.sq('stop')
        before=nruns(s); s.use('head'); s.start(); log('TAKE',writer,end,'quiet takeover',watch(s,()),'runs',before,'->',nruns(s)); time.sleep(6); r=nruns(s)
        log('TAKE',writer,end,'6 s later',r); 
        if writer=='base': check(r==before,'takeover from beta.262 runs nothing',before,r)
        s.sq('stop'); s.use(writer); s.start(); log('TAKE',writer,end,'back',watch(s,()),nruns(s)); time.sleep(2)
        # Open work: three are broken, the daemon ends while they run.
        for i in (3,4,5): s.put(f'src/m{i}.mjs','export const v=2;\n')
        for i in range(20,60): s.put(f'src/m{i}.mjs',f'export const v=1; //x\n')
        time.sleep(random.choice([.3,.8,1.5]))
        if end=='kill': kill(s)
        else: s.sq('stop')
        for i in (6,): s.put(f'src/m{i}.mjs','export const v=2;\n')
        bad=(3,4,5,6); s.use('head'); b=nruns(s); s.start(); w=watch(s,bad); log('TAKE',writer,end,'open work taken over',w,b,'->',nruns(s)); check(w[0] is not None,f'{writer} {end} right after takeover'); 
        log('STATUS',s.sq('status')[1][:500].replace('\n',' / ')); log('FAILURES',s.sq('failures')[1][:500].replace('\n',' / '))
        s.put('src/m3.mjs','export const v=1;\n'); s.put('src/m7.mjs','export const v=2;\n'); time.sleep(.6); s.sq('stop')
        bad=(4,5,6,7); s.use(writer); s.start(); w=watch(s,bad); log('TAKE',writer,end,'back in open work',w,nruns(s)); check(w[0] is not None,f'{writer} {end} right after the way back')
    except Exception: traceback.print_exc(); bad_.append(1)
    finally: s.sq('stop')
bad_=[]
def total(s):
    out={}
    for (n,) in s.q("select name from sqlite_master where type='table' and name not like 'sqlite_%'"):
        try: out[n]=s.q(f'select count(*) from "{n}"')[0][0]
        except Exception: pass
    return out
def cost(label):
    s=World('cost',files(),CONF,label=label)
    try:
        s.start(); log('COST',label,'seed',watch(s,())); time.sleep(3); a,ta,t=nruns(s),total(s),time.time()
        for n in range(10):
            s.put(f'src/m{n*7}.mjs',f'export const v=1; // {n}\n'); time.sleep(3)
        for n in range(3): s.put(f'test/n{n}.test.mjs',T+"it('n',()=>{});\n"); time.sleep(4)
        time.sleep(8); b,tb=nruns(s),total(s)
        log('COST',label,'runs, files',(b[0]-a[0],b[1]-a[1]),'looks',len(s.looks(t)),'rows',{k:tb[k]-ta.get(k,0) for k in tb if tb[k]!=ta.get(k,0)},'current',len([v for v in s.store().values() if v=='pass']))
    finally: s.sq('stop')
for l in ('head','base','head','base'):
    World_b=Path(os.environ['RUNNER_TEMP'])/f'w-cost-{l}'
    cost(l); World_b.rename(World_b.with_name(World_b.name+f'-{time.time_ns()}'))
for w_ in ('base','stable'):
    for e in ('kill','stop'): take(w_,e)
if bad_: bad.append('exception')
end()

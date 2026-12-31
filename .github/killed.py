"""start directly after a SIGKILL of the last daemon: writer stable/base, starter head/base."""
from w import *
from after_util import kill
import concurrent.futures as cf, traceback
F={f'src/m{i}.mjs':'export const v=1;\n' for i in range(4)}
F.update({f'test/t{i}.test.mjs':T+f"import {{v}} from '../src/m{i}.mjs'; it('t{i}',()=>{{expect(v).toBe(1)}});\n" for i in range(4)})
P=[f'test/t{i}.test.mjs' for i in range(4)]
def alive(s):
    n=0
    for d in Path('/proc').iterdir():
        if d.name.isdigit():
            try:
                if b'HOME='+str(s.home).encode()+b'\0' in (d/'environ').read_bytes(): n+=1
            except OSError: pass
    return n
def one(j):
    writer,starter,gone=j; first=0; second=0; out=[]
    s=World(f'k-{writer}-{starter}-{gone}',F,dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False)),label=writer)
    try:
        for n in range(12):
            v=n%2+1; other=2-n%2
            s.use(writer); s.start(); want={p:'pass' for p in P}
            s.put('src/m0.mjs','export const v=1;\n'); s.put('src/m1.mjs',f'export const v=1; //{n}\n')
            if s.until(want,40) is None: out.append('no seed'); continue
            s.put('src/m2.mjs',f'export const v=1; //{n}\n'); time.sleep(.25); kill(s)
            s.put('src/m0.mjs','export const v=2;\n')
            if gone:
                while alive(s): time.sleep(.01)
            s.use(starter); left=alive(s); a=s.sq('start'); st=s.sq('status')[1][:260].replace('\n',' / '); nm=s.named(P[0])
            b=None
            if a[0]: first+=1; b=s.sq('start'); second+=b[0]!=0
            w=s.until({P[0]:'fail',P[1]:'pass',P[2]:'pass',P[3]:'pass'},40)
            check(w is not None,f'{writer}->{starter} gone={gone} right in the end',n,a[:3],b)
            check(nm[0]!=0,f'{writer}->{starter} gone={gone} no old pass named',nm)
            log('K',writer,starter,gone,n,'left',left,'code',a[0],(a[2] or '')[-160:].strip() if a[0] else '','again',b and b[0],'right after',w,'| plain',st)
            s.sq('stop')
        log('SUM',writer,'->',starter,'gone',gone,'first start failed',first,'second failed',second,'of 12',out)
    except Exception: traceback.print_exc(); bad.append('exception')
    finally: s.sq('stop')
with cf.ThreadPoolExecutor(4) as p: list(p.map(one,[(w,h,g) for g in (False,True) for w in ('stable','base') for h in ('head','base')]))
end()

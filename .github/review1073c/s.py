"""Cell S: "run cancelled: squeal stop". A link comes HERE at a part above the missed name while the guest runs, as in parentlink/held.
No own temporary import, so base can accept too. After the answer: how long it stays (4 s, 12 s), then one edit. usage: s.py <rounds> <side,..> <form,..>"""
import sys;sys.path.insert(0,'/probe')
from b import *
def one(arg):
    n,side,form,v=arg;f=Fx(side,f'/fx/{v}','s');rec=dict(cell=f'S/{form}',side=side,sha=f.sha,round=n,vitest=v)
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],testTimeout:60000}};\n")
        rel=names(form,1)
        def t(k,target):
            tests(f,'look',k,target);p=f.root/'a.test.mjs';s=p.read_text();i=s.index("test('own temp");j=s.index("test('missed name'");p.write_text(s[:i]+s[j:])
        t(0,"join(process.cwd(),'none/x.mjs')");(f.gate/'open-0').touch();f.commit();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        quiet(f,FILES);n0=len(f.ran());t(1,f"join(process.cwd(),{json.dumps(rel)})");by=time.monotonic()+30
        while not [r for r in f.ran()[n0:] if r['phase']=='waits']:
            if time.monotonic()>by: raise RuntimeError('not held')
            time.sleep(.01)
        random.seed(f'{n}{side}');time.sleep(random.uniform(0,.5));r=sh(['bash','-c',make(form,rel,f.root)]);assert r['code']==0,r
        time.sleep(random.uniform(0,.3));(f.gate/'open-1').touch()
        T=[];t0=time.monotonic()
        def look(tag):
            got,p=quiet(f,FILES);T.append([tag,round(time.monotonic()-t0,1),{x:[got[x]['verdict'],str(got[x]['reason'])[:60]] for x in FILES},len([r for r in f.ran()[n0:] if r['phase']=='ran'])]);return any('squeal stop' in str(got[x]['reason']) for x in FILES)
        rec['stop']=look('first')
        if rec['stop']:
            time.sleep(4);rec['stop4s']=look('4 s');time.sleep(8);rec['stop12s']=look('12 s')
            f.write('lib/load.mjs',(f.root/'lib/load.mjs').read_text()+'// edit\n');rec['stopAfterEdit']=look('after an edit')
            rec['log']=''.join(x.read_text() for x in (f.root/'.git/squeal/logs').glob('daemon*'))[-3000:];rec['runs']=f.db('select id,started_at,ended_at,end_state from runs order by started_at')
        rec['T']=T
    except Exception as e: rec['error']=repr(e)[:1500]
    finally:
        (f.gate/'open-1').touch();f.stop();f.clean()
    return rec
if __name__=='__main__':
    T=collections.defaultdict(list)
    pathlib.Path('/gates/one.mjs').write_text('export default 1')
    with ThreadPoolExecutor(int(os.environ.get('PAR','8'))) as ex:
        for r in ex.map(one,[(n,s,x,os.environ.get('VITEST_V','4.1.10')) for n in range(1,int(sys.argv[1])+1) for x in sys.argv[3].split(',') for s in sys.argv[2].split(',')]): out('S',[r]);T[r['cell'],r['side']].append(r)
    for k,rs in sorted(T.items()):
        ok=[r for r in rs if 'error' not in r];s=[r for r in ok if r['stop']]
        print(*k,f'n={len(ok)} stop={len(s)} after4s={sum(r["stop4s"] for r in s)} after12s={sum(r["stop12s"] for r in s)} afterEdit={sum(r["stopAfterEdit"] for r in s)}',[r['error'][:200] for r in rs if 'error' in r][:1])
        for r in s[:1]: print('  ',r['T'],r['runs'],r['log'][-900:])

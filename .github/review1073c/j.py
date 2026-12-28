"""Jest: a caught missing require whose file comes later. One factor at a time from the failing form. usage: j.py <rounds>"""
import sys;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
BASE=dict(side='base',where='guest',form='computed',at='loader',parent='absent',ignored=0)
VAR=[{},dict(where='here'),dict(form='literal',at='test'),dict(at='test'),dict(parent='there'),dict(ignored=1),dict(side='head'),dict(side='stable'),dict(side='stable',where='here'),
     dict(where='here',form='literal',at='test'),dict(where='here',at='test'),dict(where='here',parent='there'),dict(where='here',ignored=1),dict(where='here',side='head'),dict(form='literal',at='test',parent='there'),dict(where='here',form='literal',at='test',side='stable')]
def one(arg):
    n,var=arg;c=dict(BASE,**var);rec=dict(cell='J',changed=var,round=n,**c)
    f=Fx(c['side'],'/fx/jest','j',dict(vitest=dict(exclude=['**/*']),jest=[dict(name='j',config='jest.config.cjs')]),pool=c['where']=='guest');T='miss.test.cjs'
    try:
        (f.root/'lib/load.mjs').unlink();f.write('lib/load.cjs','module.exports={load:p=>require(p)};\n')
        f.write('jest.config.cjs',"module.exports={testMatch:['**/*.test.cjs'],testEnvironment:'node'};\n")
        if c['ignored']: f.write('.gitignore','node_modules\ngen/x.cjs\n')
        if c['parent']=='there': f.write('gen/keep.txt','here before\n')
        ask={'computed':"join(__dirname,'gen/x.cjs')",'literal':"'./gen/x.cjs'"}[c['form']]
        f.write(T,"const {appendFileSync}=require('node:fs');const {userInfo}=require('node:os');const {join}=require('node:path');const {load}=require('./lib/load.cjs');\n"+say(f,T)
          +f"test('miss',()=>{{let got=0;try{{got={'load' if c['at']=='loader' else 'require'}({ask}).default}}catch{{}}say('ran',{{got}});expect(got).toBe(0)}});\n")
        f.commit();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        got,p=quiet(f,[T]);rec['first']=got[T];n0=len(f.ran())
        time.sleep(1);f.write('gen/x.cjs','module.exports={default:1}')
        time.sleep(3);got,p=quiet(f,[T]);rec['after']=got[T];new=f.ran()[n0:]
        rec['ranFirst']=[(r['user'],r['got']) for r in f.ran()[:n0]];rec['newRuns']=[(r['user'],r['got']) for r in new]
        r=sh(['node_modules/.bin/jest','-c','jest.config.cjs',T],f.root,dict(f.env,PROBE_PLAIN='1'),60);rec['plain']={0:'pass',1:'fail'}[r['code']]
        rec['version']=f.sq('--version')['out'].strip()
        # does any other edit bring the right answer?
        f.write('lib/load.cjs','module.exports={load:p=>require(p)};// edited\n');got,p=quiet(f,[T]);rec['afterLoaderEdit']=got[T]
    except Exception as e: rec['error']=repr(e)[:1500]
    finally: f.stop();f.clean()
    return rec
if __name__=='__main__':
    with ThreadPoolExecutor(8) as ex:
        for r in ex.map(one,[(n,v) for n in range(int(sys.argv[1])) for v in VAR]):
            out('J',[r]);k={x:r[x] for x in('side','where','form','at','parent','ignored')}
            print(list(k.values()),'ERROR '+r['error'][:500] if 'error' in r else ('RERUNS' if r['newRuns'] else 'KEEPS '),'first',r['first']['verdict'],'then',r['after']['verdict'],'plain',r['plain'],'ran',r['ranFirst'],r['newRuns'],'edit->',r['afterLoaderEdit']['verdict'],flush=True)

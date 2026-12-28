"""A dead link stands at the name before the run; no own temporary import unless asked. Does base settle where head does not? usage: dl.py"""
import sys;sys.path.insert(0,'/probe')
from b import *
def one(arg):
    side,where,temp,form,n=arg;f=Fx(side,'/fx/4.1.10','dl',pool=where=='guest');rec=dict(cell=f'DL/{form}/{where}/temp{temp}',side=side,round=n)
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs']}};\n");f.write('g/keep.txt','x\n')
        tests(f,'look',1,"join(process.cwd(),'g/x.mjs')");(f.gate/'open-1').touch()
        if not temp:
            p=f.root/'a.test.mjs';s=p.read_text();i=s.index("test('own temp");j=s.index("test('missed name'");p.write_text(s[:i]+s[j:])
        if form=='deadlink': (f.root/'g/x.mjs').symlink_to('/nowhere/x.mjs')
        f.commit();s=f.sq('start');assert s['code']==0,s
        got,p=quiet(f,FILES);rec['answers']=[got];rec['runs']=[len([r for r in f.ran() if r['phase']=='ran' and r['file']==FILES[0]])]
        # one more edit: does it settle now that the names are known?
        f.write('lib/load.mjs',(f.root/'lib/load.mjs').read_text()+'// again\n');got,p=quiet(f,FILES);rec['answers'].append(got);rec['runs'].append(len([r for r in f.ran() if r['phase']=='ran' and r['file']==FILES[0]]));rec['plain']=plain(f,FILES)
    except Exception as e: rec['error']=repr(e)[:1500]
    finally: f.stop();f.clean()
    return rec
with ThreadPoolExecutor(6) as ex:
    for r in ex.map(one,[(s,w,t,k,1) for k in('deadlink','nothing') for w in('guest','here') for t in(0,1) for s in('base','head','stable')]):
        out('DL',[r]);print(r['cell'],r['side'],r.get('error','')[:300] or ([(a[FILES[0]]['verdict'],(a[FILES[0]]['reason'] or '')[:95]) for a in r['answers']],'runs a',r['runs'],'plain',r['plain'][FILES[0]]),flush=True)

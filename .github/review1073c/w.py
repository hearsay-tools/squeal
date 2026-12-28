"""Cell W: a pass meets another worktree, a restart, or the other way of running. usage: w.py <rounds> <side> <cell,..|all>
second/<form>/<when>  the pass of the first worktree meets a second one that has the name before its start, or gets it after (`late`)
l2r|r2l/<form>        the pass was made here / on the guest; daemon stopped, name made, pool added / removed, daemon started"""
import sys;sys.path.insert(0,'/probe')
from b import *
FORMS=['nothing','file','ignored','inignored','deadlink','case','parentlink']
CELLS=[f'second/{x}/{w}' for x in FORMS for w in('before','late') if (x,w)!=('nothing','late')]+[f'{d}/{x}' for d in('l2r','r2l') for x in FORMS]
def one(arg):
    side,spec,n,v=arg;kind,form,*when=spec.split('/');f=Fx(side,f'/fx/{v}','w');rec=dict(cell=spec,side=side,sha=f.sha,vitest=v,round=n)
    w2=None
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],testTimeout:60000}};\n")
        f.write('.gitignore','node_modules\nig[0-9]*/\nigd/\n');f.write('igd/other.txt','ignored\n')
        rel=names('file' if form=='nothing' else form,n);tests(f,'look',n,f"join(process.cwd(),{json.dumps(rel)})");(f.gate/f'open-{n}').touch();f.commit()
        pools=f.home/'.config/squeal/pools.json';kept=pools.read_text()
        if kind=='l2r': pools.unlink()
        def go(root):
            r=sh([*f.cmd,'start'],root,f.env)
            if r['code']!=0: raise RuntimeError(r)
        def users(root): return dict(collections.Counter(r['user'] for r in f.ran() if r['phase']=='ran' and r['file']==FILES[0]))
        go(f.root);got,p=quiet(f,FILES);rec['first']=got;rec['ranFirst']=users(f.root);rec['plainFirst']=plain(f,FILES)
        root=f.root
        if kind=='second':
            w2=f.base/'second';f.git('worktree','add','-q',str(w2),'-b','second')
            r=sh(['cp','-a',f.root/'node_modules',w2/'node_modules']);assert r['code']==0,r
            (w2/'igd').mkdir();(w2/'igd/other.txt').write_text('ignored\n');root=w2
        else:
            f.stop()
            if kind=='l2r': pools.write_text(kept)
            else: pools.unlink()
        def put():
            if form!='nothing':
                r=sh(['bash','-c',make(form,rel,root)]);assert r['code']==0,r
        first=f.root
        if when!=['late']: put()
        before=users(root);go(root);f.root=root
        got,p=quiet(f,FILES)
        if when==['late']: rec['beforeLate']=got;rec['ranBeforeLate']=users(root);put();got,p=quiet(f,FILES)
        after=users(root);rec['squeal']=got;rec['remote']=p.get('remote');rec['newRuns']={k:after[k]-before.get(k,0) for k in after if k!='plain' and after[k]-before.get(k,0)}
        rec['plain']=plain(f,FILES);rec['final']=look(root,rel)
        wrong=lambda s:[x for x in FILES if s[x]['state']=='current' and s[x]['verdict']!=rec['plain'][x]]
        if wrong(got): time.sleep(3);got,p=quiet(f,FILES);rec['squeal3s']=got
        rec['wrongPass']=[x for x in wrong(got) if got[x]['verdict']=='pass'];rec['wrongFail']=[x for x in wrong(got) if got[x]['verdict']!='pass'];rec['none']=[x for x in FILES if got[x]['state']!='current'];rec['why']=[got[x]['reason'] for x in rec['none']];rec['naiveWouldBeWrong']=rec['first'][FILES[0]]['verdict']=='pass' and rec['plain'][FILES[0]]=='fail'
        if kind=='second': f.stop();f.root=first
    except Exception as e: rec['error']=repr(e)[:3000]
    finally: f.stop();f.clean()
    return rec
if __name__=='__main__':
    rounds,side,spec=int(sys.argv[1]),sys.argv[2],sys.argv[3];v=os.environ.get('VITEST_V','4.1.10');todo=CELLS if spec=='all' else spec.split(',')
    if 'PART' in os.environ:
        i,k=map(int,os.environ['PART'].split('/'));todo=todo[i::k]
    with ThreadPoolExecutor(int(os.environ.get('PAR','6'))) as ex:
        for r in ex.map(one,[(side,c,n,v) for c in todo for n in range(1,rounds+1)]):
            out(f'W-{side}-{v}',[r])
            print(r['cell'],side,r['round'],'ERROR '+r['error'][:700] if 'error' in r else dict(first=r['first'][FILES[0]]['verdict'],ran=r['ranFirst'],then=r['squeal'][FILES[0]]['verdict'],plain=r['plain'][FILES[0]],newRuns=r['newRuns'],wrongPass=r['wrongPass'],wrongFail=r['wrongFail'],none=r['none'],final=r['final']),flush=True)

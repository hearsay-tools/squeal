"""Cell B. usage: b.py <rounds> <side> <cell[,cell]|all>      a cell is form/moment/who/order
One Fx (one daemon) for each cell; every round uses a missed name that no run named before.
order  look: the test looks, then waits at the gate.  wait: it waits, then looks.
       both: it looks, waits, looks again, and passes only if the SECOND look finds the name (found = pass).
moment pre: before the edit that starts the run (so before the sync).  held: while the guest's test waits at the gate.
       blip: held, and taken away again before the gate opens.  end: gate opened, then 0..400 ms.
       later: after the pass is stored.  race: 0..600 ms after the edit, whatever the run does.  two: later in two steps, the folder first.  restart: daemon stopped, change, daemon started.
inempty: the name's folder is there, empty, made just before the edit.  future: the same, and that folder and the root have times in 2035.
who    here: this worktree.  guest: the synced tree, as the second user."""
import sys,random;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
FILES=['a.test.mjs','b.test.mjs']
HERE=[f'{f}/{m}/here/{o}' for f in ('file','top','emptydir','dirname','deadlink','link','parentlink','ignored','inignored','shadow','case','moved') for m,o in (('held','look'),('end','look'),('later','look'),('restart','look'))]
HERE+=['file/two/here/look','ignored/two/here/look','inignored/two/here/look','file/blip/here/look','top/blip/here/look','file/pre/here/look','ignored/pre/here/look','inignored/pre/here/look','tracked/held/here/look','tracked/end/here/look','tracked/later/here/look','tracked/restart/here/look','file/held/here/wait','ignored/held/here/wait']
HERE+=[f'{f}/race/here/look' for f in('file','top','ignored','inignored','moved','shadow')]+[f'{f}/{m}/here/look' for f in('inempty','future') for m in('held','end','later')]
GUEST=[f'{f}/{m}/guest/{o}' for f in ('file','top','ignored','inignored','deadlink') for m,o in (('held','look'),('held','wait'),('blip','both'),('held','both'),('end','look'))]
CELLS=HERE+GUEST

def names(form,n):
    """The name that the test asks for, the part to make and what to remove again."""
    top={'top':f'x{n}.mjs','ignored':f'ig{n}/deep/x.mjs','inignored':f'igd/x{n}.mjs','tracked':f'src/x{n}.mjs','inempty':f'em{n}/x.mjs','future':f'em{n}/x.mjs'}.get(form,f'g{n}/deep/x.mjs')
    return top
def make(form,rel,root,step=0):
    """A shell script, so that the same change is made here and by the guest. $R is the root."""
    d=os.path.dirname(rel) or '.';first=rel.split('/')[0];b='export default 1'
    q=f'cd "{root}" && '
    if form in('file','top','ignored','inignored','tracked','shadow','inempty','future'):
        if step==1: return q+f'mkdir -p "{d}"'
        return q+f'mkdir -p "{d}" && printf "%s" "{b}" > "{rel}"'
    if form=='emptydir': return q+f'mkdir -p "{d}"'
    if form=='dirname': return q+f'mkdir -p "{rel}"'
    if form=='deadlink': return q+f'mkdir -p "{d}" && ln -s /nowhere/x.mjs "{rel}"'
    if form=='link': return q+f'mkdir -p "{d}" && ln -s /gates/one.mjs "{rel}"'
    if form=='parentlink': return f'mkdir -p "/gates/out-$$/deep" && printf "%s" "{b}" > "/gates/out-$$/deep/x.mjs" && '+q+f'ln -s "/gates/out-$$" "{first}"'
    if form=='case': return q+f'mkdir -p "{first.upper()}/deep" && printf "%s" "{b}" > "{first.upper()}/deep/x.mjs"'
    if form=='moved': return f'S=$(mktemp -d "{root}/.git/probe-XXXXXX") && mkdir -p "$S/{d}" && printf "%s" "{b}" > "$S/{rel}" && '+q+f'mv "$S/{first}" "{first}"'
    raise ValueError(form)
def unmake(form,rel,root):
    first=rel.split('/')[0]
    keep={'inignored':rel,'tracked':rel,'top':rel}.get(form,first.upper() if form=='case' else first)
    return f'cd "{root}" && rm -rf -- "./{keep}"'

def look(root,rel):
    p=root/rel
    return 'link' if p.is_symlink() else 'dir' if p.is_dir() else ('file:'+p.read_text()[:20]) if p.is_file() else 'above is '+('there' if p.parent.exists() else 'missing')

def tests(f,order,n,target):
    f.write('a.test.mjs',"import {test,expect} from 'vitest';import {existsSync,mkdtempSync,writeFileSync,rmSync,appendFileSync} from 'node:fs';import {tmpdir,userInfo} from 'node:os';import {join} from 'node:path';import {load} from './lib/load.mjs';\n"
     +say(f,FILES[0])+f"const round={n},gate={json.dumps(str(f.gate))},name={target};\n"
     "const get=async(q)=>{try{return (await load(name,q)).default}catch{return 0}};\n"
     "const hold=async()=>{say('waits',{round});if(!process.env.PROBE_PLAIN){const by=Date.now()+45000;while(!existsSync(`${gate}/open-${round}`)){if(Date.now()>by)throw new Error('gate never opened');await new Promise(r=>setTimeout(r,10))}}};\n"
     "test('own temporary import',async()=>{const d=mkdtempSync(join(tmpdir(),'rev-'));const m=join(d,'m.mjs');writeFileSync(m,'export default 7');let got;try{got=(await load(m)).default}finally{rmSync(d,{recursive:true})}expect(got).toBe(7)});\n"
     f"test('missed name',async()=>{{const order={json.dumps(order)};let one=null,two=null;if(order!=='wait')one=await get({json.dumps('raw' if f.raw else '')});await hold();if(order!=='look')two=await get(order==='both'?'?again':'');say('ran',{{round,one,two}});if(order==='both')expect(two).toBe(1);else expect(order==='look'?one:two).toBe(0)}},60000);\n")
    f.write('b.test.mjs',"import {test,expect} from 'vitest';import {appendFileSync} from 'node:fs';import {userInfo} from 'node:os';import {load} from './lib/load.mjs';\n"
     +say(f,FILES[1])+f"test('loader',()=>{{say('ran',{{round:{n}}});expect(typeof load).toBe('function')}});\n")
    f.write('lib/load.mjs',f"import {{pathToFileURL}} from 'node:url';\nexport const load=(p,q='')=>import(q==='raw'?p:pathToFileURL(p).href+q); // {n}\n")

def cell(arg):
    side,spec,rounds,v=arg;form,moment,who,order=spec.split('/');rounds*=2 if moment in('race','end') else 1;f=Fx(side,f'/fx/{v}','b');rows=[]
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],testTimeout:60000}};\n")
        f.write('.gitignore','node_modules\nig[0-9]*/\nigd/\n');f.write('src/keep.mjs','export {};\n')
        if form=='inignored': f.write('igd/other.txt','ignored, here before\n')
        if form=='shadow': (f.gate/'pub').mkdir();f.raw=True
        if form=='tracked':
            for n in range(1,rounds+1): f.write(f'src/x{n}.mjs','export default 1')
        tests(f,order,0,"join(process.cwd(),'none/x.mjs')");(f.gate/'open-0').touch()
        f.commit()
        s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        quiet(f,FILES)
    except Exception as e:
        f.stop();f.clean();return [dict(cell=spec,side=side,vitest=v,error='setup '+repr(e)[:3000])]
    seed=random.Random(f"{spec}{side}{v}{os.environ.get('SEED','')}");LO,HI=[float(x) for x in os.environ.get('RACE','0,.6').split(',')]
    for n in range(1,rounds+1):
        rec=dict(cell=spec,side=side,sha=f.sha,vitest=v,round=n)
        try:
            rel=names(form,n);target=f"join(process.cwd(),{json.dumps(rel)})"
            if form=='shadow':
                pub=f.gate/'pub'/f'm{n}.mjs';pub.write_text('export default 0');pub.chmod(0o644);rel=str(pub)[1:];target=json.dumps(str(pub))
            t0=time.time();ev=[];note=lambda what:ev.append([round(time.time()-t0,3),what,look(f.root,rel)])
            guestroot=None
            def change(script):
                r=guest(script) if who=='guest' else sh(['bash','-c',script])
                if who!='guest' and r['code']!=0: raise RuntimeError(r)
            root=lambda:guestroot if who=='guest' else f.root
            if form=='tracked': (f.root/rel).unlink()
            if form in('inempty','future'): (f.root/f'em{n}').mkdir()
            if form=='future': r=sh(['touch','-d','2035-01-01',str(f.root/f'em{n}'),str(f.root)]);assert r['code']==0,r;ev.append([0,'root time',os.stat(f.root).st_mtime])
            if moment=='pre': change(make(form,rel,root()));note('made before the sync')
            before=len(f.ran());tests(f,order,n,target);note('edited')
            if moment=='race': time.sleep(seed.uniform(LO,HI));change(make(form,rel,root()));note('made in the race')
            by=time.monotonic()+40;held=[]
            while not held:
                held=[r for r in f.ran()[before:] if r['phase']=='waits' and r['round']==n]
                if time.monotonic()>by: raise RuntimeError(dict(notHeld=n,status=f.sq('status','--json')['out'][-3000:]))
                time.sleep(.02)
            if held[0]['user']!='guest': 
                if not(moment in('race','pre') and form in('ignored','inignored')): raise RuntimeError(dict(notRemote=held))
            guestroot=held[0]['cwd'];note('guest waits')
            time.sleep(seed.uniform(0,.5))
            if moment in('held','blip'): change(make(form,rel,root()));note('made, gate shut')
            if moment=='blip' and order=='both':
                # the second look must see it: open, wait for the look, then take it away while the file's run ends
                (f.gate/f'open-{n}').touch();by=time.monotonic()+20
                while not [r for r in f.ran()[before:] if r['phase']=='ran' and r.get('round')==n and 'one' in r]:
                    if time.monotonic()>by: raise RuntimeError('no second look')
                    time.sleep(.002)
                change(unmake(form,rel,root()));note('gone after the second look')
            elif moment=='blip': time.sleep(seed.uniform(0,.5));change(unmake(form,rel,root()));note('gone, gate shut')
            if who=='guest':
                g=guest(f'cd "{guestroot}" && if [ -e "{rel}" ] || [ -L "{rel}" ]; then ls -ld -- "{rel}"; else echo missing; fi');ev.append([round(time.time()-t0,3),'guest sees',g.strip()[-120:]])
            time.sleep(seed.uniform(0,.3));(f.gate/f'open-{n}').touch();note('gate opened')
            if moment=='end': time.sleep(seed.uniform(0,.4));change(make(form,rel,root()));note('made after the gate')
            got,p=quiet(f,FILES);note('quiet');rec['first']=got
            if moment in('later','two','restart'):
                rec['plainFirst']=plain(f,FILES)
                if moment=='restart': rec['stop']=f.stop()['code']
                if moment=='two': change(make(form,rel,root(),1));note('folder made');got,p=quiet(f,FILES);rec['afterFolder']=got;time.sleep(seed.uniform(0,.5))
                change(make(form,rel,root()));note('made later')
                if moment=='restart':
                    s=f.sq('start')
                    if s['code']!=0: raise RuntimeError(s)
                got,p=quiet(f,FILES);note('quiet again')
            rec['squeal']=got;rec['plain']=plain(f,FILES);rec['store']=stored(f);rec['final']=look(f.root,rel);rec['name']=rel;rec['events']=ev
            mine=[r for r in f.ran()[before:] if r['user']=='guest' and r.get('round')==n]
            rec['guestRuns']=dict(collections.Counter(r['file'] for r in mine if r['phase']=='ran'))
            rec['ranHere']=len([r for r in f.ran()[before:] if r['user']=='host' and r['phase']=='ran' and r['file']==FILES[0]]);rec['looks']=[[r['one'],r['two']] for r in mine if 'one' in r]
            # what taking the guest's first answer without a look here would have given
            rec['naiveWouldBeWrong']=bool(mine) and bool(rec['looks']) and rec['plain'][FILES[0]]=='fail' and (rec['looks'][0][1]==1 if order=='both' else rec['looks'][0][0 if order=='look' else 1]==0)
            # late: the change came, the answer that stands may still be the old one; ask once more after 3 s
            rec['stop']=[]
            if any('squeal stop' in str(got[x]['reason']) for x in FILES):
                for t in (4,10):
                    time.sleep(t);g2,p=quiet(f,FILES);rec['stop'].append([t,g2[FILES[0]],len(f.ran())])
            wrong=lambda s,j:[x for x in FILES if s[x]['state']=='current' and s[x]['verdict']!=j[x]]
            if wrong(got,rec['plain']):
                time.sleep(3);got,p=quiet(f,FILES);rec['squeal3s']=got
            rec['wrongPass']=[x for x in wrong(got,rec['plain']) if got[x]['verdict']=='pass'];rec['wrongFail']=[x for x in wrong(got,rec['plain']) if got[x]['verdict']!='pass']
            if rec['wrongPass']:
                rec['log']=''.join(x.read_text(errors='replace') for x in (f.root/'.git/squeal').rglob('*.log'))[-6000:];rec['runs']=f.db('select * from runs order by started_at desc limit 3')
                rec['inputs']=f.db("select * from test_file_keys");rec['tables']=f.db("select name,sql from sqlite_master where type='table'")
            rec['none']=[x for x in FILES if got[x]['state']!='current'];rec['why']=[got[x]['reason'] for x in rec['none']]
        except Exception as e: rec['error']=repr(e)[:3000]
        finally:
            (f.gate/f'open-{n}').touch()
            try:
                if form=='parentlink' and (f.root/rel.split('/')[0]).is_symlink(): (f.root/rel.split('/')[0]).unlink()
                elif form!='tracked': sh(['bash','-c',unmake(form,rel,f.root)])
                if who=='guest' and guestroot: guest(unmake(form,rel,guestroot))
            except Exception as e: rec['cleanup']=repr(e)[:300]
        rows.append(rec)
    f.stop();f.clean();return rows
if __name__=='__main__':
    pathlib.Path('/gates/one.mjs').write_text('export default 1')
    rounds,side,spec=int(sys.argv[1]),sys.argv[2],sys.argv[3];v=os.environ.get('VITEST_V','4.1.10')
    todo=CELLS if spec=='all' else spec.split(',')
    if 'PART' in os.environ:
        i,k=map(int,os.environ['PART'].split('/'));todo=todo[i::k]
    with ThreadPoolExecutor(int(os.environ.get('PAR','6'))) as ex:
        for rows in ex.map(cell,[(side,c,rounds,v) for c in todo]):
            out(f'B-{side}-{v}',rows)
            e=[r['error'][:300] for r in rows if 'error' in r];ok=[r for r in rows if 'error' not in r]
            print(rows[0]['cell'],side,f'rounds={len(ok)} wrongPass={sum(bool(r["wrongPass"]) for r in ok)} wrongFail={sum(bool(r["wrongFail"]) for r in ok)} none={sum(bool(r["none"]) for r in ok)}','naiveWrong:',sum(r['naiveWouldBeWrong'] for r in ok),'plain a:',dict(collections.Counter(r['plain'][FILES[0]] for r in ok)),'runs a:',[r['guestRuns'].get(FILES[0],0) for r in ok][:6],'ranHere:',sum(r['ranHere'] for r in ok),'looks:',[r['looks'] for r in ok][:1],'final:',(ok[0]['final'] if ok else ''),'ERR '+str(len(e))+' '+e[0] if e else '',flush=True)
